mod commands;
mod dev;
use commands::{Action, Scope};
use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};

fn keyboard_status() -> io::Result<()> {
    use tuxdeck_core::KeyboardEffect;
    let Some(effect) = tuxdeck_core::rgb_controller().and_then(|v| KeyboardEffect::decode(&v).ok())
    else {
        return Err(io::Error::other(
            "No verified Nitro RGB preset detected. Check the driver and refresh Keyboard Backlit.",
        ));
    };
    let (_, speed, level, _, _) = effect.fields();
    let name = effect.title();
    writeln!(
        io::stdout().lock(),
        "Firmware setting: {name}, brightness {level}%, speed {speed}"
    )
}

fn report(mut out: impl Write) -> io::Result<()> {
    let report = tuxdeck_core::discover();
    let nitro = report.nitro_details().unwrap_or_default();
    for (key, value) in report.details.into_iter().chain(nitro) {
        writeln!(out, "{key}: {value}")?;
    }
    for cap in report.snapshot.capabilities {
        writeln!(
            out,
            "{}: {} [{:?}, {:?}]",
            cap.feature.label(),
            cap.detail,
            cap.access,
            cap.verification
        )?;
    }
    Ok(())
}

fn monitor() -> io::Result<()> {
    let mut sampler = tuxdeck_core::monitoring::Sampler::default();
    sampler.sample();
    std::thread::sleep(std::time::Duration::from_secs(1));
    let frame = sampler.sample();
    let mut out = io::stdout().lock();
    for row in frame.rows {
        writeln!(out, "[{}] {}: {}", row.group, row.title, row.text)?;
    }
    Ok(())
}

fn control(args: &[String]) -> io::Result<()> {
    use tuxdeck_core::controls;
    let mut out = io::stdout().lock();
    if args[0] == "session" {
        let features = controls::features().map_err(io::Error::other)?;
        return writeln!(
            out,
            "Active services: {}",
            if features.is_empty() {
                "none".into()
            } else {
                features.join(", ")
            }
        );
    }
    let requested = args
        .get(1)
        .map(|s| {
            s.parse::<u32>()
                .map_err(|_| controls::Error::Invalid)
                .and_then(controls::Percent::new)
        })
        .transpose()
        .map_err(io::Error::other)?;
    let panel = controls::panel().map_err(io::Error::other)?;
    if let Some(value) = requested {
        let applied = controls::apply(panel, value).map_err(io::Error::other)?;
        writeln!(out, "Verified panel brightness: {applied}%")
    } else {
        writeln!(
            out,
            "Panel brightness: {}% · {}",
            panel.percent,
            if panel.enabled {
                "verified panel · Polkit managed"
            } else {
                "read-only"
            }
        )
    }
}

fn profile(args: &[String]) -> io::Result<()> {
    use tuxdeck_core::profiles::{self, Mode};
    let requested = args
        .get(1)
        .map(|v| {
            Mode::parse(v)
                .ok_or_else(|| io::Error::other("Expected power-saver, balanced or performance"))
        })
        .transpose()?;
    let mut state = profiles::status().map_err(io::Error::other)?;
    if let Some(mode) = requested {
        state = profiles::apply(&state, mode).map_err(io::Error::other)?;
    }
    let modes = state
        .choices
        .iter()
        .map(|mode| mode.key())
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(
        io::stdout().lock(),
        "Active: {} · Available: {modes} · Held: {} · Degraded: {}",
        state.active.key(),
        state.held,
        state.degraded
    )
}

fn peripheral(args: &[String]) -> io::Result<()> {
    use tuxdeck_core::peripherals::{self, Control};
    let control = if args[0] == "keyboard" {
        Control::Keyboard
    } else {
        Control::ChargeLimit
    };
    let target = match (control, args.get(1).map(String::as_str)) {
        (_, None) => None,
        (Control::Keyboard, Some(value)) => Some(
            value
                .parse::<u32>()
                .map_err(|_| io::Error::other("Expected a keyboard brightness level"))?,
        ),
        (Control::ChargeLimit, Some("on")) => Some(1),
        (Control::ChargeLimit, Some("off")) => Some(0),
        _ => return Err(io::Error::other("Expected on or off")),
    };
    let mut setting = match peripherals::inspect(control).map_err(io::Error::other)? {
        peripherals::Inspection::Editable(s) => s,
        peripherals::Inspection::Report(message) if target.is_none() => {
            return writeln!(io::stdout().lock(), "{}: {message}", args[0]);
        }
        peripherals::Inspection::Report(_) => {
            return Err(io::Error::other(
                "The firmware interface is read-only. No change was made.",
            ));
        }
    };
    if let Some(value) = target {
        setting = peripherals::apply(&setting, value).map_err(io::Error::other)?;
    }
    let mut out = io::stdout().lock();
    match control {
        Control::Keyboard => writeln!(
            out,
            "Keyboard brightness: {} / {}",
            setting.current, setting.maximum
        ),
        Control::ChargeLimit => writeln!(
            out,
            "Charge limit: {}",
            if setting.current == 1 { "on" } else { "off" }
        ),
    }
}

fn preview(spec: &str, temperatures: &str) -> io::Result<()> {
    use tuxdeck_core::cooling::{Plan, Simulator};
    let invalid = || {
        io::Error::other(
            "Simulation expects a percentage or temp:percent pairs and a list of temperatures",
        )
    };
    if spec.len() > 128 || temperatures.len() > 256 {
        return Err(invalid());
    }
    let plan = if spec.contains(':') {
        let points = spec
            .split(',')
            .map(|pair| {
                let (t, p) = pair.split_once(':')?;
                Some((t.parse().ok()?, p.parse().ok()?))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(invalid)?;
        Plan::Curve(points)
    } else {
        Plan::Manual(spec.parse().map_err(|_| invalid())?)
    };
    let mut sim = Simulator::start(plan)
        .map_err(|e| io::Error::other(format!("Invalid simulation plan: {e:?}")))?;
    let mut out = io::stdout().lock();
    writeln!(out, "Simulation only · No hardware access")?;
    for (i, input) in temperatures.split(',').enumerate() {
        let t = input.parse::<u8>().map_err(|_| invalid())?;
        let demand = sim.sample(std::time::Duration::from_secs(i as u64), Some((t, t)));
        writeln!(out, "{t} °C → {demand:?}")?;
    }
    Ok(())
}

fn launch() -> io::Result<()> {
    use std::process::{Command, Stdio};
    if env::var("XDG_SESSION_TYPE").as_deref() != Ok("wayland")
        || env::var_os("WAYLAND_DISPLAY").is_none_or(|s| s.is_empty())
        || !std::fs::read_to_string("/proc/self/status")?
            .lines()
            .any(|line| {
                line.strip_prefix("Uid:").is_some_and(|ids| {
                    let mut it = ids.split_whitespace();
                    (0..4).all(|_| {
                        it.next()
                            .is_some_and(|id| id.parse::<u32>().is_ok_and(|v| v > 0))
                    }) && it.next().is_none()
                })
            })
    {
        return Err(io::Error::other(
            "TuxDeck requires a non-root Wayland session.",
        ));
    }
    let desktop = "/usr/libexec/tuxdeck-desktop";
    if !std::path::Path::new(desktop).is_file() {
        return Err(io::Error::other(
            "Install the TuxDeck desktop package to open the app.",
        ));
    }
    // New session and no terminal file descriptors. No shell or PATH lookup.
    Command::new("/usr/bin/setsid")
        .arg(desktop)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

fn version() -> io::Result<()> {
    writeln!(io::stdout().lock(), "TuxDeck {}", env!("CARGO_PKG_VERSION"))
}

fn usage() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Unknown command or invalid arguments. Run tux --help for developer tools or tuxdeck --help for system controls.",
    )
}

fn run() -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut raw = env::args_os();
    let name = raw.next().unwrap_or_default();
    let scope = match std::path::Path::new(&name)
        .file_name()
        .and_then(|s| s.to_str())
    {
        Some("tuxdeck") => Scope::Desktop,
        Some("tuxdeck-cli") => Scope::Legacy,
        _ => Scope::Tools,
    };
    let raw: Vec<_> = raw.take(129).collect();
    if raw.len() > 128 {
        return Err(usage());
    }
    // Preserve arbitrary Linux filename bytes for a trailing path argument.
    let args: Vec<_> = raw
        .iter()
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    let words = args.as_slice();
    if let [flag] = words
        && matches!(flag.as_str(), "version" | "-v" | "--version")
    {
        return version();
    }
    if scope == Scope::Desktop && words.is_empty() {
        return launch();
    }
    if let [cmd, rest @ ..] = words
        && cmd == "__complete"
    {
        return commands::complete(scope, rest);
    }
    let path = match words {
        [] => return commands::help(scope, None),
        [path @ .., flag] if matches!(flag.as_str(), "-h" | "--help") => Some(path),
        [name, path @ ..] if name == "help" => Some(path),
        _ => None,
    };
    if let Some(path) = path {
        return if path.is_empty() {
            commands::help(scope, None)
        } else {
            commands::help_path(scope, path)
        };
    }
    let (cmd, operands) = commands::resolve(words).ok_or_else(usage)?;
    scope.require(cmd)?;
    match (cmd.action, operands) {
        (Action::Developer, [])
            if !matches!(
                cmd.path,
                "doctor" | "git" | "docker" | "random" | "ip" | "port" | "packages" | "update"
            ) =>
        {
            commands::help(scope, Some(cmd))
        }
        (Action::Developer, _) => {
            if raw.iter().any(|arg| arg.to_str().is_none()) {
                return Err(usage());
            }
            dev::dispatch(cmd.path, operands)
        }
        (Action::Group, []) => commands::help(scope, Some(cmd)),
        (Action::Save, [_]) => {
            let path = raw.last().ok_or_else(usage)?;
            let mut data = Vec::new();
            report(&mut data)?;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(path)?;
            file.write_all(&data)?;
            file.sync_all()
        }
        (Action::Open, []) => launch(),
        (Action::Discover, []) => report(io::stdout().lock()),
        (Action::Monitor, []) => monitor(),
        (Action::Preview, [spec, temps]) => preview(spec, temps),
        (Action::Keyboard, []) if tuxdeck_core::rgb_controller().is_some() => keyboard_status(),
        (Action::Keyboard, [verb]) if verb == "status" => keyboard_status(),
        (Action::Keyboard, [effect, args @ ..])
            if matches!(
                effect.as_str(),
                "breathing" | "wave" | "neon" | "shifting" | "zoom"
            ) =>
        {
            let base = tuxdeck_core::KeyboardEffect::PRESETS
                .into_iter()
                .find(|e| e.command() == effect)
                .ok_or_else(usage)?;
            use tuxdeck_core::{KeyboardEffect, controls::Error};
            let requested = match args {
                [] => base,
                [flag, speed] if flag == "--speed" && base == KeyboardEffect::PURPLE => {
                    match speed.as_str() {
                        "2" => KeyboardEffect::SLOW,
                        "4" => base,
                        "8" => KeyboardEffect::FAST,
                        _ => return Err(io::Error::other("Breathing speed must be 2, 4 or 8.")),
                    }
                }
                _ => {
                    return Err(io::Error::other(
                        "Only breathing supports --speed 2, 4 or 8.",
                    ));
                }
            };
            if tuxdeck_core::rgb_controller().is_none() {
                return Err(io::Error::other(
                    "No active Nitro RGB controller in a verified mode. The read-only sensor cannot change colors. Check the kernel-specific RGB module and current effect.",
                ));
            }
            requested.apply().map_err(|e| io::Error::other(match e {
                Error::Denied => "Keyboard authorization denied. Check your unlocked local session and Polkit.",
                Error::Unavailable | Error::Unsupported => "The RGB service is unavailable. Install the matching tuxdeck-services RGB package and restart tuxdeck-daemon after loading the RGB driver.",
                Error::Conflict | Error::Busy => "Keyboard busy or changed during authorization. Check for conflicting hardware tools and retry.",
                _ => "Keyboard write or firmware readback failed. Check the controller state before retrying."
            }))?;
            writeln!(
                io::stdout().lock(),
                "Keyboard effect confirmed by firmware: {effect}, speed {}",
                requested.fields().1
            )
        }
        (Action::Keyboard | Action::ChargeLimit, [] | [_]) => peripheral(words),
        (Action::Profile, [] | [_]) => profile(words),
        (Action::TestPanel, []) => tuxdeck_core::controls::test_panel()
            .map_err(io::Error::other)
            .and_then(|p| writeln!(io::stdout().lock(), "Panel test complete. Restored {p}%.")),
        (Action::Session, []) | (Action::Brightness, [] | [_]) => control(words),
        (Action::Completions, [shell]) => {
            let script = match shell.as_str() {
                "bash" => include_str!("../../../packaging/completions/tux.bash"),
                "zsh" => include_str!("../../../packaging/completions/_tux"),
                "fish" => include_str!("../../../packaging/completions/tux.fish"),
                _ => return Err(usage()),
            };
            io::stdout().lock().write_all(script.as_bytes())
        }
        _ => Err(usage()),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("TuxDeck: {e}");
            if e.kind() == io::ErrorKind::InvalidInput {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};

fn report() -> io::Result<()> {
    let report = tuxdeck_core::discover();
    let mut out = io::stdout().lock();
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
fn main() -> ExitCode {
    const USAGE: &str = "Usage: tuxdeck-cli [--version|discover|monitor|session|fan-preview PLAN TEMPS|brightness [5..100]|test-panel|keyboard [level]|charge-limit [on|off]|profile [power-saver|balanced|performance]]";
    let args: Vec<_> = env::args_os()
        .skip(1)
        .take(4)
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    let result = match args.as_slice() {
        [] => report(),
        [cmd, spec, temps] if cmd == "fan-preview" => preview(spec, temps),
        [cmd] if cmd == "discover" => report(),
        [cmd] if cmd == "monitor" => monitor(),
        [cmd] if cmd == "--version" => {
            println!("TuxDeck {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        [cmd] if cmd == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        [cmd] | [cmd, _] if cmd == "keyboard" || cmd == "charge-limit" => peripheral(&args),
        [cmd] | [cmd, _] if cmd == "profile" => profile(&args),
        [cmd] if cmd == "test-panel" => tuxdeck_core::controls::test_panel()
            .map_err(io::Error::other)
            .and_then(|p| writeln!(io::stdout().lock(), "Panel test complete. Restored {p}%.")),
        [cmd] if cmd == "session" => control(&args),
        [cmd] | [cmd, _] if cmd == "brightness" => control(&args),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("TuxDeck: {e}");
            ExitCode::FAILURE
        }
    }
}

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
                "authorization required"
            } else {
                "read-only"
            }
        )
    }
}

fn main() -> ExitCode {
    const USAGE: &str = "Usage: tuxdeck-cli [discover|monitor|session|brightness [5..100]]";
    let args: Vec<_> = env::args_os()
        .skip(1)
        .take(3)
        .map(|v| v.to_string_lossy().into_owned())
        .collect();
    let result = match args.as_slice() {
        [] => report(),
        [cmd] if cmd == "discover" => report(),
        [cmd] if cmd == "monitor" => monitor(),
        [cmd] if cmd == "--help" => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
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

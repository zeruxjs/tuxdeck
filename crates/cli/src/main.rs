use std::{
    env,
    io::{self, Write},
    process::ExitCode,
};

fn report() -> io::Result<()> {
    let report = tuxdeck_core::discover();
    let mut out = io::stdout().lock();
    for (key, value) in report.details {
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

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let cmd = args.next();
    let extra = args.next().is_some();
    if extra || cmd.as_ref().is_some_and(|s| s != "discover") {
        eprintln!("Usage: tuxdeck-cli [discover]");
        return if !extra && cmd.is_some_and(|s| s == "--help") {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    match report() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("event=output_failed kind={:?}", e.kind());
            ExitCode::FAILURE
        }
    }
}

use super::*;
use std::net::IpAddr;

fn addresses(ty: &str) -> Result {
    let devices =
        capture(tool("nmcli").args(["-t", "-e", "no", "-f", "TYPE,DEVICE", "device", "status"]))?;
    let mut found = false;
    for line in devices.lines() {
        if let Some((kind, name)) = line.split_once(':')
            && kind == ty
            && valid_name(name)
        {
            run(tool("ip").args(["-br", "addr", "show", "dev", name]))?;
            found = true;
        }
    }
    check(found, "No matching network device found")
}

fn connection(uuid: &str, props: &[&str]) -> Result {
    check(
        uuid.len() == 36
            && uuid.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            }),
        "Use a connection UUID from tux ip connections",
    )?;
    run(tool("nmcli")
        .args(["connection", "modify", "uuid", uuid])
        .args(props))?;
    print_line("Profile saved. Reconnect to apply. Network access may change.")
}

pub fn ip(args: &[String]) -> Result {
    let op = args
        .first()
        .map_or("status", |s| s.trim_start_matches("--"));
    match (op, args) {
        ("status" | "local", [] | [_]) => run(tool("ip").args(["-br", "address"])),
        ("ipv4", [_]) => run(tool("ip").args(["-4", "-br", "address"])),
        ("ipv6", [_]) => run(tool("ip").args(["-6", "-br", "address"])),
        ("current", [_]) => run(tool("ip").args(["route", "get", "1.1.1.1"])),
        ("routes", [_]) => run(tool("ip").arg("route")),
        ("host", [_]) => run(&mut tool("hostname")),
        ("wifi", [_]) => addresses("wifi"),
        ("lan", [_]) => addresses("ethernet"),
        ("dns", [_]) => {
            run(tool("nmcli").args(["-f", "GENERAL.DEVICE,IP4.DNS,IP6.DNS", "device", "show"]))
        }
        ("connections", [_]) => {
            run(tool("nmcli").args(["-f", "NAME,UUID,TYPE,DEVICE", "connection", "show"]))
        }
        ("public", [_]) => {
            let ip = capture(tool("curl").args([
                "-q",
                "-fsS",
                "--max-time",
                "8",
                "--max-filesize",
                "128",
                "https://api64.ipify.org",
            ]))?;
            print_line(
                &ip.trim()
                    .parse::<IpAddr>()
                    .map_err(io::Error::other)?
                    .to_string(),
            )
        }
        ("set-dns", [_, uuid, servers, apply]) if apply == "--apply" => {
            let ips = servers
                .split(',')
                .map(str::parse::<IpAddr>)
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(io::Error::other)?;
            let v4 = ips[0].is_ipv4();
            check(
                ips.len() <= 6 && ips.iter().all(|ip| ip.is_ipv4() == v4),
                "Use one IP family per change (1..6 servers)",
            )?;
            let family = if v4 { "ipv4" } else { "ipv6" };
            connection(
                uuid,
                &[
                    &format!("{family}.dns"),
                    servers,
                    &format!("{family}.ignore-auto-dns"),
                    "yes",
                ],
            )
        }
        ("reset-dns", [_, uuid, family, apply])
            if apply == "--apply" && matches!(family.as_str(), "ipv4" | "ipv6") =>
        {
            connection(
                uuid,
                &[
                    &format!("{family}.dns"),
                    "",
                    &format!("{family}.ignore-auto-dns"),
                    "no",
                ],
            )
        }
        ("ipv4" | "ipv6", [_, uuid, mode, apply])
            if apply == "--apply" && matches!(mode.as_str(), "auto" | "disabled") =>
        {
            if mode == "disabled" {
                let other = if op == "ipv4" {
                    "ipv6.method"
                } else {
                    "ipv4.method"
                };
                check(
                    matches!(
                        capture(tool("nmcli").args([
                            "-g",
                            other,
                            "connection",
                            "show",
                            "uuid",
                            uuid
                        ]))?
                        .trim(),
                        "manual" | "auto" | "shared" | "dhcp"
                    ),
                    "Other address family is inactive or unknown",
                )?;
            }
            connection(uuid, &[&format!("{op}.method"), mode])
        }
        _ => Err(invalid(
            "See tux ip --help. Profile edits need a UUID and --apply.",
        )),
    }
}

pub fn number(value: &str) -> Result<u16> {
    value
        .parse::<u16>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid("Expected a port from 1 to 65535"))
}

pub fn port(args: &[String]) -> Result {
    let mut ss = tool("ss");
    ss.args(["-lntup"]);
    let value = match args {
        [] => return run(&mut ss),
        [cmd] if cmd == "status" => return run(&mut ss),
        [value] => value,
        [op, value] if op == "status" => value,
        [op, value] if op == "reserve" => {
            let port = number(value)?;
            check(port >= 1024, "Reserve an unprivileged port (1024..65535)")?;
            let _listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))?;
            print_line(&format!(
                "Reserved TCP 127.0.0.1:{port}. Press Ctrl+C to release."
            ))?;
            // Keep the socket open without polling or processing traffic.
            loop {
                std::thread::park();
            }
        }
        [op, value, flag, pid, opts @ ..] if op == "kill" && flag == "--pid" => {
            let port = number(value)?;
            let pid = pid
                .parse::<i32>()
                .ok()
                .filter(|p| *p > 1 && *p != std::process::id() as i32)
                .ok_or_else(|| invalid("Invalid PID"))?;
            let signal = match opts {
                [] => "TERM",
                [opt] if opt == "--force" => "KILL",
                _ => return Err(invalid("Expected optional --force")),
            };
            return run(tool("python3").args([
                "-I",
                "-c",
                include_str!("signal_listener.py"),
                &port.to_string(),
                &pid.to_string(),
                signal,
            ]));
        }
        _ => return Err(invalid("See tux port --help")),
    };
    run(ss.args(["sport", "=", &format!(":{}", number(value)?)]))
}

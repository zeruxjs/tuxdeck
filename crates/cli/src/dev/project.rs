use super::*;

pub fn proxy(args: &[String]) -> Result {
    let Some((action, rest)) = args.split_first() else {
        return Err(invalid("See tux proxy --help"));
    };
    check(
        matches!(action.as_str(), "show" | "check" | "start"),
        "Choose show, check or start",
    )?;
    let opts = Options::parse(rest, &["--listen", "--to", "--host"])?;
    let listen = network::number(opts.get("--listen").unwrap_or("8080"))?;
    let to = network::number(opts.require("--to")?)?;
    let host = opts.get("--host").unwrap_or("localhost");
    check(
        listen >= 1024 && listen != to && domain(host),
        "Use a valid host and distinct ports, listening on 1024 or higher",
    )?;
    let config = format!(
        r#"daemon off;
worker_processes 1;
pid nginx.pid;
error_log stderr warn;
events {{ worker_connections 256; }}
http {{
    access_log off;
    client_body_temp_path body;
    proxy_temp_path proxy;
    fastcgi_temp_path fastcgi;
    uwsgi_temp_path uwsgi;
    scgi_temp_path scgi;
    server {{
        listen 127.0.0.1:{listen};
        server_name {host};
        if ($host != {host}) {{ return 403; }}
        location / {{
            proxy_pass http://127.0.0.1:{to};
            proxy_set_header Host $host;
            proxy_set_header X-Forwarded-For $remote_addr;
            proxy_set_header X-Forwarded-Proto $scheme;
        }}
    }}
}}"#
    );
    if action == "show" {
        return print_line(&config);
    }
    let root = state()?.join(format!("proxy-{listen}"));
    private_dir(&root)?;
    let lock = fs::OpenOptions::new()
        .mode(0o600)
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("lock"))?;
    lock.try_lock()
        .map_err(|_| io::Error::other("Another tux proxy owns this listening port"))?;
    let file = root.join("nginx.conf");
    let tmp = root.join(format!("nginx-{}.tmp", std::process::id()));
    write_new(&tmp, config.as_bytes())?;
    fs::rename(&tmp, &file)?;
    let mut cmd = tool("nginx");
    cmd.current_dir(&root)
        .args(["-p", "./", "-c", "nginx.conf", "-e", "stderr"]);
    if action == "check" {
        cmd.arg("-t");
    }
    run(&mut cmd)
}

fn git(args: &[String], dir: &Path) -> Result {
    let mut cmd = tool("git");
    cmd.current_dir(dir);
    match args {
        [] => cmd.args(["status", "--short", "--branch"]),
        [op] => match op.as_str() {
            "status" => cmd.args(["status", "--short", "--branch"]),
            "log" => cmd.args(["log", "-20", "--oneline", "--decorate"]),
            "diff" => cmd.arg("diff"),
            "branches" => cmd.args(["branch", "--all"]),
            "pull" => cmd.args(["pull", "--ff-only"]),
            "push" => cmd.arg("push"),
            "root" => cmd.args(["rev-parse", "--show-toplevel"]),
            _ => return Err(invalid("See tux git --help")),
        },
        [op, value] if op == "commit" && !value.is_empty() => cmd.args(["commit", "-m", value]),
        [op, value] if op == "switch" && value.split('/').all(valid_name) => {
            cmd.args(["switch", value])
        }
        [op, paths @ ..] if op == "add" && !paths.is_empty() => {
            cmd.args(["--literal-pathspecs", "add", "--"]).args(paths)
        }
        _ => return Err(invalid("See tux git --help")),
    };
    run(&mut cmd)
}

pub fn project(name: &str, args: &[String]) -> Result {
    let (args, dir) = match args {
        [rest @ .., flag, dir] if flag == "--dir" => (rest, Some(dir)),
        _ => (args, None),
    };
    if let Some(path) = dir {
        let root = fs::canonicalize(path)?;
        check(root.is_dir(), "Expected a project directory")?;
        // This CLI runs exactly one command. Scope the path to its child.
        return in_directory(name, args, &root);
    }
    in_directory(name, args, Path::new("."))
}

fn in_directory(name: &str, args: &[String], dir: &Path) -> Result {
    if name == "git" {
        return git(args, dir);
    }
    let mut cmd = tool("docker");
    cmd.current_dir(dir);
    match args {
        [] => cmd.args(["ps", "-a"]),
        [op] => match op.as_str() {
            "install" | "--install" if dir == Path::new(".") => {
                return run(&mut admin("/usr/libexec/tuxdeck-install-docker")?);
            }
            "ps" | "list" => cmd.args(["ps", "-a"]),
            "images" => cmd.arg("images"),
            "info" => cmd.arg("info"),
            "up" => cmd.args(["compose", "up", "-d"]),
            "down" => cmd.args(["compose", "down"]),
            "status" => cmd.args(["compose", "ps"]),
            "logs" => cmd.args(["compose", "logs", "--tail", "100"]),
            "build" => cmd.args(["compose", "build"]),
            _ => return Err(invalid("See tux docker --help")),
        },
        [op, id] if valid_name(id) => match op.as_str() {
            "start" | "stop" | "restart" => cmd.args([op, id]),
            "logs" => cmd.args(["logs", "--tail", "100", id]),
            "shell" => cmd.args(["exec", "-it", id, "sh"]),
            _ => return Err(invalid("Unknown container action")),
        },
        _ => return Err(invalid("See tux docker --help")),
    };
    run(&mut cmd)
}

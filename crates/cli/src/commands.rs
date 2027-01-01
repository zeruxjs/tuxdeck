//! Built-in command descriptions shared by help, completion and dispatch.
//! Names are fixed tokens. Never resolve unknown verbs through PATH.
use std::io::{self, Write};

#[derive(Clone, Copy)]
pub enum Action {
    Developer,
    Group,
    Version,
    Open,
    Discover,
    Save,
    Monitor,
    Session,
    Brightness,
    TestPanel,
    Keyboard,
    ChargeLimit,
    Profile,
    Preview,
    Completions,
    Help,
}

pub struct Command {
    pub path: &'static str,
    pub args: &'static str,
    pub description: &'static str,
    pub detail: &'static str,
    pub action: Action,
    choices: &'static str,
}
use Action::*;
macro_rules! command {
    ($action:ident, $path:literal, $args:literal, $short:literal, $long:literal, $choices:literal) => {
        Command {
            path: $path,
            args: $args,
            description: $short,
            detail: $long,
            action: $action,
            choices: $choices,
        }
    };
}

const PKG_OPS: &str = "install remove uninstall purge update list --dry-run";
const PKG_HELP: &str = "Install NAME [VERSION], remove/uninstall NAME, purge NAME or update [NAME]. List recorded packages with list. Add --dry-run last to preview. Only APT accepts constraints beyond '*'. Purge may delete data.";

macro_rules! manager {
    ($name:literal,$title:literal) => {
        Command {
            path: $name,
            args: "ACTION [NAME] [VERSION]",
            description: $title,
            detail: PKG_HELP,
            action: Developer,
            choices: PKG_OPS,
        }
    };
}

const COMMANDS: &[Command] = &[
    command!(
        Developer,
        "doctor",
        "",
        "Locate developer tools without starting them.",
        "Reports binary paths only. Does not check service reachability or permissions.",
        ""
    ),
    command!(
        Developer,
        "ssh",
        "ACTION [OPTIONS]",
        "Manage local OpenSSH keys.",
        "--create --name NAME [--type ed25519|rsa] [--bits 3072|4096] [--comment TEXT]\n--add --host 'ssh-ed25519 AAAA… name' [--name NAME] imports a public key locally.\n--add --cert FILE --name NAME attaches a matching OpenSSH certificate.\n--get --name NAME [--type public|id|private|cert] [--out NEW_FILE]\nPrivate returns the path unless explicitly exported. list shows stored names.\nExample: tux ssh --create --name work --comment me@example.com",
        "--add --create --get list add create get"
    ),
    command!(
        Developer,
        "random",
        "[OPTIONS]",
        "Generate random strings or UUIDs.",
        "--type alnum|hex|digits|lower|upper|letters|url|password|uuid OR --alphabet CHARS\n--length 1..4096 (default 32)  --count 1..256  --algo system|openssl\nUses Linux randomness by default. Output goes directly to stdout.\nExample: tux random --type url --count 2 --length 48",
        "--type --length --count --alphabet --algo"
    ),
    command!(
        Developer,
        "cert",
        "local|online [OPTIONS]",
        "Create a local TLS certificate or request a public one.",
        "local [--domain HOST] [--out NEW_DIRECTORY] [--days 1..397] uses OpenSSL. Defaults to localhost, tux-cert and 30 days. Private key is unencrypted.\nonline --domain NAME runs Certbot standalone via sudo. Requires domain control and a reachable, free port 80.\nExample: tux cert local --domain 127.0.0.1",
        "local online --local --online"
    ),
    command!(
        Developer,
        "proxy",
        "show|check|start --to PORT",
        "Run a private foreground Nginx reverse proxy.",
        "Set --to PORT, optional --listen PORT (8080) and --host NAME (localhost). Listens on IPv4 loopback. Stop with Ctrl+C.\nExample: tux proxy start --listen 8080 --to 3000",
        "show check start"
    ),
    command!(
        Developer,
        "docker",
        "[ACTION] [--dir PATH]",
        "Manage Docker containers and Compose projects.",
        "ps, images, info, logs [CONTAINER], start|stop|restart|shell CONTAINER.\nCompose: up, down, status, build, logs. Put --dir PATH last. Trust the project before running it.\ninstall requests sudo to add Docker’s APT repository and install Engine on supported Ubuntu/Debian releases.\nExample: tux docker up --dir ./app",
        "ps list images info logs start stop restart shell up down status build install --install --dir"
    ),
    command!(
        Developer,
        "git",
        "[ACTION] [--dir PATH]",
        "Work with a trusted Git repository.",
        "status, root, log, diff, branches, switch BRANCH, add PATH…, commit MESSAGE, pull (fast-forward only), push. Put --dir PATH last. Commits include already staged content.\nExample: tux git log --dir ./app",
        "status root log diff branches switch add commit pull push --dir"
    ),
    command!(
        Developer,
        "ip",
        "[ACTION]",
        "Inspect addresses or edit a NetworkManager profile.",
        "status, local, current, wifi, lan, routes, host, dns, connections, ipv4, ipv6. public explicitly contacts api64.ipify.org.\nset-dns UUID IP[,IP] --apply | reset-dns UUID ipv4|ipv6 --apply\nipv4|ipv6 UUID auto|disabled --apply. Persistent change on reconnect. Check alternate connectivity first.\nExample: tux ip connections",
        "status local current wifi lan routes host dns connections public ipv4 ipv6 set-dns reset-dns"
    ),
    command!(
        Developer,
        "port",
        "[status] [PORT]",
        "List listeners or signal a specific owned TCP listener.",
        "tux port 3000 shows matching TCP and UDP listeners.\ntux port kill 3000 --pid PID sends TERM after ownership checks. Append --force for KILL (data loss possible). Never kills replacement processes repeatedly.\ntux port reserve 3000 holds a free IPv4 loopback TCP port until Ctrl+C.",
        "status kill reserve"
    ),
    command!(
        Developer,
        "apt",
        "ACTION [NAME] [VERSION]",
        "Manage APT packages with recorded version constraints.",
        "install NAME [VERSION], remove/uninstall NAME, purge NAME, versions NAME, refresh, update [NAME], list. Add --dry-run last. Use exact distribution versions, 2.x, 2.3.x or '*'.\nExample: tux apt install git 2.x --dry-run",
        "install remove uninstall purge update list versions refresh --dry-run"
    ),
    manager!("flatpak", "Manage per-user Flathub applications."),
    manager!("brew", "Manage installed Homebrew formulae."),
    manager!("snap", "Manage Snap packages and revisions."),
    command!(
        Developer,
        "packages",
        "[list]",
        "Show saved requests and verified versions.",
        "Stored locally in ~/.tuxdeck/packages.tsv. Only successful tux operations are recorded. No automatic restore or sync.",
        "list"
    ),
    command!(
        Developer,
        "update",
        "[--dry-run]",
        "Update packages recorded by tux across managers.",
        "Preview with tux update --dry-run. Processes recorded packages one at a time, stopping at the first error. Refresh APT indexes separately with tux apt refresh.",
        "--dry-run"
    ),
    command!(
        Open,
        "open",
        "",
        "Open TuxDeck and return to the terminal.",
        "Requires an installed desktop and a non-root Wayland session.",
        ""
    ),
    command!(
        Discover,
        "discover",
        "",
        "List hardware and detected capabilities.",
        "Read-only. Check access and verification status before using a control.",
        ""
    ),
    command!(
        Group,
        "report",
        "",
        "Work with hardware reports.",
        "Use tuxdeck report save --help for file handling.",
        ""
    ),
    command!(
        Save,
        "report save",
        "PATH",
        "Save a private hardware report.",
        "Creates a new file without overwriting existing paths. Review device details before sharing.\nExample: tuxdeck report save './my hardware.txt'",
        ""
    ),
    command!(
        Monitor,
        "monitor",
        "",
        "Print a resource snapshot.",
        "Samples the system twice, one second apart, then exits.",
        ""
    ),
    command!(
        Session,
        "session",
        "",
        "List active session services.",
        "Queries the TuxDeck session agent over D-Bus.",
        ""
    ),
    command!(
        Brightness,
        "brightness",
        "[PERCENT]",
        "Read or set panel brightness.",
        "Use 5 through 100 on an enrolled panel. Changes require the system service and authorization.\nExample: tuxdeck brightness 60",
        ""
    ),
    command!(
        TestPanel,
        "test-panel",
        "",
        "Run a live brightness test and attempt restoration.",
        "Changes screen brightness temporarily. Only use during panel verification with authorization.",
        ""
    ),
    command!(
        Keyboard,
        "keyboard",
        "[LEVEL|status|breathing [--speed 2|4|8]|wave|neon|shifting|zoom]",
        "Read or change keyboard lighting.",
        "Run without a level to check support. Numeric levels require UPower. The verified Nitro RGB driver supports breathing, wave, neon, shifting and zoom at full brightness.\nExample: tuxdeck keyboard breathing --speed 8",
        "status breathing wave neon shifting zoom --speed"
    ),
    command!(
        ChargeLimit,
        "charge-limit",
        "[on|off]",
        "Read or change the battery charge limit.",
        "Requires a supported battery interface for changes. Omit the value to inspect it.",
        "on off"
    ),
    command!(
        Profile,
        "profile",
        "[MODE]",
        "Read or change the power profile.",
        "Run without a mode to list available profiles. Choices depend on your power service.\nExample: tuxdeck profile balanced",
        "power-saver balanced performance"
    ),
    command!(
        Preview,
        "fan-preview",
        "PLAN TEMPS",
        "Simulate a fan curve offline.",
        "Use a percentage or comma-separated temperature:percent pairs and a temperature list. No fan writes.\nExample: tuxdeck fan-preview 30:40,60:70,80:100 30,45,60,80",
        ""
    ),
    command!(
        Completions,
        "completions",
        "SHELL",
        "Print shell completion definitions.",
        "Choose bash, zsh or fish. The desktop package installs these files automatically.\nExample: tux completions bash",
        "bash zsh fish"
    ),
    command!(
        Version,
        "version",
        "",
        "Print the TuxDeck version.",
        "Also available as -v and --version.",
        ""
    ),
    command!(
        Help,
        "help",
        "[COMMAND ...]",
        "Show help for a command.",
        "Example: tux help version",
        ""
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Tools,
    Desktop,
    Legacy,
}

impl Scope {
    fn name(self) -> &'static str {
        match self {
            Self::Tools => "tux",
            Self::Desktop => "tuxdeck",
            Self::Legacy => "tuxdeck-cli",
        }
    }
    fn allows(self, cmd: &Command) -> bool {
        self == Self::Legacy
            || match cmd.action {
                Developer => self == Self::Tools,
                Completions | Version | Help => true,
                _ => self == Self::Desktop,
            }
    }
    pub fn require(self, cmd: &Command) -> io::Result<()> {
        if self.allows(cmd) {
            return Ok(());
        }
        let owner = if matches!(cmd.action, Developer) {
            "tux"
        } else {
            "tuxdeck"
        };
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "Use {owner} {}. Run {owner} {} --help for details.",
                cmd.path, cmd.path
            ),
        ))
    }
}

pub fn lookup(words: &[String]) -> Option<&'static Command> {
    COMMANDS.iter().find(|cmd| {
        cmd.path
            .split_whitespace()
            .eq(words.iter().map(String::as_str))
    })
}

/// Longest registered path wins. A group cannot execute an unknown child.
pub fn resolve(words: &[String]) -> Option<(&'static Command, &[String])> {
    (1..=words.len())
        .rev()
        .find_map(|n| lookup(&words[..n]).map(|cmd| (cmd, &words[n..])))
}

fn children(parent: &str) -> impl Iterator<Item = &'static Command> + '_ {
    COMMANDS
        .iter()
        .filter(move |cmd| cmd.path.rsplit_once(' ').map_or("", |(p, _)| p) == parent)
}

pub fn help_path(scope: Scope, path: &[String]) -> io::Result<()> {
    if let Some(cmd) = lookup(path) {
        return help(scope, Some(cmd));
    }
    if let [name, sub] = path
        && let Some(cmd) = lookup(std::slice::from_ref(name))
        && matches!(cmd.action, Developer)
        && cmd
            .choices
            .split_whitespace()
            .any(|choice| choice == sub || choice == sub.trim_start_matches("--"))
    {
        return help(scope, Some(cmd));
    }
    Err(super::usage())
}

pub fn help(scope: Scope, cmd: Option<&Command>) -> io::Result<()> {
    let mut out = io::stdout().lock();
    let program = scope.name();
    let parent = if let Some(c) = cmd {
        scope.require(c)?;
        let program = if scope == Scope::Legacy && matches!(c.action, Developer) {
            "tux"
        } else if scope == Scope::Legacy && !matches!(c.action, Version | Help | Completions) {
            "tuxdeck"
        } else {
            program
        };
        writeln!(
            out,
            "{}\n\nUsage: {program} {}{}\n\n{}",
            c.description,
            c.path,
            if c.args.is_empty() {
                String::new()
            } else {
                format!(" {}", c.args)
            },
            c.detail
                .replace("Example: tux ", &format!("Example: {program} "))
        )?;
        c.path
    } else {
        writeln!(
            out,
            "TuxDeck {} · {}\n\nUsage: {program} COMMAND [ARGS]\n       {program} COMMAND --help\n\nCommands",
            env!("CARGO_PKG_VERSION"),
            match scope {
                Scope::Desktop =>
                    "Desktop and system controls\nRun tuxdeck without arguments to open the app.",
                Scope::Tools => "Developer tools",
                Scope::Legacy => "All commands",
            }
        )?;
        ""
    };
    for child in children(parent)
        .chain(
            COMMANDS
                .iter()
                .filter(|cmd| parent.is_empty() && cmd.path.contains(' ')),
        )
        .filter(|cmd| scope.allows(cmd))
    {
        writeln!(
            out,
            "  {:<36} {}",
            format!("{} {}", child.path, child.args),
            child.description
        )?;
    }
    if cmd.is_none() {
        writeln!(
            out,
            "\n  -v, --version   Print version\n  -h, --help      Show help\n\nUse {program} help COMMAND for examples."
        )?;
    }
    Ok(())
}

// Only previous, fully entered words reach this function. The shell filters
// the current token and handles filesystem quoting itself.
pub fn complete(scope: Scope, words: &[String]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    let words = if words.first().is_some_and(|s| s == "help") {
        &words[1..]
    } else {
        words
    };
    if let Some((cmd, _)) = resolve(words)
        && !scope.allows(cmd)
    {
        return Ok(());
    }
    if let Some((cmd, rest)) = resolve(words)
        && matches!(cmd.action, Developer)
        && !rest.is_empty()
    {
        let op = rest[0].trim_start_matches("--");
        let previous = rest.last().map_or("", String::as_str);
        let opts = match (cmd.path, op, previous) {
            ("ssh", "add", "--cert")
            | ("git", "add", _)
            | ("git" | "docker", _, "--dir")
            | ("cert" | "ssh", _, "--out") => "@files",
            ("random", _, "--type") => "alnum hex digits lower upper letters url password uuid",
            ("random", _, "--algo") => "system openssl",
            ("ssh", "get", "--type") => "public private id cert",
            ("ssh", "create", "--type") => "ed25519 rsa",
            ("ssh", "create", "--bits") => "3072 4096",
            ("ssh", "create", _) => "--name --comment --type --bits",
            ("ssh", "get", _) => "--name --type --out",
            ("ssh", "add", _) => "--name --host --cert",
            ("cert", "local", _) => "--domain --out --days",
            ("cert", "online", _) => "--domain",
            ("proxy", _, _) => "--listen --to --host",
            ("docker" | "git", _, _) => "--dir",
            ("port", "kill", _) => "--pid --force",
            ("ip", "ipv4" | "ipv6", _) => "disabled auto --apply",
            ("ip", "set-dns" | "reset-dns", _) => "ipv4 ipv6 --apply",
            ("random", _, _) => cmd.choices,
            ("apt" | "brew" | "snap" | "flatpak", _, _) => "--dry-run",
            _ => "",
        };
        if opts == "@files" {
            return writeln!(out, "@files");
        }
        for item in opts.split_whitespace() {
            writeln!(out, "{item}")?;
        }
        return writeln!(out, "-h\n--help");
    }
    let parent = if words.is_empty() {
        writeln!(out, "-v\n--version")?;
        ""
    } else if let Some(cmd) = lookup(words) {
        if matches!(cmd.action, Save) {
            return writeln!(out, "@files");
        }
        for choice in cmd.choices.split_whitespace() {
            writeln!(out, "{choice}")?;
        }
        cmd.path
    } else {
        return Ok(());
    };
    for child in children(parent).filter(|cmd| scope.allows(cmd)) {
        if let Some(name) = child.path.split_whitespace().next_back() {
            writeln!(out, "{name}")?;
        }
    }
    writeln!(out, "-h\n--help")
}

# TuxDeck commands

The desktop package exposes two entry points. The launcher `tuxdeck` and
`tuxdeck open` spawn the installed desktop through util-linux setsid with standard
streams disconnected. Success means the launcher started. It cannot confirm
that GTK displayed a window. For foreground diagnostics, run
`/usr/libexec/tuxdeck-desktop` in your Wayland session. Desktop and login
entries start that executable directly for session tracking.

Run `tux` for developer tools. Run `tuxdeck --help` for desktop and hardware commands. Use `tuxdeck help report save` or
`tuxdeck report save -h` for a specific operation. Exit status 2 means invalid
usage. The old executable name `tuxdeck-cli` retains both groups for existing scripts. With no
arguments it now shows help. Use `tuxdeck discover` for hardware output.

## Completion

Open a fresh shell after installing. Bash uses bash-completion, Zsh uses
compinit and Fish uses its vendor completion directory. To load definitions
in an existing shell, use the matching command below.

- Bash runs `source /usr/share/bash-completion/completions/tux`.
- Zsh runs `autoload -Uz compinit && compinit` with the vendor directory in fpath.
- Fish runs `source /usr/share/fish/vendor_completions.d/tux.fish`.

Try Tab after `tux `, `tuxdeck profile ` or `tuxdeck report save ./`. The shell handles
path quoting. `tux completions bash`, `zsh` or `fish` prints the corresponding
definition. Completion never executes the selected operation.

## Extending commands

Register token paths, usage, examples, choice lists and typed actions in
`crates/cli/src/commands.rs`. Register each parent as a group. The dispatcher
matches the longest registered path and validates remaining operands. Keep
business logic reusable by the GUI. Add regression cases in
`crates/cli/tests/arguments.rs`. Keep completion metadata free of side effects.

Future plugins should describe namespaced commands, API versions, platform
requirements and permissions in manifests. Reject collisions with built-ins.
Keep plugin execution out of the privileged daemon and out of completion.
No plugin loader ships today.

## Developer tools in 0.1.27

Run `tux doctor` for executable paths. It does not start services, inspect
credentials or probe network connectivity. Run `tux COMMAND --help` for each
family. The DEB depends on OpenSSH client, OpenSSL 3, Python 3 and iproute2.
APT normally installs the recommended nginx and certbot packages too.
The distribution's Nginx package may start a system web server on port 80.
Review APT's proposed changes. To skip recommended packages use
`sudo apt install --no-install-recommends ./build/tuxdeck_0.1.37_amd64.deb`.
A direct dpkg install cannot fetch dependencies.

Run tux as your normal user. Operations requiring administrator access
invoke a specific installed tool via sudo, or use NetworkManager's own
authorization. Do not put passwords or private keys in command arguments.
Commands take at most 128 arguments. The examples below are independent.

### OpenSSH keys

```sh
tux ssh --create --name work --comment me@example.org
tux ssh --create --name legacy --type rsa --bits 4096
tux ssh --add --host "$(cat ./colleague.pub)" --name colleague
tux ssh list
tux ssh --get --name work --type id
tux ssh --get --name work --type public
tux ssh --get --name work --type private
tux ssh --get --name work --type private --out ./work-backup
tux ssh --add --name work --cert ./work-cert.pub
tux ssh --get --name work --type cert
```

[OpenSSH ssh-keygen](https://man.openbsd.org/ssh-keygen) prompts for a
passphrase. Use a strong one. Ed25519 is the default. RSA accepts 3072 or
4096 bits. Each new name gets a private directory under
`~/.tuxdeck/keys/NAME/`. Use `ssh -i ~/.tuxdeck/keys/work/identity user@host`
with a host where you already have access.

The --host value must be a complete OpenSSH public key line. Without
--name the first word of its comment, up to @, supplies the name. A public
import grants no access, changes neither authorized_keys nor known_hosts
and cannot recreate a private key. ID prints a fingerprint. Check it with
the key owner. A certificate import checks the public key fingerprint.
Verify its issuer and validity separately. The private option prints the
file path. Explicit --out creates a new mode-0600 copy, retaining any
existing passphrase protection. Secure that backup separately. Never
commit the directory, put it in a shared sync folder or paste its contents.

### Random strings

```sh
tux random
tux random --type url --length 48 --count 3
tux random --alphabet 23456789ABCDEFGHJKLMNPQRSTUVWXYZ --length 16
tux random --type uuid
tux random --type hex --algo openssl --length 64
```

The default is 32 alphanumeric characters. Select alnum, letters, lower,
upper, digits, hex, url, password or UUID v4. A custom alphabet replaces
--type and needs 2–94 distinct printable non-space ASCII characters.
Length counts characters, from 1 to 4096, except for fixed-size UUIDs.
Count is 1–256. Password selects an alphabet without guaranteeing a
character from each class. The default source is
[Linux urandom](https://man7.org/linux/man-pages/man7/random.7.html)
with rejection sampling. The optional source runs OpenSSL rand. Generated
text goes to stdout and can appear in scrollback, pipelines and logs.

### TLS certificates

```sh
tux cert local
tux cert local --domain 192.168.1.8 --days 14 --out ./dev-tls
tux cert online --domain api.example.org
```

Local mode uses [OpenSSL req](https://docs.openssl.org/3.5/man1/openssl-req/)
to create a self-signed server certificate and unencrypted P-256 key
inside a new private directory (default ./tux-cert). The files are
cert.pem and key.pem. The default SAN covers localhost, 127.0.0.1 and ::1.
Supply one DNS name or IP to replace it. Lifetime is 1–397 days, default 30.
Trust stores are unchanged. Keep key.pem private.

Online mode uses [Certbot standalone](https://eff-certbot.readthedocs.io/en/stable/using.html#standalone)
and requests a publicly logged certificate. Substitute a public name you
control with correct DNS. Allow inbound TCP 80 and ensure the port is
free first. Check with `tux port 80`. Resolve existing web server conflicts
yourself. TuxDeck never stops those services. Certbot manages its own
account, files and renewal configuration. Check its renewal timer and
domain validation requirements separately. Issuance does not deploy TLS.

### Nginx reverse proxy

```sh
tux proxy show --to 3000
tux proxy check --to 3000 --listen 8080
tux proxy start --to 3000 --listen 8080 --host localhost
```

Start the backend separately. Open http://localhost:8080 and press Ctrl+C
in the proxy terminal to stop it. Only use a host that resolves to loopback.
The foreground [Nginx](https://nginx.org/en/docs/switches.html) instance
binds IPv4 loopback and forwards HTTP to a different local port. The
listening port must be at least 1024. The generated configuration and
temporary files stay in ~/.tuxdeck/proxy-PORT/. Check runs nginx -t.
This is a local development proxy without TLS, authentication, DNS changes
or edits to /etc/nginx. Other local users can access loopback listeners.

### Docker and Git

```sh
tux docker ps
tux docker images
tux docker info
tux docker up --dir ./my-app
tux docker status --dir ./my-app
tux docker logs web
tux docker shell web
tux docker restart web
tux docker down --dir ./my-app
tux git status --dir ./my-app
tux git log
tux git branches
tux git switch feature/docs
tux git add README.md
tux git diff
tux git commit "Document installation"
```

Supply --dir last or use the current directory. Docker uses the installed
CLI and selected context. Check the context first. Container actions include
start, stop, restart, logs and shell (requires sh). Up, down, status, build
and logs without a container use [Compose](https://docs.docker.com/reference/cli/docker/compose/).
Down removes project containers and networks. Git also provides root,
fast-forward-only pull and explicit push. Diff shows unstaged changes.
Commit includes all staged files. Use trusted projects because Git hooks,
Compose definitions and container builds can execute code.

#### Optional Docker installation

Run `tux docker install` only on a fresh supported host. The installed
helper requires sudo, curl, GnuPG, util-linux, APT and a terminal.
Read the [Ubuntu](https://docs.docker.com/engine/install/ubuntu/) or
[Debian](https://docs.docker.com/engine/install/debian/) prerequisites,
especially the firewall implications. Supported codenames are jammy,
noble, resolute, stonking, bookworm and trixie. Existing Docker sources
(including disabled entries) and conflicting packages block installation.
Do not remove a working setup to run this helper.

After confirmation the helper fetches the official signing key over
HTTPS, checks its primary fingerprint, adds a scoped Signed-By repository,
refreshes indexes and asks APT to install Engine, CLI, containerd, Buildx
and Compose without removing other packages. Docker can start immediately.
No convenience installer is downloaded or executed and no user is added to
the Docker group. If installation stops after adding the repository, review
/etc/apt/sources.list.d/tuxdeck-docker.sources and
/etc/apt/keyrings/tuxdeck-docker.asc. Remove only those two helper-created
files if abandoning setup, then refresh APT. Existing packages, Docker
data and services are independent of uninstalling TuxDeck.

### Remembered packages

```sh
tux apt refresh
tux apt versions git
tux apt install git 2.x --dry-run
tux apt install git --version 2.x
tux flatpak install org.gimp.GIMP --dry-run
tux brew install node@22 --dry-run
tux snap install hello-world --dry-run
tux packages list
tux apt update git --dry-run
tux update --dry-run
```

Use install NAME [VERSION], remove NAME, uninstall NAME, purge NAME,
update [NAME] and list. Place --dry-run last to display the intended
command. It can read package indexes and initialize the private state
directory and lock. No manager transaction runs in preview mode.

| Manager | Resolution and removal |
| --- | --- |
| [APT](https://manpages.debian.org/trixie/apt/apt-get.8.en.html) | Exact Debian version including epoch and revision, 2.x, 2.3.x, or latest candidate. Purge also removes package configuration. |
| [Flatpak](https://docs.flatpak.org/en/latest/flatpak-command-reference.html) | Per-user Flathub installation, existing user remote required. Records commit. Purge requests deletion of app data. |
| [Brew](https://docs.brew.sh/Manpage) | Installed Linux Homebrew. Use a versioned formula where provided. Purge is rejected. |
| Snap | Stable default for new installs, refresh follows channel. Records revision. Purge skips the normal removal snapshot. |

Omit the version or quote '*'. An exact request like 2.2.3 only matches
that complete APT build. Matching ranges ignore the epoch for prefix
matching and compare full available versions using dpkg. Other managers
reject non-wildcard constraints. APT constraints apply to tux transactions
only. External updates can change the installed version.

The private, tab-separated ~/.tuxdeck/packages.tsv contains manager, package,
requested constraint and last observed version or revision. List reads
these records without querying live state. A manager success followed by
a failed readback or disk error can leave changes outside the manifest.
A successful remove drops the record. Only explicitly managed packages
are recorded. No scanning, automatic restore or transfer takes place.
Use `tux update` for all recorded packages or `tux apt update` for one
manager. Review the preview first. Each successful update saves separately.
The first failure stops the run. Earlier actions remain applied.
Refresh APT indexes separately. Back up data before removing packages.

### Addresses, DNS and listeners

```sh
tux ip
tux ip current
tux ip wifi
tux ip lan
tux ip dns
tux ip connections
tux port 3000
tux port kill 3000 --pid 12345
tux port reserve 3000
```

Use local, ipv4, ipv6, host and routes for more details. Current looks up
the IPv4 route to 1.1.1.1 locally. Only `tux ip public` contacts api64.ipify.org
over HTTPS, revealing your public address to that provider.

[NetworkManager](https://networkmanager.dev/docs/api/latest/nm-settings-nmcli.html)
changes require a connection UUID and --apply. Record the original profile
settings with `nmcli connection show uuid UUID` first. Replace UUID below.
Avoid editing your only remote connection. Commands persist settings and
leave reconnection to you. Automatic mode does not restore custom addresses.

```sh
tux ip set-dns UUID 1.1.1.1,1.0.0.1 --apply
tux ip reset-dns UUID ipv4 --apply
tux ip ipv6 UUID disabled --apply
tux ip ipv6 UUID auto --apply
```

Use one address family per DNS change. Reset clears manual servers and
enables automatic DNS for that family. Disabling either family requires
another configured family. Verify actual connectivity separately.

Port status uses ss for TCP and UDP. Replace the example PID with a current
PID that you own. Kill checks for the specified TCP listener and uses a
Linux pidfd to send TERM once. Append --force only if necessary for KILL,
which prevents clean shutdown. A service manager can restart a process.
Stop it at its source. Reserve binds an available unprivileged TCP port
on 127.0.0.1 until Ctrl+C. It cannot evict an existing listener.

## Future integration

Keep package intent separate from platform-specific execution. Imports
and sync require local review and authorization on each target. Keep
private keys and secrets out of transferable manifests. Plugin loading,
cross-device restore and native macOS support remain future work.

### Nitro keyboard

On the enrolled AN515-56, use `tuxdeck keyboard breathing` for purple
breathing or `tuxdeck keyboard wave` for rainbow wave. Both run at 100%.
Approve the Polkit request and refresh Keyboard Backlit to check the result.
Numeric brightness uses a separate UPower interface.

`make keyboard-rgb` builds the desktop DEB, the service DEB with this
machine's verified panel enrollment and an unsigned kernel-specific module
in `build/`. It does not install or load them. The ordinary desktop DEB
alone cannot enable RGB. See [hardware prerequisites](../hardware/nitro-phase4.md).

### Restoring RGB access after a restart

The RGB module is temporary. On the same verified hardware and kernel,
run `./scripts/keyboard-rgb-session.sh --load-for-this-boot` from the
trusted build directory. Authenticate the driver swap and service restart
in the desktop dialogs. The script never changes lighting or boot options.
If the kernel has changed, stop and revalidate the build first. If the
firmware leaves the two known modes, control remains unavailable.

The RGB service package alone ships the keyboard Polkit rule. Any process
of an active local sudo-group user may select either preset without a
password while the session is unlocked. A standard service build removes
the rule on upgrade and disables the effect method. Reopen the desktop
after an upgrade if an older instance is still in the tray.

Use `tuxdeck keyboard status` to read the stored preset, level and speed.
In Keyboard Backlit, choosing an available animation sends the verified profile
immediately when the RGB controller is active. Purple breathing uses FF00FF
at speed 4 and rainbow wave runs right to left at speed 5, both at 100%.
Other effects and custom parameters update the local preview. Standard
UPower keyboard brightness changes after the slider settles for 220 ms.
Fan preferences persist automatically and have no hardware write path.

The 0.1.37 RGB driver and service add `tuxdeck keyboard neon`,
`tuxdeck keyboard shifting` (blue) and `tuxdeck keyboard zoom` (green).
These use speed 4 at full brightness. Static remains a local preview.

With the 0.1.37 driver and service, select **Slow purple breathing** (2),
**Purple breathing** (4) or **Fast purple breathing** (8). The equivalent
CLI is `tuxdeck keyboard breathing --speed 2`, with 4 or 8 also accepted.
Omitting the speed selects 4. Use `tuxdeck keyboard wave` to return to
the previous rainbow profile. The preview speed slider is local.

The 0.1.37 desktop has one Effect menu. Breathing speed choices Slow,
Normal and Fast correspond to CLI speeds 2, 4 and 8. The color picker
on fixed-color drivers only changes the drawn preview. Neon and Wave
cycle colors automatically.

//! The Linux side of `install`, `uninstall` and `run` — Linux's `os::svc`:
//! a root system service, a user unit for the session, and the app's two
//! desktop entries.
//!
//!   /etc/systemd/system/daedalus-agent.service
//!       the service, as root, at boot, restarted whenever it exits —
//!       `daedalus-agent run`. Root for the reasons LocalSystem and a
//!       LaunchDaemon are: the updater writes over the binary (and exits 3
//!       for systemd to start the new one), SMART and the SMBIOS table are
//!       root's to read, and the logind inhibitor should outlive any login.
//!   /etc/systemd/user/daedalus-agent-session.service
//!       the session — `daedalus-agent session` — in the user's own systemd
//!       manager, enabled for the user who ran `sudo` (`$SUDO_USER`), with
//!       lingering on so it runs from boot with nobody logged in. It runs
//!       Claude remote control as a transient unit of its own
//!       (`daedalus-claude-rc.service`, jobs/), so restarting or
//!       updating the agent never ends a Claude session.
//!   /etc/xdg/autostart/daedalus-agent-tray.desktop
//!       the app, at every graphical login, where the release carried one
//!       (x86_64); a UI over the session, owning nothing.
//!   /usr/local/share/applications/daedalus-agent-tray.desktop
//!       the same in the desktop's list of applications: opens its window.
//!
//! Who the session belongs to, and whether `install` turned lingering on,
//! is kept in the data directory's `session.json`, so `uninstall` undoes
//! exactly that — and the service's local socket serves that user
//! (ipc/local/). Nothing listens on the network, so no firewall is touched.
//!
//! `run` is `agent_main` with SIGTERM as the stop: systemd sends it on
//! `stop`, `restart` and at shutdown (the relay is unix.rs's
//! `on_interrupt`).

use crate::util::Shutdown;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::called::{mine, Called};
use crate::core::config::{self, Config};
use crate::core::paths;
use crate::exec;

pub use super::leaving::Leaving;

/// Where `install` keeps the binaries it registers: root's, 0755, made by
/// install (or checked to be as safe), never a directory someone else can
/// write — the service runs what is there as root.
pub fn install_dir(c: &Called) -> PathBuf {
    Path::new("/opt").join(c.service).join("bin")
}
/// The oldest systemd this supports: `StandardOutput=append:` (the Claude
/// unit's log) arrived in 240.
pub const MIN_SYSTEMD: u32 = 240;
pub fn service_unit_of(c: &Called) -> String {
    format!("{}.service", c.service)
}
pub fn session_unit_of(c: &Called) -> String {
    format!("{}-session.service", c.service)
}
pub fn service_path(c: &Called) -> PathBuf {
    Path::new("/etc/systemd/system").join(service_unit_of(c))
}
fn session_path(c: &Called) -> PathBuf {
    Path::new("/etc/systemd/user").join(session_unit_of(c))
}
/// What starts the app at a login, and what lists it among the applications.
fn entries(c: &Called) -> [PathBuf; 2] {
    ["/etc/xdg/autostart", "/usr/local/share/applications"]
        .map(|dir| Path::new(dir).join(format!("{}.desktop", c.window)))
}
fn docs(c: &Called) -> String {
    let repo = match c.is_new() {
        true => daedalus_names::NEW_REPO,
        false => daedalus_names::REPO,
    };
    format!("https://github.com/{repo}/tree/main/agent")
}

/// systemd restarts the session unit and XDG autostart starts the tray;
/// the service watches neither.
pub const WATCHES_TRAY: bool = false;

/// The system unit. `Restart=always` is load-bearing: an update exits 3
/// and systemd starts the new binary. The hardening leaves the service
/// what its jobs need — its data directory and its own binary directory
/// writable (both outside what `ProtectSystem=full` makes read-only), the
/// block devices for SMART, logind on the bus, every process in /proc.
pub fn service_unit(c: &Called, exe: &Path) -> String {
    format!(
        "[Unit]\n\
         Description={app}: keeps this machine awake for the box, reports on it, updates itself\n\
         Documentation={docs}\n\
         Wants=network-online.target\n\
         After=network-online.target\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart={exe} run\n\
         Restart=always\n\
         RestartSec=3\n\
         TimeoutStopSec=20\n\
         UMask=0022\n\
         NoNewPrivileges=yes\n\
         ProtectSystem=full\n\
         ProtectHome=read-only\n\
         PrivateTmp=yes\n\
         ProtectKernelTunables=yes\n\
         ProtectKernelModules=yes\n\
         ProtectControlGroups=yes\n\
         RestrictSUIDSGID=yes\n\
         RestrictRealtime=yes\n\
         LockPersonality=yes\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n",
        app = c.app,
        docs = docs(c),
        exe = systemd_quote(&exe.display().to_string())
    )
}

/// The user unit. The Claude server is a unit of its own, so stopping or
/// restarting this one ends no Claude session.
pub fn session_unit(c: &Called, exe: &Path) -> String {
    format!(
        "[Unit]\n\
         Description={app} session: Claude Code remote control for this user\n\
         Documentation={docs}\n\
         \n\
         [Service]\n\
         Type=simple\n\
         ExecStart={exe} session\n\
         Restart=always\n\
         RestartSec=5\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        app = c.app,
        docs = docs(c),
        exe = systemd_quote(&exe.display().to_string())
    )
}

/// The app's desktop entry, up to what tells the two apart.
fn desktop_entry(c: &Called, app: &Path, rest: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Comment=The box, and this computer as it sees it\n\
         Exec={app}{rest}",
        name = c.app,
        app = desktop_quote(&app.display().to_string())
    )
}

/// The app's XDG autostart entry: every graphical login starts it.
pub fn autostart_entry(c: &Called, app: &Path) -> String {
    desktop_entry(
        c,
        app,
        "\nTerminal=false\nNoDisplay=true\nX-GNOME-Autostart-enabled=true\n",
    )
}

/// The app in the list of applications, which opens its window.
pub fn launcher_entry(c: &Called, app: &Path) -> String {
    desktop_entry(c, app, " --window\nTerminal=false\nCategories=Utility;\n")
}

/// A path as one word of a systemd command line (systemd.service(5),
/// "Command lines"): double-quoted, `\` and `"` escaped, and `%` (a
/// specifier) and `$` (a variable) doubled.
pub fn systemd_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '%' => out.push_str("%%"),
            '$' => out.push_str("$$"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A path as one argument of a desktop entry's `Exec=` (the Desktop Entry
/// Specification, "The Exec key"): double-quoted, with `"`, `` ` ``, `$`
/// and `\` backslash-escaped inside the quotes — and that backslash
/// doubled again, since the value is itself an escaped string — and `%`
/// (a field code) doubled.
pub fn desktop_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                out.push_str("\\\\");
                out.push(c);
            }
            '%' => out.push_str("%%"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `systemctl --version`'s first line, "systemd 252 (252.22-1~deb12u1)":
/// the version number.
pub fn systemd_version(text: &str) -> Option<u32> {
    text.lines()
        .next()?
        .strip_prefix("systemd ")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// `daedalus-agent run` under systemd: the agent until SIGTERM or SIGINT.
pub fn run_service() -> Result<()> {
    let stop = Shutdown::new();
    let relay = stop.clone();
    super::on_interrupt(move || relay.stop());
    if !crate::node::moving::my_turn(&stop) {
        return Ok(());
    }
    crate::service::agent_main(stop, false)
}

/// The session, the tray and the watchdog are systemd's and autostart's;
/// never called here (`WATCHES_TRAY` is false).
pub fn launch_tray_or_session() -> Result<()> {
    bail!("the session is a systemd user unit; systemd restarts it")
}

fn is_root() -> bool {
    // SAFETY: no arguments.
    unsafe { libc::geteuid() == 0 }
}

pub(super) fn require_root_and_systemd(verb: &str) -> Result<()> {
    if !is_root() {
        bail!("{verb} needs root: sudo {} {verb}", mine().service);
    }
    if !Path::new("/run/systemd/system").is_dir() {
        bail!("{verb} needs systemd as the init system; this machine does not run it");
    }
    let version = systemctl(&["--version"])
        .ok()
        .and_then(|t| systemd_version(&t));
    match version {
        Some(v) if v >= MIN_SYSTEMD => Ok(()),
        Some(v) => bail!(
            "{verb} needs systemd {MIN_SYSTEMD} or newer (the Claude unit's log uses \
             StandardOutput=append:); this machine runs systemd {v}"
        ),
        None => bail!("{verb} could not read the systemd version (systemctl --version)"),
    }
}

/// A tool's path, or why the step cannot run.
fn tool(name: &str) -> Result<PathBuf> {
    exec::locate(name).with_context(|| format!("no `{name}` on this machine"))
}

/// Run a command to completion, one minute at most; its stderr on failure.
fn run(mut cmd: Command) -> Result<String> {
    let what = format!("{cmd:?}");
    cmd.env("SYSTEMD_PAGER", "");
    exec::stdout_or(cmd, Duration::from_secs(60), exec::Text::Lossy)
        .map_err(|e| anyhow::anyhow!("{what}: {e}"))
}

pub(super) fn systemctl(args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(tool("systemctl")?);
    cmd.args(args);
    run(cmd)
}

/// Who the session unit was enabled for.
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
pub(super) struct SessionUser {
    pub user: String,
    pub uid: u32,
    /// Lingering was off before `install` turned it on, so `uninstall`
    /// turns it off again.
    pub enabled_linger: bool,
}

fn session_record() -> PathBuf {
    paths::data_dir().join("session.json")
}

/// The user the session unit runs for, and whether their systemd manager
/// is up (lingering starts it at boot): then a session should be reporting
/// (update/, probation). None without an install's record.
pub(super) fn session_user() -> Option<SessionUser> {
    let text = std::fs::read_to_string(session_record()).ok()?;
    serde_json::from_str(&text).ok()
}

/// Someone the machine runs Claude for is there to report: the session
/// user's manager runs, so its session unit should.
pub fn interactive_user() -> bool {
    session_user().is_some_and(|u| manager_socket(u.uid).exists())
}

/// After an update: the session unit restarted on the new binary, in its
/// user's manager (Claude runs on in its own units). The tray, a UI only,
/// follows by itself when it sees a newer service. A development run
/// (`DAEDALUS_AGENT_DATA_DIR`, the service as the user itself) restarts its
/// own `daedalus-agent-session-<hash>.service`, never the installed one.
pub fn restart_desktop_side() {
    let Some(u) = session_user().filter(|u| manager_socket(u.uid).exists()) else {
        return;
    };
    let unit = session_unit_name();
    let done = if crate::os::own_uid() == Some(u.uid) {
        systemctl(&["--user", "restart", &unit])
    } else {
        user_systemctl(&u.user, u.uid, &["restart", &unit])
    };
    match done {
        Ok(_) => tracing::info!(
            user = u.user,
            unit,
            "session unit restarted on the new version"
        ),
        Err(e) => tracing::warn!(
            user = u.user,
            unit,
            error = format!("{e:#}"),
            "session unit not restarted"
        ),
    }
}

/// The session unit's name: the installed one's, or under
/// `DAEDALUS_AGENT_DATA_DIR` one of its own, as the Claude unit gets.
fn session_unit_name() -> String {
    let claude = paths::claude_unit_name();
    match claude.strip_prefix("daedalus-claude-rc-") {
        Some(hash) => format!("daedalus-agent-session-{hash}.service"),
        None => session_unit_of(mine()),
    }
}

/// The uid `install` enabled the session for, from `session.json`; None
/// before an install recorded one (and under a development run, whose
/// service is the user itself).
pub fn session_uid() -> Option<u32> {
    let path = session_record();
    let text = std::fs::read_to_string(&path).ok()?;
    // Only a record root (or this user) wrote, as macOS reads its own.
    crate::private::check_owner(&path).ok()?;
    serde_json::from_str::<SessionUser>(&text)
        .ok()
        .map(|r| r.uid)
}

/// The user who ran `sudo`, when it is not root.
fn sudo_user() -> Option<String> {
    std::env::var("SUDO_USER")
        .ok()
        .filter(|u| !u.is_empty() && u != "root")
}

/// Whose home is where, from the text of /etc/passwd.
fn home_of(passwd: &str, user: &str) -> Option<PathBuf> {
    let line = passwd.lines().find(|l| l.split(':').next() == Some(user))?;
    line.split(':').nth(5).map(PathBuf::from)
}

pub(super) fn uid_of(user: &str) -> Result<u32> {
    let mut cmd = Command::new(tool("id")?);
    cmd.args(["-u", user]);
    run(cmd)?
        .trim()
        .parse()
        .with_context(|| format!("no uid for {user}"))
}

/// The user manager's own socket: what `systemctl --user` and
/// `systemd-run --user` talk to, with or without a D-Bus session bus
/// (dbus-user-session is not on every minimal server).
pub(super) fn manager_socket(uid: u32) -> PathBuf {
    PathBuf::from(format!("/run/user/{uid}/systemd/private"))
}

/// `systemctl --user …` in `user`'s own manager, through runuser with the
/// manager's runtime directory; systemctl finds the manager's socket there.
pub(super) fn user_systemctl(user: &str, uid: u32, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(tool("runuser")?);
    cmd.args(["-u", user, "--"])
        .arg(tool("env")?)
        .arg(format!("XDG_RUNTIME_DIR=/run/user/{uid}"))
        .arg(tool("systemctl")?)
        .arg("--user")
        .args(args);
    run(cmd)
}

/// Lingering on for `user`, so their manager — and the session in it —
/// starts at boot. What this changes is written to session.json first, so
/// `uninstall` can undo it wherever `install` was cut.
/// Then wait for the manager.
fn linger(user: &str, uid: u32) -> Result<bool> {
    let was_on = Path::new("/var/lib/systemd/linger").join(user).exists();
    // An install before this one turned it on: that stays known.
    let ours = session_user().is_some_and(|r| r.user == user && r.enabled_linger);
    write_record(&SessionUser {
        user: user.to_string(),
        uid,
        enabled_linger: !was_on || ours,
    })?;
    if !was_on {
        let mut cmd = Command::new(tool("loginctl")?);
        cmd.args(["enable-linger", user]);
        run(cmd)?;
    }
    let socket = manager_socket(uid);
    let until = Instant::now() + Duration::from_secs(20);
    while !socket.exists() {
        if Instant::now() > until {
            bail!(
                "{user}'s systemd manager did not come up ({} is missing)",
                socket.display()
            );
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(!was_on)
}

fn write_record(record: &SessionUser) -> Result<()> {
    std::fs::create_dir_all(paths::data_dir()).context("creating the data directory")?;
    let text = serde_json::to_string_pretty(record)?;
    write_public(session_record(), &text).context("writing session.json")?;
    Ok(())
}

/// A unit or autostart file, mode 0644 whatever the umask: the user's
/// systemd manager and desktop session read them. Whether it was written: one
/// that says this already is left alone.
fn write_public(path: impl AsRef<Path>, text: &str) -> Result<bool> {
    let path = path.as_ref();
    if std::fs::read(path).is_ok_and(|is| is == text.as_bytes()) {
        return Ok(false);
    }
    crate::util::write_atomic(path, text.as_bytes(), crate::util::Access::Mode(0o644))?;
    Ok(true)
}

/// Whether the unit `show` describes (`MainPID`) runs the program that is at
/// `exe` now: the kernel says of a replaced one that it is deleted.
fn runs_now(show: &str, exe: &Path) -> bool {
    let pid = show.trim().parse::<u32>().unwrap_or(0);
    pid != 0 && std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|at| at == exe)
}

const MAIN_PID: [&str; 3] = ["show", "--property=MainPID", "--value"];

/// Whether a directory the service's binary lives in is safe to run from
/// as root and reachable by the user's session: owned by root, not
/// writable by group or others, enterable by others. Why not, otherwise.
fn dir_is_safe(uid: u32, mode: u32) -> std::result::Result<(), &'static str> {
    if uid != 0 {
        return Err("is not owned by root");
    }
    if mode & 0o022 != 0 {
        return Err("is writable by group or others");
    }
    if mode & 0o001 == 0 {
        return Err("cannot be entered by other users (the session runs as one)");
    }
    Ok(())
}

/// `/opt`, its folder of ours and the programs': made 0755 by root when
/// absent; when present, only checked — `install` never changes the mode or
/// owner of a directory it did not make.
pub(super) fn ensure_install_dir(c: &Called) -> Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let dir = install_dir(c);
    let mut chain: Vec<&Path> = dir.ancestors().filter(|p| p != &Path::new("/")).collect();
    chain.reverse();
    for d in chain {
        match std::fs::metadata(d) {
            Ok(m) => {
                if let Err(why) = dir_is_safe(m.uid(), m.mode()) {
                    bail!(
                        "{} {why}; install runs the service from it as root and will not change a directory it did not make",
                        d.display()
                    );
                }
            }
            Err(_) => {
                std::fs::create_dir(d).with_context(|| format!("creating {}", d.display()))?;
                std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    Ok(())
}

/// This binary — and the tray beside it, when there is one — in
/// `install_dir`, copied there when it runs from anywhere else (moved into
/// place through a `.new`, so a running copy is never written over).
/// Returns the installed binary's path.
fn place_binaries(exe: &Path) -> Result<PathBuf> {
    let c = mine();
    let target = install_dir(c).join(c.service);
    let same = std::fs::canonicalize(exe).ok() == std::fs::canonicalize(&target).ok();
    if !same {
        place(exe, &exe.with_file_name(c.window), c)?;
    }
    Ok(target)
}

/// A service's program, and its window's if it is there, as those of `c`.
pub(super) fn place(service: &Path, window: &Path, c: &Called) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = install_dir(c);
    for (src, name) in [(service, c.service), (window, c.window)] {
        if !src.is_file() {
            continue;
        }
        let dest = dir.join(name);
        let new = dir.join(format!("{name}.new"));
        std::fs::copy(src, &new).with_context(|| format!("copying {}", src.display()))?;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))?;
        std::fs::rename(&new, &dest).with_context(|| format!("placing {}", dest.display()))?;
        println!("{} copied to {}", src.display(), dest.display());
    }
    Ok(())
}

/// What the session and the tray, running as the user, must reach: the
/// data directory to traverse and config.toml to read (the port). `sudo`
/// can carry a 077 umask, under which root would have made both root's
/// alone; the identity key stays 0600 (`util::write_atomic`, private). Both are the
/// agent's own directory and file.
fn readable_by_the_session() {
    use std::os::unix::fs::PermissionsExt;
    let entries = [
        (paths::config_dir(), 0o755),
        (paths::data_dir(), 0o755),
        (paths::config_path(), 0o644),
    ];
    for (p, mode) in entries {
        // Only what root owns: a `data_dir` pointed at someone's own
        // directory is theirs to set.
        let root_owned = std::os::unix::fs::MetadataExt::uid(&match std::fs::metadata(&p) {
            Ok(m) => m,
            Err(_) => continue,
        }) == 0;
        if root_owned {
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode));
        }
    }
}

/// `daedalus-agent install`: the binaries in `install_dir`, the units, the
/// config, a start of both. A second run finishes what the first did not and
/// changes nothing else: what runs is restarted only where its program, its
/// unit or its settings are others now.
pub fn install(cfg: &Config) -> Result<()> {
    require_root_and_systemd("install")?;
    let sudo = sudo_user();
    let home =
        (sudo.as_deref()).and_then(|u| home_of(&std::fs::read_to_string("/etc/passwd").ok()?, u));
    let c = mine();
    crate::node::moving::may_install()?;
    crate::remove::begin_install(home.as_deref())?;
    ensure_install_dir(c)?;
    let exe = place_binaries(&std::env::current_exe().context("locating this binary")?)?;

    std::fs::create_dir_all(paths::log_dir()).context("creating the log directory")?;
    let settings = std::fs::read(paths::config_path()).ok();
    let path = config::write_for_install(cfg)?;
    let settings = settings != std::fs::read(&path).ok();
    readable_by_the_session();
    println!("config at {}", path.display());

    let service = service_unit_of(c);
    let unit = register(c)?;
    if !unit && !settings && runs_now(&systemctl(&[&MAIN_PID[..], &[&service]].concat())?, &exe) {
        println!("service {service} runs already");
    } else {
        systemctl(&["restart", &service])?;
        println!("service {service} registered and started");
    }

    // The session, for the user whose Claude it runs.
    let unit = session_file(c)?;
    match sudo {
        Some(user) => {
            let uid = uid_of(&user)?;
            let enabled_linger = linger(&user, uid)?;
            let session = session_unit_of(c);
            user_systemctl(&user, uid, &["daemon-reload"])?;
            user_systemctl(&user, uid, &["enable", &session])?;
            let show = [&MAIN_PID[..], &[&session]].concat();
            if !unit && runs_now(&user_systemctl(&user, uid, &show)?, &exe) {
                println!("session {session} runs already for {user}");
            } else {
                user_systemctl(&user, uid, &["restart", &session])?;
                println!(
                    "session {session} enabled and started for {user}{}",
                    if enabled_linger {
                        " (lingering turned on: it runs from boot, with nobody logged in)"
                    } else {
                        ""
                    }
                );
            }
        }
        None => println!(
            "no session: run install with sudo from the account whose Claude Code should run here"
        ),
    }

    if app_entries(c)? {
        println!("app registered for every graphical login");
    } else {
        let window = c.window;
        println!("no {window} beside the service; this machine runs without the app");
    }
    Ok(())
}

/// The service's unit written and enabled, not started. Whether it is another
/// one now.
pub(super) fn register(c: &Called) -> Result<bool> {
    let exe = install_dir(c).join(c.service);
    let new = write_public(service_path(c), &service_unit(c, &exe))
        .context("writing the service's unit")?;
    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", &service_unit_of(c)])?;
    Ok(new)
}

/// The session's unit written. Whether it is another one now.
pub(super) fn session_file(c: &Called) -> Result<bool> {
    let path = session_path(c);
    let dir = path.parent().context("a unit has a folder")?;
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let exe = install_dir(c).join(c.service);
    write_public(path, &session_unit(c, &exe)).context("writing the session's unit")
}

/// What starts the app and what lists it, where the release carried one: false
/// where there is none, and then neither is there.
pub(super) fn app_entries(c: &Called) -> Result<bool> {
    let app = install_dir(c).join(c.window);
    let [starts, lists] = entries(c);
    if !app.exists() {
        let _ = std::fs::remove_file(starts);
        let _ = std::fs::remove_file(lists);
        return Ok(false);
    }
    for (path, text) in [
        (starts, autostart_entry(c, &app)),
        (lists, launcher_entry(c, &app)),
    ] {
        let dir = path.parent().context("an entry has a folder")?;
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        write_public(&path, &text).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(true)
}

/// Every file `install` made that is not a program's, and is no more.
pub(super) fn files(c: &Called) -> [PathBuf; 4] {
    let [starts, lists] = entries(c);
    [service_path(c), session_path(c), starts, lists]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::called::OLD;

    const EXE: &str = "/opt/daedalus-agent/bin/daedalus-agent";

    #[test]
    fn a_home_is_the_one_of_that_name_alone() {
        let passwd =
            "root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000:Ana,,,:/srv/ana:/bin/sh\nbroken\n";
        assert_eq!(home_of(passwd, "ana"), Some("/srv/ana".into()));
        assert_eq!(home_of(passwd, "an"), None);
        assert_eq!(home_of(passwd, "broken"), None);
    }

    #[test]
    fn the_service_unit_is_this_text() {
        assert_eq!(
            service_unit(&OLD, Path::new(EXE)),
            r#"[Unit]
Description=Daedalus Agent: keeps this machine awake for the box, reports on it, updates itself
Documentation=https://github.com/uru-sh/daedalus/tree/main/agent
Wants=network-online.target
After=network-online.target

[Service]
Type=simple
ExecStart="/opt/daedalus-agent/bin/daedalus-agent" run
Restart=always
RestartSec=3
TimeoutStopSec=20
UMask=0022
NoNewPrivileges=yes
ProtectSystem=full
ProtectHome=read-only
PrivateTmp=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectControlGroups=yes
RestrictSUIDSGID=yes
RestrictRealtime=yes
LockPersonality=yes

[Install]
WantedBy=multi-user.target
"#
        );
    }

    #[test]
    fn the_session_unit_is_this_text() {
        assert_eq!(
            session_unit(&OLD, Path::new(EXE)),
            r#"[Unit]
Description=Daedalus Agent session: Claude Code remote control for this user
Documentation=https://github.com/uru-sh/daedalus/tree/main/agent

[Service]
Type=simple
ExecStart="/opt/daedalus-agent/bin/daedalus-agent" session
Restart=always
RestartSec=5

[Install]
WantedBy=default.target
"#
        );
    }

    #[test]
    fn the_autostart_entry_is_this_text() {
        assert_eq!(
            autostart_entry(
                &OLD,
                Path::new("/opt/daedalus-agent/bin/daedalus-agent-tray")
            ),
            r#"[Desktop Entry]
Type=Application
Name=Daedalus Agent
Comment=The box, and this computer as it sees it
Exec="/opt/daedalus-agent/bin/daedalus-agent-tray"
Terminal=false
NoDisplay=true
X-GNOME-Autostart-enabled=true
"#
        );
        assert_eq!(
            launcher_entry(
                &OLD,
                Path::new("/opt/daedalus-agent/bin/daedalus-agent-tray")
            ),
            r#"[Desktop Entry]
Type=Application
Name=Daedalus Agent
Comment=The box, and this computer as it sees it
Exec="/opt/daedalus-agent/bin/daedalus-agent-tray" --window
Terminal=false
Categories=Utility;
"#
        );
        // The entry parses as the desktop entry the inventory reads.
        let e = crate::telemetry::parse::linux_sys::desktop_entry(&autostart_entry(
            &OLD,
            Path::new("/x"),
        ))
        .unwrap();
        assert!(e.application && e.hidden);
    }

    #[test]
    fn paths_with_spaces_and_specials_are_quoted_per_each_format() {
        let odd = Path::new("/opt/My Agent/50% \"x\" $HOME\\bin/daedalus-agent");
        let unit = session_unit(&OLD, odd);
        assert!(
            unit.contains(
                "ExecStart=\"/opt/My Agent/50%% \\\"x\\\" $$HOME\\\\bin/daedalus-agent\" session\n"
            ),
            "{unit}"
        );
        let entry = autostart_entry(&OLD, Path::new("/opt/My Tray/a`b$c\\d%e"));
        assert!(
            entry.contains("Exec=\"/opt/My Tray/a\\\\`b\\\\$c\\\\\\\\d%%e\"\n"),
            "{entry}"
        );
        assert_eq!(systemd_quote("/a b"), "\"/a b\"");
        assert_eq!(desktop_quote("/a b"), "\"/a b\"");
    }

    #[test]
    fn the_systemd_version_and_its_floor() {
        assert_eq!(
            systemd_version("systemd 252 (252.22-1~deb12u1)\n+PAM +AUDIT"),
            Some(252)
        );
        assert_eq!(systemd_version("systemd 239\n"), Some(239));
        assert_eq!(systemd_version("nonsense"), None);
    }

    #[test]
    fn the_install_directory_must_be_roots_and_closed_to_writers() {
        assert_eq!(dir_is_safe(0, 0o40755), Ok(()));
        assert!(dir_is_safe(1000, 0o40755).is_err());
        assert!(dir_is_safe(0, 0o40775).is_err());
        assert!(dir_is_safe(0, 0o40757).is_err());
        assert!(dir_is_safe(0, 0o40700).is_err());
    }

    #[test]
    fn the_session_record_round_trips() {
        let r = SessionUser {
            user: "ana".into(),
            uid: 1000,
            enabled_linger: true,
        };
        let text = serde_json::to_string(&r).unwrap();
        assert_eq!(serde_json::from_str::<SessionUser>(&text).unwrap(), r);
    }
}

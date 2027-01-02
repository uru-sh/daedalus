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
OOMScoreAdjust=-900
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
LimitCORE=0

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
    let e =
        crate::telemetry::parse::linux_sys::desktop_entry(&autostart_entry(&OLD, Path::new("/x")))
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

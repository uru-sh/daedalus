//! Every check alone and together on the three systems, from the text a system
//! answers to the sentence a person reads.

use super::read::*;
use super::*;

impl Here {
    /// A Linux with all there is to ask for.
    pub fn plenty() -> Here {
        Here {
            kind: Kind::Linux,
            arch: Some(Arch::X64),
            chip: Some("AMD Ryzen 7 5800X".into()),
            system: linux_system(&DEBIAN.replace("\"12\"", "\"13\"")),
            rootless: Some(Rootless {
                systemd: true,
                cgroups2: true,
                podman: Some(Some((5, 4))),
                newuidmap: true,
            }),
            virtualization: None,
            memory: Some(16 * GB),
            memory_for_apps: Some(8 * GB),
            disk: Some(100 * GB),
            home_disk: Some(100 * GB),
            again: false,
        }
    }
}

// ── what the systems answer ───────────────────────────────────────────────

const DEBIAN: &str = "PRETTY_NAME=\"Debian GNU/Linux 12 (bookworm)\"\nNAME=\"Debian GNU/Linux\"\n\
    VERSION_ID=\"12\"\nVERSION=\"12 (bookworm)\"\nVERSION_CODENAME=bookworm\nID=debian\n\
    HOME_URL=\"https://www.debian.org/\"\n";
const M1: &str = "hw.optional.arm64: 1\nkern.hv_support: 1\nhw.memsize: 17179869184\n\
    machdep.cpu.brand_string: Apple M1 Pro\n";
/// An Intel Mac says on the other stream that it does not know the first.
const INTEL: &str = "kern.hv_support: 1\nhw.memsize: 8589934592\n\
    machdep.cpu.brand_string: Intel(R) Core(TM) i5-8210Y CPU @ 1.60GHz\n";
const TAHOE: &str = "ProductName:\t\tmacOS\nProductVersion:\t\t26.1\nBuildVersion:\t\t25B78\n";
const MOJAVE: &str = "ProductName:\tMac OS X\nProductVersion:\t10.14.6\nBuildVersion:\t18G9323\n";

fn mac(sysctl: &str, sw_vers: &str, free: u64) -> Here {
    let c = mac_chip(sysctl);
    Here {
        kind: Kind::Mac,
        arch: c.arch,
        chip: c.chip,
        system: mac_system(sw_vers),
        rootless: None,
        virtualization: c.virtualization,
        memory: c.memory,
        memory_for_apps: c.memory.map(|_| 2 * GB),
        disk: Some(free),
        home_disk: Some(free),
        again: false,
    }
}

fn windows(name: &str, version: &str, arch_: &str, memory: u64) -> Here {
    Here {
        kind: Kind::Windows,
        arch: Some(arch(arch_)),
        chip: chip("AMD Ryzen 7 5800X 8-Core Processor"),
        system: windows_system(name, version),
        rootless: None,
        memory: Some(memory),
        memory_for_apps: None,
        ..Here::plenty()
    }
}

/// The IDs that stop `entry`.
fn stopped(entry: Offer, here: &Here) -> Vec<String> {
    let all = look(entry, here).into_iter();
    all.filter(|c| c.wrong.is_some()).map(|c| c.id).collect()
}

fn said(entry: Offer, here: &Here) -> String {
    wrong(&look(entry, here)).unwrap()
}

const ALL: [Offer; 4] = [
    Offer::Apps,
    Offer::Models,
    Offer::ClaudeSessions,
    Offer::RemoteControl,
];

#[test]
fn the_answers_are_taken_apart() {
    let m = mac_chip(M1);
    assert_eq!(m.arch, Some(Arch::Arm64));
    assert_eq!(m.chip.as_deref(), Some("Apple M1 Pro"));
    assert_eq!((m.memory, m.virtualization), (Some(16 * GB), Some(true)));
    let i = mac_chip(INTEL);
    assert_eq!(i.arch, Some(Arch::X64));
    assert_eq!(i.chip.as_deref(), Some("Intel Core i5-8210Y"));
    // Nothing answered is not an Intel Mac.
    assert_eq!(mac_chip(""), MacChip::default());
    assert_eq!(mac_system(TAHOE).unwrap().version, "26.1");
    assert_eq!(mac_system(MOJAVE).unwrap().version, "10.14.6");
    assert_eq!(mac_system("sw_vers: not found"), None);

    let d = linux_system(DEBIAN).unwrap();
    assert_eq!(
        (d.version.as_str(), &d.like[..]),
        ("12", &["debian".into()][..])
    );
    let mint = linux_system("NAME=\"Linux Mint\"\nID=linuxmint\nID_LIKE=\"ubuntu debian\"\n");
    assert_eq!(mint.unwrap().like, ["linuxmint", "ubuntu", "debian"]);
    assert_eq!(linux_system(""), None);
    assert_eq!(podman("podman version 4.3.1\n"), Some((4, 3)));
    assert_eq!(podman("podman version 6.2.1"), Some((6, 2)));
    assert_eq!(podman("podman version 5.0.0-dev"), Some((5, 0)));
    assert_eq!(podman("Error: x"), None);

    let w = windows_system("Windows 11 Pro", "24H2 (26100.1742)").unwrap();
    assert_eq!((w.version.as_str(), w.build), ("24H2", Some(26100)));
    let old = windows_system("Windows 10 Pro", "17134.1").unwrap();
    assert_eq!((old.version.as_str(), old.build), ("", Some(17134)));
    assert_eq!(windows_system("Windows 11 Pro", ""), None);
    assert_eq!((arch("AMD64"), arch("ARM64")), (Arch::X64, Arch::Arm64));
    assert_eq!(arch("riscv64"), Arch::Other);
}

#[test]
fn a_computer_with_plenty_is_stopped_by_nothing() {
    let all = [
        Here::plenty(),
        mac(M1, TAHOE, 100 * GB),
        windows("Windows 11 Pro", "24H2 (26100.1742)", "AMD64", 16 * GB),
    ];
    for h in &all {
        for e in ALL {
            // No apps on Windows yet.
            let stops: &[&str] = match (h.kind, e) {
                (Kind::Windows, Offer::Apps) => &["system"],
                _ => &[],
            };
            assert_eq!(stopped(e, h), stops, "{e} {:?}", h.kind);
        }
    }
    let ids = |h| -> Vec<String> { look(Offer::Apps, h).into_iter().map(|c| c.id).collect() };
    assert_eq!(ids(&all[0]), ["chip", "system", "memory", "disk"]);
    assert_eq!(ids(&all[1]), ["chip", "system", "memory", "disk"]);
    assert_eq!(
        wrong(&look(Offer::Apps, &all[2])).unwrap(),
        "Apps need Linux or a Mac. This computer has Windows 11 Pro 24H2. It can run models; \
         apps not yet."
    );
    assert!(look(Offer::State, &all[0]).is_empty());
}

/// Each made to fail alone stops with its own ID and no other.
#[test]
fn each_check_fails_alone_and_all_fail_together() {
    type Spoil = (&'static str, fn(&mut Here));
    let linux: [Spoil; 4] = [
        ("chip", |h| h.arch = Some(Arch::Other)),
        ("system", |h| h.rootless.as_mut().unwrap().podman = None),
        ("memory", |h| h.memory = Some(GB)),
        ("disk", |h| h.disk = Some(GB)),
    ];
    let of_mac: [Spoil; 4] = [
        ("chip", |h| h.arch = Some(Arch::X64)),
        ("system", |h| h.system = mac_system(MOJAVE)),
        ("memory", |h| h.memory = Some(4 * GB)),
        ("disk", |h| h.disk = Some(19 * GB)),
    ];
    let of_windows: [Spoil; 4] = [
        ("chip", |h| h.arch = Some(Arch::Other)),
        ("system", |h| {
            h.system = windows_system("Windows 10 Pro", "1803 (17134.1)")
        }),
        ("memory", |h| h.memory = Some(2 * GB)),
        ("disk", |h| h.home_disk = Some(GB / 2)),
    ];
    let w = windows("Windows 11 Pro", "24H2 (26100.1742)", "AMD64", 16 * GB);
    for (whole, spoils, entries) in [
        (Here::plenty(), linux, &[Offer::Apps][..]),
        (mac(M1, TAHOE, 100 * GB), of_mac, &[Offer::Apps]),
        (w, of_windows, &[Offer::Models, Offer::ClaudeSessions]),
    ] {
        for &e in entries {
            let mut none = whole.clone();
            for (id, spoil) in &spoils {
                let mut h = whole.clone();
                spoil(&mut h);
                spoil(&mut none);
                assert_eq!(stopped(e, &h), [*id], "{e} {:?}", h.kind);
            }
            assert_eq!(stopped(e, &none), ["chip", "system", "memory", "disk"]);
        }
    }
}

/// None for each value in turn, on each system: never taken for a yes.
#[test]
fn what_cannot_be_read_stops_and_says_so() {
    type Spoil = (&'static str, fn(&mut Here));
    let spoils: [Spoil; 4] = [
        ("chip", |h| h.arch = None),
        ("system", |h| h.system = None),
        ("memory", |h| h.memory = None),
        ("disk", |h| (h.disk, h.home_disk) = (None, None)),
    ];
    for whole in [
        Here::plenty(),
        mac(M1, TAHOE, 100 * GB),
        windows("Windows 11 Pro", "24H2 (26100.1742)", "AMD64", 16 * GB),
    ] {
        // Apps on Windows are off whatever can be read.
        let off = |e: &Offer| *e == Offer::Apps && whole.kind == Kind::Windows;
        for e in ALL
            .into_iter()
            .filter(|e| !look(*e, &whole).is_empty() && !off(e))
        {
            for (id, spoil) in &spoils {
                let mut h = whole.clone();
                spoil(&mut h);
                let all = look(e, &h);
                let c = all.iter().find(|c| c.wrong.is_some()).unwrap();
                assert_eq!((c.id.as_str(), &c.found), (*id, &None), "{e} {:?}", h.kind);
                assert!(c.wrong.as_ref().unwrap().contains("could not be read"));
                assert_eq!(stopped(e, &h).len(), 1);
            }
        }
    }
    let mut h = Here::plenty();
    h.rootless.as_mut().unwrap().podman = Some(None);
    assert_eq!(stopped(Offer::Apps, &h), ["system"]);
    let mut m = mac(M1, TAHOE, 100 * GB);
    m.virtualization = None;
    assert!(said(Offer::Apps, &m).contains("could not be read"));
    h = Here::plenty();
    h.disk = None;
    assert_eq!(
        said(Offer::Apps, &h),
        "Apps need 2 GB of free disk. What this computer has could not be read. Restart it, and try again."
    );
}

// ── the computers people have ─────────────────────────────────────────────

#[test]
fn an_intel_mac_runs_claude_and_neither_apps_nor_models() {
    let h = mac(INTEL, TAHOE, 100 * GB);
    assert_eq!(
        said(Offer::Apps, &h),
        "Apps need Apple silicon. This Mac has Intel Core i5-8210Y. Use another computer for them."
    );
    assert_eq!(stopped(Offer::Models, &h), ["chip"]);
    assert_eq!(stopped(Offer::ClaudeSessions, &h), [""; 0]);
}

#[test]
fn an_old_mac_is_told_all_that_stops_it_and_keeps_the_rest() {
    let sonoma = TAHOE.replace("26.1", "14.7.2");
    let h = mac(M1, &sonoma, 100 * GB);
    assert_eq!(
        said(Offer::Apps, &h),
        "Apps need macOS 26 or newer. This Mac has macOS 14.7.2. Update macOS, and try again."
    );
    assert_eq!(stopped(Offer::ClaudeSessions, &h), [""; 0]);
    let older = mac(INTEL, MOJAVE, 5 * GB);
    assert_eq!(stopped(Offer::Apps, &older), ["chip", "system", "disk"]);
    assert_eq!(stopped(Offer::ClaudeSessions, &older), ["system"]);
    // What needs nothing of the computer is never stopped.
    assert!(look(Offer::State, &older).is_empty() && look(Offer::Awake, &older).is_empty());
}

#[test]
fn eight_gb_is_enough_and_a_mac_with_its_apps_here_needs_less_disk() {
    let eight = M1.replace("17179869184", "8589934592");
    let mut h = mac(&eight, TAHOE, 20 * GB);
    assert_eq!(stopped(Offer::Apps, &h), [""; 0]);
    h.disk = Some(20 * GB - 1);
    assert_eq!(
        said(Offer::Apps, &h),
        "Apps need 20 GB of free disk. This Mac has 19 GB free. Make room, and try again."
    );
    h.again = true;
    assert_eq!(stopped(Offer::Apps, &h), [""; 0]);
    // What apps leave the Mac, and room for them.
    h.disk = Some(7 * GB - 1);
    assert_eq!(stopped(Offer::Apps, &h), ["disk"]);
    // A PC of 8 GB keeps some for its graphics, and of 2 for its kernel.
    let pc = windows("Windows 11 Home", "23H2 (22631.1)", "AMD64", 7_900 * MB);
    assert_eq!(stopped(Offer::Models, &pc), [""; 0]);
    let small = Here {
        memory: Some(1_950 * MB),
        ..Here::plenty()
    };
    assert_eq!(stopped(Offer::Apps, &small), [""; 0]);
    let tiny = Here {
        memory: Some(400 * MB),
        ..Here::plenty()
    };
    assert!(said(Offer::Apps, &tiny).contains("This computer has 400 MB."));
}

#[test]
fn a_mac_in_a_virtual_one_may_not_run_the_small_linux() {
    let h = mac(
        &M1.replace("hv_support: 1", "hv_support: 0"),
        TAHOE,
        100 * GB,
    );
    let why = said(Offer::Apps, &h);
    assert!(
        why.contains("small Linux. This Mac has macOS 26.1, which may not."),
        "{why}"
    );
}

#[test]
fn a_linux_is_told_what_is_missing_and_how_to_get_it() {
    let with = |spoil: fn(&mut Rootless)| {
        let mut h = Here::plenty();
        spoil(h.rootless.as_mut().unwrap());
        h
    };
    assert_eq!(
        said(
            Offer::Apps,
            &with(|r| (r.podman, r.newuidmap) = (None, false))
        ),
        "Apps need systemd and podman 4.3 or newer. This computer has Debian GNU/Linux 13 with no \
         podman, no newuidmap. Run: sudo apt install -y podman uidmap slirp4netns passt \
         aardvark-dns catatonit dbus-user-session"
    );
    let old = said(Offer::Apps, &with(|r| r.podman = Some(Some((3, 4)))));
    assert!(old.contains("with podman 3.4. Update its system"), "{old}");
    assert!(said(Offer::Apps, &with(|r| r.cgroups2 = false)).contains("no cgroups v2"));
    assert!(said(Offer::Apps, &with(|r| r.systemd = false)).contains("no systemd. Use another"));
    let mut fedora = with(|r| r.podman = None);
    fedora.system = linux_system("NAME=\"Fedora Linux\"\nVERSION_ID=43\nID=fedora\n");
    assert!(said(Offer::Apps, &fedora).ends_with("Run: sudo dnf install -y podman"));
    let ok = look(Offer::Apps, &Here::plenty());
    assert_eq!(
        ok[1].found.as_deref(),
        Some("Debian GNU/Linux 13 with podman 5.4")
    );
}

#[test]
fn a_linux_nobody_named_is_not_refused_and_an_old_one_is() {
    let on = |os: &str| Here {
        system: linux_system(os),
        ..Here::plenty()
    };
    // Lemonade is built for Debian 13; Claude runs on 12.
    let why = said(Offer::Models, &on(DEBIAN));
    assert!(why.contains("Debian 13 or newer. This computer has Debian GNU/Linux 12."));
    assert_eq!(stopped(Offer::ClaudeSessions, &on(DEBIAN)), [""; 0]);
    let ubuntu = |v: &str| on(&format!("NAME=\"Ubuntu\"\nVERSION_ID=\"{v}\"\nID=ubuntu\n"));
    assert!(said(Offer::Models, &ubuntu("22.04")).contains("Ubuntu 24.04 or newer"));
    assert_eq!(stopped(Offer::Models, &ubuntu("24.04")), [""; 0]);
    assert_eq!(
        stopped(
            Offer::Models,
            &on("NAME=NixOS\nVERSION_ID=26.11\nID=nixos\n")
        ),
        [""; 0]
    );
    assert_eq!(
        stopped(Offer::Models, &on("NAME=\"Debian GNU/Linux\"\nID=debian\n")),
        [""; 0]
    );
}

#[test]
fn windows_is_told_by_its_build() {
    let ten = windows("Windows 10 Pro", "22H2 (19045.5011)", "AMD64", 16 * GB);
    assert_eq!(
        said(Offer::Models, &ten),
        "Models need Windows 11. This computer has Windows 10 Pro 22H2. Update Windows, and try again."
    );
    assert_eq!(stopped(Offer::RemoteControl, &ten), [""; 0]);
    let arm = windows("Windows 11 Home", "24H2 (26100.1)", "ARM64", 16 * GB);
    assert_eq!(stopped(Offer::Models, &arm), ["chip"]);
    assert_eq!(stopped(Offer::ClaudeSessions, &arm), [""; 0]);
}

// ── an app that is added ──────────────────────────────────────────────────

fn janitorr(memory: u64) -> Added {
    Added {
        names: vec!["Janitorr".into()],
        memory,
    }
}

#[test]
fn an_app_that_needs_more_memory_than_there_is_is_told_so() {
    let mut h = Here::plenty();
    h.memory_for_apps = Some(500 * MB);
    let why = wrong(&adding(&h, &janitorr(768 * MB), 0)).unwrap();
    assert_eq!(
        why,
        "Janitorr needs 768 MB of free memory. This computer has 500 MB free. Turn off another \
         app, and try again."
    );
    h.memory_for_apps = Some(768 * MB);
    assert_eq!(wrong(&adding(&h, &janitorr(768 * MB), 5 * GB)), None);
    // One that says nothing is asked only what every app is.
    h.memory_for_apps = None;
    assert_eq!(wrong(&adding(&h, &janitorr(0), 0)), None);
    assert!(wrong(&adding(&h, &janitorr(MB), 0))
        .unwrap()
        .contains("could not be read"));
    // A Mac's apps share what its Linux has.
    let m = mac(M1, TAHOE, 100 * GB);
    assert_eq!(wrong(&adding(&m, &janitorr(GB), GB)), None);
    assert!(wrong(&adding(&m, &janitorr(GB), GB + MB))
        .unwrap()
        .contains("2 GB for all its apps, and 1.1 GB of it is taken"));
}

/// A Mac says what its apps can have at most, whatever they have now.
#[test]
fn an_app_too_big_for_a_mac_is_told_the_numbers() {
    let of = |gb| {
        let mut m = mac(M1, TAHOE, 100 * GB);
        let all = crate::node::containers::AppsMemory::of(gb * GB);
        m.memory_for_apps = Some(all.for_apps() * MB);
        m
    };
    let photos = |mb| Added {
        names: vec!["Photos".into()],
        memory: mb * MB,
    };
    let why = |gb, mb, kept| wrong(&adding(&of(gb), &photos(mb), kept * MB));
    assert_eq!(why(8, 3200, 384), None);
    assert_eq!(
        why(8, 3200, 385).unwrap(),
        "Photos needs 3.2 GB of memory. This Mac has 3.5 GB for all its apps, and 385 MB of it is \
         taken. Turn off another app, and try again."
    );
    assert_eq!(
        why(8, 5760, 0).unwrap(),
        "Photos needs 5.7 GB of memory. This Mac has 3.5 GB for all its apps. Use a computer with \
         more memory."
    );
    assert_eq!((why(16, 5760, 1920), why(48, 5760, 18_304)), (None, None));
    assert!(why(16, 5760, 1921).is_some() && why(48, 5760, 18_305).is_some());
}

#[test]
fn an_apps_images_need_room_packed_and_unpacked() {
    let h = Here::plenty();
    let layer = |size| Layer {
        digest: "sha256:a".into(),
        size,
    };
    let two = Added {
        names: vec!["Janitorr".into(), "Immich".into()],
        memory: 0,
    };
    let c = fits(&h, &two, &[layer(GB / 2), layer(GB / 2)], Some(6 * GB));
    assert_eq!(
        c.wrong.as_deref(),
        Some("Janitorr and Immich need 7 GB of free disk. This computer has 6 GB free. Make room, and try again.")
    );
    assert_eq!(fits(&h, &two, &[layer(GB)], Some(7 * GB)).wrong, None);
    assert!(fits(&h, &two, &[], None).wrong.is_some());
    // On a Mac it is what a person reads there, with what apps leave of it.
    let m = mac(M1, TAHOE, 11 * GB);
    let c = fits(&m, &two, &[layer(GB)], Some(6 * GB));
    let says = "need 12 GB of free disk. This Mac has 11 GB free.";
    assert!(c.wrong.unwrap().contains(says));
}

// ── on the wire ───────────────────────────────────────────────────────────

/// An agent before this sends a switch with no checks, and a home before it
/// takes one that has them.
#[test]
fn an_older_agent_and_an_older_home_are_understood() {
    let old = r#"{"entry":"apps","label":"Run apps","what":"x","on":true}"#;
    let s: Switch = serde_json::from_str(old).unwrap();
    assert!(s.on && s.checks.is_empty());

    #[derive(Deserialize)]
    struct Before {
        entry: String,
        label: String,
        what: String,
        on: bool,
    }
    let mut now = vec![s];
    on_switches(&mut now, &Here::plenty());
    assert_eq!(now[0].checks.len(), 4);
    let sent = serde_json::to_string(&now[0]).unwrap();
    let b: Before = serde_json::from_str(&sent).unwrap();
    assert_eq!(
        (b.entry, b.label, b.what, b.on),
        ("apps".into(), "Run apps".into(), "x".into(), true)
    );
    // A check of a later agent has an ID this one does not know.
    let later = sent.replace("\"disk\"", "\"sleep\"");
    let s: Switch = serde_json::from_str(&later).unwrap();
    assert_eq!(s.checks[3].id, "sleep");
}

/// What a person is told to add by hand is what the installer adds.
#[test]
fn the_installer_brings_what_the_checks_ask_for() {
    let mut here = Here {
        kind: Kind::Linux,
        system: Some(System {
            like: vec!["ubuntu".into(), "debian".into()],
            ..Here::plenty().system.unwrap_or_default()
        }),
        ..Here::plenty()
    };
    here.rootless.as_mut().unwrap().podman = None;
    let said = look(Offer::Apps, &here);
    let wrong = said
        .iter()
        .filter_map(|c| c.wrong.as_deref())
        .collect::<Vec<_>>()
        .join(" ");
    let script = include_str!("../../../install.sh");
    let brings = script
        .lines()
        .find_map(|l| l.strip_prefix("APPS=\""))
        .unwrap();
    let brings = brings.trim_end_matches('"');
    assert!(
        wrong.contains(&format!("sudo apt install -y {brings}")),
        "{wrong}"
    );
}

#[test]
fn a_full_disk_is_named_with_what_to_do() {
    let h = Here::plenty();
    let room = Some(GB);
    let other = |free| vec![("/mnt/photos".to_string(), free)];
    let said = |system, apps, others: Vec<_>| full(&h, system, ("/var/lib/apps", apps), &others);
    assert_eq!(said(room, room, other(room)), None);
    assert_eq!(said(None, None, other(None)), None);
    assert_eq!(
        said(Some(0), Some(0), other(room)).unwrap(),
        "This computer's disk is full. Make room on it, and everything goes on by itself."
    );
    assert_eq!(
        said(room, Some(MB), other(room)).unwrap(),
        "The disk with the apps' data, /var/lib/apps, is full. Make room on it, and everything goes on by itself."
    );
    assert_eq!(
        said(room, room, other(Some(0))).unwrap(),
        "The disk with /mnt/photos is full. Make room on it, and everything goes on by itself."
    );
    let m = mac(M1, TAHOE, 5 * GB);
    assert_eq!(
        full(&m, Some(5 * GB), ("/there", Some(0)), &[]).unwrap(),
        "This Mac's disk is nearly full, and apps leave its last 5 GB free. Make room on it, and everything goes on by itself."
    );
}

/// The computer the tests run on is read, and fast enough to do as a page opens.
#[test]
fn this_computer_is_read_within_a_second() {
    let from = std::time::Instant::now();
    let h = crate::os::here();
    assert!(from.elapsed() < std::time::Duration::from_secs(1));
    assert!(h.arch.is_some() && h.memory.is_some() && h.disk.is_some());
}

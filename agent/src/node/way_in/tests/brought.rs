//! The program fetched from its maker, checked, and thrown away when it is not
//! the one of the tested list.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use daedalus_pins::{Build, List, Release, Thing};
use sha2::{Digest as _, Sha256};

use super::super::bring;
use super::super::keep::NotBrought;
use super::Folder;

/// Its maker, on this computer: gives `body` to whoever asks, and says it is
/// `says` long.
fn maker(body: Vec<u8>, says: usize) -> (String, Arc<AtomicUsize>) {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = asked.clone();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let at = format!("http://{}/its-maker/program/", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            count.fetch_add(1, Ordering::SeqCst);
            let _ = c.read(&mut [0; 4096]);
            let _ = write!(
                c,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {says}\r\n\r\n"
            );
            let _ = c.write_all(&body);
        }
    });
    (at, asked)
}

fn list(version: &str, from: &str, system: &str, body: &[u8]) -> List {
    let digest = format!("sha256:{}", hex::encode(Sha256::digest(body)));
    let build: Build =
        serde_json::from_value(serde_json::json!({ "digest": digest, "size": body.len() }))
            .unwrap();
    let now = Release {
        version: version.into(),
        from: Some(from.into()),
        builds: BTreeMap::from([(system.to_string(), build)]),
        data: daedalus_pins::Data::None,
        ..Default::default()
    };
    let thing = Thing {
        now,
        ..Default::default()
    };
    List {
        format: 1,
        made: String::new(),
        until: String::new(),
        things: BTreeMap::from([(bring::THING.to_string(), thing)]),
    }
}

fn program(folder: &Folder, system: &'static str) -> bring::Program {
    bring::Program {
        at: folder.0.join("program").join("way-in"),
        note: folder.0.join("program.json"),
        system,
        http: ureq::Agent::new(),
    }
}

#[test]
fn the_program_is_the_one_of_the_list_or_none() {
    let folder = Folder::new();
    let p = program(&folder, "linux-x64");
    let bring = |l: &List| p.bring(&[l], &|| false);
    let good = b"the program".to_vec();
    let wrong = b"a program!!".to_vec();

    // Another file of the same size, a longer one, and one that was cut.
    let (from, _) = maker(wrong.clone(), good.len());
    let one = list("1", &from, "linux-x64", &good);
    assert_eq!(bring(&one), Err(NotBrought::Wrong));
    let (from, _) = maker(b"the program and more".to_vec(), 20);
    let one = list("1", &from, "linux-x64", &good);
    assert_eq!(bring(&one), Err(NotBrought::Wrong));
    let (from, _) = maker(b"the".to_vec(), 3);
    let cut = bring(&list("1", &from, "linux-x64", &good));
    assert!(matches!(cut, Err(NotBrought::Said(_))), "{cut:?}");
    let left = std::fs::read_dir(folder.0.join("program")).unwrap();
    assert_eq!(left.count(), 0);

    let (from, asked) = maker(good.clone(), good.len());
    let one = list("1", &from, "linux-x64", &good);
    assert_eq!(bring(&one), Ok("1".into()));
    assert_eq!(std::fs::read(&p.at).unwrap(), good);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&p.at).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111, "{mode:o}");
    }
    // It is here: nobody is asked.
    assert_eq!(bring(&one), Ok("1".into()));
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    // Somebody changed it: it comes again before it is started.
    std::fs::write(&p.at, b"the pr0gram").unwrap();
    assert_eq!(bring(&one), Ok("1".into()));
    assert_eq!(asked.load(Ordering::SeqCst), 2);
    assert_eq!(std::fs::read(&p.at).unwrap(), good);

    // A later one that is not right: the tested one that is here goes on.
    let (from, _) = maker(wrong, good.len());
    let two = list("2", &from, "linux-x64", b"the 2nd one");
    assert_eq!(p.next(&[&two]).unwrap().version, "2");
    assert_eq!(bring(&two), Ok("1".into()));
    assert_eq!(std::fs::read(&p.at).unwrap(), good);
}

/// One file in a `.tgz`, as its maker packs it for a Mac.
fn packed(name: &str, body: &[u8]) -> Vec<u8> {
    let mut head = [0u8; 512];
    head[..name.len()].copy_from_slice(name.as_bytes());
    head[100..107].copy_from_slice(b"0000755");
    head[124..135].copy_from_slice(format!("{:011o}", body.len()).as_bytes());
    head[136..147].copy_from_slice(b"00000000000");
    head[148..156].copy_from_slice(b"        ");
    head[156] = b'0';
    head[257..265].copy_from_slice(b"ustar\x0000");
    let sum: u32 = head.iter().map(|b| u32::from(*b)).sum();
    head[148..155].copy_from_slice(format!("{sum:06o}\0").as_bytes());
    let mut tar = [&head[..], body].concat();
    tar.resize(tar.len().next_multiple_of(512) + 1024, 0);
    let mut z = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    z.write_all(&tar).unwrap();
    z.finish().unwrap()
}

#[test]
fn for_a_mac_it_is_unpacked() {
    let folder = Folder::new();
    let p = program(&folder, "mac-arm64");
    let file = packed("program", b"the program");
    let (from, _) = maker(file.clone(), file.len());
    let one = list("1", &from, "mac-arm64", &file);
    assert_eq!(p.bring(&[&one], &|| false), Ok("1".into()));
    assert_eq!(std::fs::read(&p.at).unwrap(), b"the program");
    assert_eq!(p.bring(&[&one], &|| false), Ok("1".into()));
}

#[test]
fn the_tested_list_has_it_for_each_system_that_runs_apps() {
    let list = crate::node::tested::built_in();
    let now = &list.things[bring::THING].now;
    let from = now.from.as_deref().unwrap();
    let name = bring::own_name(from).unwrap();
    let version = &now.version;
    let makers = format!("https://github.com/cloudflare/{name}/releases/download/{version}/");
    assert_eq!(from, makers);
    for system in ["linux-x64", "linux-arm64", "mac-x64", "mac-arm64"] {
        assert!(bring::file_for(system).is_some());
        assert!(now.builds[system].size > 1 << 20, "{system}");
    }
}

use super::*;

/// The size that worked is the one it starts with; a Mac with none kept, and
/// one from before sizes were kept, has the least.
#[test]
fn the_size_that_worked_is_kept_and_forgotten() {
    let dir = std::env::temp_dir().join(format!("daedalus-size-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let linux = Linux { dir: dir.clone() };
    let all = AppsMemory::of(crate::os::memory_bytes().unwrap());
    let now = || linux.memory().unwrap().now;
    assert_eq!(linux.memory(), Some(all.clone()));
    linux.works_with(all.most).unwrap();
    assert_eq!(now(), all.most);
    linux.least().unwrap();
    linux.least().unwrap();
    assert_eq!(now(), all.least);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_new_image_that_does_not_come_up_goes_back_and_is_not_tried_again() {
    let mut i = Images::default();
    assert!(i.take("one"));
    // The first has nothing before it.
    assert!(!i.back());
    i.works = true;
    assert!(!i.take("one"));

    assert!(i.take("two"));
    assert_eq!(i.previous.as_deref(), Some("one"));
    assert!(i.back());
    assert_eq!(i.current.as_deref(), Some("one"));
    assert!(!i.take("two"), "refused for good");

    // A third is another try, and one that never worked is not kept for it.
    assert!(i.take("three") && !i.works);
    assert!(i.take("four"));
    assert_eq!(i.previous.as_deref(), Some("one"));
    i.works = true;
    assert!(!i.back(), "one that worked is not left for a passing fault");
    // An older agent names the one before, which is still here.
    assert!(i.take("one"));
    assert_eq!(i.previous.as_deref(), Some("four"));
}

/// What apps wrote under one of those was lost at its next start, or is not found
/// again: it is no way back, and another comes before anything starts.
#[test]
fn a_linux_that_loses_what_apps_keep_is_never_started_again() {
    let v3 = "a39ca94155d95f0418a82495f8fcdbdd4e4b417bf78d4df3d170de8fb7cfcd6b";
    let mut i = Images::default();
    assert!(i.take(v3));
    i.works = true;
    assert!(i.take("four") && !i.back());
    assert_eq!(i.current.as_deref(), Some("four"));

    let dir = std::env::temp_dir().join(format!("daedalus-loses-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("images").join(v3)).unwrap();
    let linux = Linux { dir: dir.clone() };
    let mut here = Images::default();
    here.take(v3);
    linux.write("image.json", &here).unwrap();
    // Not to remove the apps either: what they keep is brought over first.
    for stays in [true, false] {
        assert_ne!(linux.image(stays, &|| true), Ok(here.clone()));
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The list an agent is built with has a Linux it can talk to; a word it does
/// not know, and an image for another processor, are left alone.
#[test]
fn the_list_has_a_linux_for_this_agent() {
    let text = include_bytes!("../../../../nix/tested/list.json");
    let mut list = List::read(text).unwrap();
    let ours = listed(&[&list], None).expect("make a new image and put it on the list");
    let (url, build) = parts(&ours).unwrap();
    assert!(url.starts_with("https://") && build.unpacked.is_some());
    // A later one that talks another way: the one before it still serves.
    let linux = list.things.get_mut("mac-linux").unwrap();
    linux.before = vec![linux.now.clone()];
    linux.now.needs = vec!["linux-99".into()];
    linux.now.version = "99".into();
    assert_eq!(listed(&[&list], None), Some(ours));
    list.things.get_mut("mac-linux").unwrap().before.clear();
    assert_eq!(listed(&[&list], None), None);
}

/// Newer than any list, or not known to one: it goes on running.
#[test]
fn the_linux_that_is_here_stays_when_no_list_has_a_newer_one() {
    let dir = std::env::temp_dir().join(format!("daedalus-linux-here-{}", std::process::id()));
    let sha = "ab".repeat(32);
    std::fs::create_dir_all(dir.join("images").join(&sha)).unwrap();
    let linux = Linux { dir: dir.clone() };
    let mut here = Images::default();
    here.take(&sha);
    linux.write("image.json", &here).unwrap();
    let mut release = listed(&lists(), None).unwrap();
    release.version = "99".into();
    let file = format!("images/{sha}/release.json");
    linux.write(&file, &release).unwrap();
    assert_eq!(linux.image(false, &|| false), Ok(here));
    // One that talks another way serves nobody.
    release.needs = vec!["linux-99".into()];
    linux.write(&file, &release).unwrap();
    assert_eq!(linux.image(false, &|| true), Err("stopping".into()));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// helper.swift and this agree on what neither can import from the other.
#[test]
fn the_helper_says_the_same() {
    use crate::node::containers::calls::{CALLS, DOOR};
    let swift = include_str!("../../../macos/linux/helper.swift");
    for line in [
        format!("let revision = {REVISION}\n"),
        format!("let folderPlaces = {PLACES}\n"),
        format!("let callsPort: UInt32 = {CALLS}\n"),
        format!("let doorPort: UInt32 = {DOOR}\n"),
        "\"{\\\"time\\\":{\\\"ms\\\":\\(now)}}\"".into(),
        "\"\\\"stop\\\"\"".into(),
    ] {
        assert!(swift.contains(&line), "{line}");
    }
    let said = |c: &Call| serde_json::to_string(c).unwrap();
    assert_eq!(said(&Call::Time { ms: 5 }), r#"{"time":{"ms":5}}"#);
    assert_eq!(said(&Call::Stop), r#""stop""#);
}

/// A pinned download from a server of its own on this Mac.
fn served(body: Vec<u8>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/linux.tar.xz", l.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let _ = c.read(&mut [0; 4096]);
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", body.len());
        let _ = c.write_all(head.as_bytes());
        let _ = c.write_all(&body);
    });
    url
}

#[test]
fn only_the_pinned_image_is_kept() {
    let dir = std::env::temp_dir().join(format!("daedalus-linux-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (src, images) = (dir.join("src"), dir.join("images"));
    std::fs::create_dir_all(&src).unwrap();
    for f in ["kernel", "initrd", "root.img"] {
        std::fs::write(src.join(f), f).unwrap();
    }
    let mut tar = Command::new("/usr/bin/tar");
    tar.arg("-cJf").arg(dir.join("t")).arg("-C").arg(&src);
    tar.args(["kernel", "initrd", "root.img"]);
    exec::stdout_or(tar, QUICK, Text::Lossy).unwrap();
    let body = std::fs::read(dir.join("t")).unwrap();
    let (size, sha) = hash(&mut &body[..], std::io::sink(), &|| false).unwrap();
    let build = Build {
        digest: format!("sha256:{sha}"),
        size,
        unpacked: None,
    };
    let get = |body: &[u8], off: bool| fetch(&served(body.to_vec()), &build, &images, &|| off);

    let mut other = body.clone();
    other[40] ^= 1;
    let mut longer = body.clone();
    longer.push(0);
    for bad in [&other[..], &longer, &body[..body.len() - 1]] {
        assert!(get(bad, false).is_err());
        assert!(!images.join(&sha).exists());
    }
    // Switched off while it comes: given up, and nothing of it is kept.
    let off = get(&body, true).unwrap_err();
    assert!(off.contains("given up"), "{off}");
    assert!(!images.join(&sha).exists());
    get(&body, false).unwrap();
    let kept = std::fs::read_to_string(images.join(&sha).join("root.img")).unwrap();
    assert_eq!(kept, "root.img");
    assert!(!images.join("new").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_call_is_a_line_each_way_and_is_given_up_when_told() {
    let never = || false;
    let answer = |with: &'static [u8]| {
        let (a, mut b) = UnixStream::pair().unwrap();
        std::thread::spawn(move || {
            let mut line = String::new();
            BufReader::new(b.try_clone().unwrap())
                .read_line(&mut line)
                .unwrap();
            assert_eq!(line, "{\"host_id\":5}\n");
            b.write_all(with).unwrap();
        });
        ask::<u32>(a, &Call::HostId(5), QUICK, &never)
    };
    assert_eq!(answer(b"{\"Ok\":100004}\n"), Ok(100_004));
    assert_eq!(answer(b"{\"Err\":\"no\"}\n"), Err(Off::Said("no".into())));
    // Cut in the middle: whether it was done is not known, so not `NotThere`.
    let cut = answer(b"{\"Ok\":1");
    assert!(matches!(cut, Err(Off::Said(why)) if why.contains("went away")));

    let (a, _held) = UnixStream::pair().unwrap();
    let told = ask::<u32>(a, &Call::HostId(5), QUICK, &|| true);
    assert_eq!(told, Err(Off::Said("stopped".into())));
}

#[test]
fn a_folder_keeps_its_place_while_others_come_and_go() {
    let set = |f: &[&str]| f.iter().map(|f| f.to_string()).collect::<BTreeSet<_>>();
    let one = at_places(&BTreeMap::new(), &set(&["/b", "/c"])).unwrap();
    assert_eq!((&*one["folder0"], &*one["folder1"]), ("/b", "/c"));
    let two = at_places(&one, &set(&["/a", "/c"])).unwrap();
    assert_eq!((&*two["folder0"], &*two["folder1"]), ("/a", "/c"));
    let many: BTreeSet<String> = (0..=PLACES).map(|n| format!("/{n}")).collect();
    assert!(at_places(&two, &many).is_err());
}

/// Switched off while another image is named: the one here removes the apps.
#[test]
fn to_remove_the_apps_no_other_image_is_brought() {
    let dir = std::env::temp_dir().join(format!("daedalus-leaving-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("images/old")).unwrap();
    let linux = Linux { dir: dir.clone() };
    let kept = Images {
        current: Some("old".into()),
        works: true,
        ..Images::default()
    };
    linux.write("image.json", &kept).unwrap();
    let asked = std::cell::Cell::new(false);
    let stopping = || {
        asked.set(true);
        true
    };
    assert_eq!(linux.image(true, &stopping), Ok(kept));
    assert!(!asked.get(), "a download was begun");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// It is not the image's fault: that one stays, and so does the size it has.
#[test]
fn a_size_that_does_not_start_leaves_the_image_and_the_size() {
    let dir = std::env::temp_dir().join(format!("daedalus-size-no-{}", std::process::id()));
    let (new, before) = ("cd".repeat(32), "ef".repeat(32));
    std::fs::create_dir_all(dir.join("images").join(&new)).unwrap();
    let linux = Linux { dir: dir.clone() };
    // One that did not prove itself yet would be gone back from.
    let here = Images {
        current: Some(new),
        previous: Some(before),
        ..Images::default()
    };
    linux.write("image.json", &here).unwrap();
    // The program that runs it is not beside a test: nothing starts.
    let did = linux.raise(&BTreeSet::new(), Some(4096), false, &|| false);
    assert!(did.is_err());
    assert_eq!(linux.images(), Ok(here));
    assert!(!dir.join(SIZE).exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

use super::*;

struct Own(PathBuf);

impl Drop for Own {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn own(name: &str) -> (Own, Left) {
    let dir = std::env::temp_dir().join(format!("daedalus-left-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("left")).unwrap();
    for n in ["100", "101"] {
        std::fs::write(dir.join(format!("left/{n}.img")), vec![0; 600]).unwrap();
    }
    let left = Left::new(&dir);
    (Own(dir), left)
}

fn said(all: &[(&str, Step)]) -> Brought {
    let all = all.iter().map(|(d, s)| ((*d).into(), *s));
    Brought {
        disks: all.collect(),
        beside: Vec::new(),
    }
}

#[test]
fn a_disk_goes_only_once_it_was_seen_to_last() {
    let (dir, left) = own("goes");
    assert_eq!(left.disks(), ["left-100", "left-101"]);
    let copied = said(&[("left-100", Step::Copied), ("left-101", Step::Copied)]);
    assert_eq!(left.said(&copied), Ok(true));
    assert_eq!(left.disks().len(), 2);
    // One Linux was not given is not its to speak of.
    let done = said(&[("left-100", Step::Checked), ("left-7", Step::Nothing)]);
    assert_eq!(left.said(&done), Ok(false));
    assert_eq!(left.disks(), ["left-101"]);
    assert!(left.any());
    left.said(&said(&[("left-101", Step::Nothing)])).unwrap();
    assert!(!left.any());
    // Not put aside yet: it counts already.
    std::fs::write(dir.0.join("system.img"), "x").unwrap();
    assert!(left.any());
    assert!(Left::is("system.img".as_ref()) && Left::is("left".as_ref()));
    assert!(!Left::is("root.img".as_ref()));
}

#[test]
fn a_person_reads_what_is_missing_and_where_it_is() {
    let (dir, left) = own("words");
    std::fs::write(dir.0.join("system.img"), vec![0; 2_000_000]).unwrap();
    assert_eq!(left.most(), 2_001_200);
    assert_eq!(left.no_room_yet(2_001_200), None);
    let why = left.no_room_yet(1).unwrap();
    assert!(
        why.contains("needs 3 MB more. Nothing was stopped"),
        "{why}"
    );
    for said in ["no room: 70", "cp: a disk fault"] {
        let why = left.not_brought(said);
        assert!(why.starts_with(STOPS) && why.contains("Nothing was deleted"));
        assert!(
            why.contains(&dir.0.join("left").display().to_string()),
            "{why}"
        );
    }
    assert!(left.not_brought("no room: 70").contains("needs 70 MB free"));
}

/// helper.swift refuses the one that loses them by itself: it may run first.
#[test]
fn the_helper_refuses_the_same_image() {
    let swift = include_str!("../../macos/linux/helper.swift");
    let losing = NOT_ANY_MORE[2];
    assert!(swift.contains(&format!("let losing = [\"{losing}\"]")));
    assert!(not_any_more(losing) && !not_any_more("another"));
}

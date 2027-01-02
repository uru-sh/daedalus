use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};

struct Here {
    top: PathBuf,
    p: Places,
}

impl Drop for Here {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

/// An older disk's apps in `from`, and the lasting one in `base`.
fn here(name: &str) -> Here {
    let top = std::env::temp_dir().join(format!("daedalus-brought-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&top);
    let notes = top.join("from/notes/data");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::create_dir_all(shelf(&top.join("base"))).unwrap();
    std::fs::write(notes.join("one"), "first").unwrap();
    std::fs::set_permissions(notes.join("one"), PermissionsExt::from_mode(0o640)).unwrap();
    std::fs::hard_link(notes.join("one"), notes.join("two")).unwrap();
    symlink("/nowhere/at all", notes.join("link")).unwrap();
    let holes = std::fs::File::create(notes.join("holes")).unwrap();
    holes.set_len(30 << 20).unwrap();
    let ids = Ids {
        uid: 900,
        gid: 900,
        range: 100_000,
        group_range: 100_000,
    };
    let base = top.join("base");
    let room = 1 << 30;
    Here {
        top,
        p: Places { base, ids, room },
    }
}

impl Here {
    /// As `one`, with the disk mounted at `from`, in the start `start`.
    fn step(&self, disk: &str, start: &str) -> Result<Step, String> {
        let file = self.p.base.join("brought").join(format!("{disk}.json"));
        match read(&file)? {
            Some(record) => again(disk, &file, record, &self.p, start),
            None => copy(disk, &self.top.join("from"), &file, &self.p, start),
        }
    }
    /// What the app at `path` has on the lasting disk.
    fn own(&self, path: &str) -> PathBuf {
        shelf(&self.p.base).join(path)
    }
    fn text_of(&self, path: &str) -> String {
        std::fs::read_to_string(self.own(path)).unwrap_or_else(|e| e.to_string())
    }
    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.p.base.join(path)).unwrap_or_else(|e| e.to_string())
    }
}

#[test]
fn it_is_whole_in_its_place_and_checked_by_a_later_start_alone() {
    let h = here("whole");
    assert_eq!(h.step("left-1", "a"), Ok(Step::Copied));
    let was = look(&h.top.join("from/notes")).unwrap();
    assert_eq!(was, look(&h.own("notes")).unwrap());
    assert!(was[Path::new("data/two")].same.is_some());
    assert_eq!(h.step("left-1", "a"), Ok(Step::Copied), "the same start");
    assert_eq!(h.step("left-1", "b"), Ok(Step::Checked));
    // The app works on, and the Mac was cut before it took the disk away.
    std::fs::write(h.own("notes/data/one"), "changed").unwrap();
    assert_eq!(h.step("left-1", "c"), Ok(Step::Checked));
    assert_eq!(h.text_of("notes/data/one"), "changed");
}

#[test]
fn what_is_not_the_same_after_a_start_keeps_the_disk() {
    let h = here("differs");
    h.step("left-1", "a").unwrap();
    std::fs::remove_file(h.own("notes/data/link")).unwrap();
    let why = h.step("left-1", "b").unwrap_err();
    assert!(why.contains("the copy of notes is not the same"), "{why}");
}

#[test]
fn a_folder_that_is_there_stays_in_use_and_each_other_one_is_kept() {
    let h = here("two");
    std::fs::create_dir_all(h.own("notes/data")).unwrap();
    std::fs::write(h.own("notes/data/one"), "older").unwrap();
    h.step("left-1", "a").unwrap();
    h.step("left-2", "a").unwrap();
    assert_eq!(h.text_of("notes/data/one"), "older");
    for disk in ["left-1", "left-2"] {
        assert_eq!(h.text(&format!("beside/notes/{disk}/data/one")), "first");
    }
    let all = beside(&h.p.base).unwrap();
    assert_eq!(all.len(), 2);
    assert!(all[0].at > 1_700_000_000 && all[0].size > 30 << 20);
    // A person takes the other one, and then this one again.
    other(&h.p.base, "notes").unwrap();
    assert_eq!(h.text_of("notes/data/one"), "first");
    assert_eq!(beside(&h.p.base).unwrap().len(), 2);
    for no in ["", "../notes", "films"] {
        assert!(other(&h.p.base, no).is_err(), "{no}");
    }
}

#[test]
fn cut_anywhere_it_goes_on() {
    // In the middle of the copy: half a file, and no record.
    let h = here("cut");
    let half = h.p.base.join("brought/left-1.new/notes/data");
    std::fs::create_dir_all(&half).unwrap();
    std::fs::write(half.join("one"), "fi").unwrap();
    std::fs::write(half.join("stray"), "of another try").unwrap();
    assert_eq!(h.step("left-1", "a"), Ok(Step::Copied));
    assert_eq!(h.text_of("notes/data/one"), "first");

    // Written down, and not renamed yet.
    let new = h.p.base.join("brought/left-1.new");
    std::fs::create_dir_all(&new).unwrap();
    std::fs::rename(h.own("notes"), new.join("notes")).unwrap();
    assert_eq!(h.step("left-1", "b"), Ok(Step::Checked));
    assert_eq!(h.text_of("notes/data/one"), "first");
}

#[test]
fn without_room_nothing_is_begun() {
    let mut h = here("room");
    h.p.room = 1000;
    assert!(h.step("left-1", "a").unwrap_err().starts_with(NO_ROOM));
    assert!(!there(&h.p.base.join("brought")));
}

#[test]
fn a_store_of_podman_goes_only_when_it_is_of_another_path() {
    let h = here("store");
    let store = h.top.join("home/.local/share/containers/storage");
    let see = |path: &str| {
        std::fs::create_dir_all(&store).unwrap();
        std::fs::write(
            store.join("db.sql"),
            format!("SQLite\0\u{1}{path}/.local/x"),
        )
        .unwrap();
        store_of_another_name(&h.top.join("home")).unwrap();
        there(&store)
    };
    assert!(see(&h.top.join("home").display().to_string()));
    assert!(!see("/var/lib/other-apps/home"));
    store_of_another_name(&h.top.join("home")).unwrap();
}

#[test]
fn a_disk_without_apps_has_nothing() {
    let h = here("none");
    std::fs::remove_dir_all(h.top.join("from/notes")).unwrap();
    assert_eq!(h.step("left-1", "a"), Ok(Step::Nothing));
}

#[test]
fn owners_are_translated_by_what_both_say() {
    let (passwd, sub) = (
        "root:x:0:0::/:/bin/sh\nuru-apps:x:999:998::/h:/no\n",
        "uru-apps:165536:65536\n",
    );
    let was = ids(passwd, sub, sub, USER).unwrap();
    let is = here("ids").p.ids;
    assert_eq!(
        translated(was, is),
        "u:0:0:1 u:999:900:1 u:165536:100000:65536 g:0:0:1 g:998:900:1 g:165536:100000:65536"
    );
    assert_eq!(ids(passwd, "", sub, USER), None);
}

use super::*;
use daedalus_pins::{by_itself, Build, Data};

const MAC: &str = "mac-arm64";
const V3: &str = "a39ca94155d95f0418a82495f8fcdbdd4e4b417bf78d4df3d170de8fb7cfcd6b";
/// All that 0.5.4 and 0.5.5 know: `listed()` in their os/macos/linux.rs.
const OLD: [&str; 1] = ["linux-2"];

fn image(version: &str, sha: &str, needs: &[String]) -> Release {
    let build = Build {
        digest: format!("sha256:{sha}"),
        size: 1,
        unpacked: None,
    };
    Release {
        version: version.into(),
        from: Some("https://example.org/linux".into()),
        builds: [(MAC.into(), build)].into(),
        needs: needs.to_vec(),
        data: Data::Same,
        ..Release::default()
    }
}

fn list(now: Release, before: Vec<Release>) -> List {
    List {
        format: 1,
        made: String::new(),
        until: String::new(),
        things: [("mac-linux".into(), Thing { now, before })].into(),
    }
}

fn three() -> Release {
    image("3", V3, &[Word::Talk.said()])
}

/// Nobody has to wait with the list until the agent is out.
#[test]
fn an_agent_that_would_lose_what_apps_keep_leaves_a_new_linux_alone() {
    let four = image("4", &"ab".repeat(32), &needs());
    let new = list(four.clone(), vec![three()]);
    let old =
        |runs: Option<&Release>| by_itself([&new.things["mac-linux"]], runs, MAC, &OLD).cloned();
    assert_eq!(old(Some(&three())), None, "it stays with v3");
    assert_eq!(old(None), Some(three()), "and begins with it");
    // This one takes it, from nothing and from v3, and never v3.
    for runs in [None, Some(&three())] {
        assert_eq!(listed(&[&new], runs, MAC), Some(four.clone()));
    }
    let only_old = list(three(), vec![]);
    assert_eq!(listed(&[&only_old], None, MAC), None);
    // A list from before it: then the one the agent was built with.
    assert_eq!(listed(&[&only_old, &new], None, MAC), Some(four));
}

/// Back to 0.5.5: the image that has all the apps keep goes on.
#[test]
fn an_agent_that_goes_back_keeps_the_linux_that_has_everything() {
    let four = image("4", &"ab".repeat(32), &needs());
    let here = beside_it(&four);
    assert_eq!(here.needs, OLD);
    assert!(here.known(&OLD) && can(&here) && can(&four));
    let lists = [list(four, vec![three()]), list(three(), vec![])];
    let things = lists.iter().map(|l| &l.things["mac-linux"]);
    assert_eq!(by_itself(things, Some(&here), MAC, &OLD), None);
}

#[test]
fn an_image_that_talks_another_way_is_not_started() {
    let sha = "cd".repeat(32);
    for needs in [&["linux-99".to_string()][..], &[Word::Brings.said()], &[]] {
        assert!(!can(&image("9", &sha, needs)), "{needs:?}");
    }
    let other = image("9", &sha, &["linux-99".into()]);
    assert_eq!(beside_it(&other), other);
}

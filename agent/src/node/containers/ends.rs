//! How the parts of an app end: how often, and whether for want of memory.

use super::render;
use super::runner::{Containers, Machine};
use daedalus_plan::document::App;
use std::time::{Duration, Instant};

/// A part that ended this often in `WITHIN` is left alone for `PAUSE`:
/// podman starts it again the moment it ends, several times a second.
const CRASHES: usize = 5;
const WITHIN: Duration = Duration::from_secs(300);
const PAUSE: Duration = Duration::from_secs(60);
/// An end for want of memory is said this long.
const SAID: Duration = Duration::from_secs(24 * 60 * 60);
/// The kernel ends a process, and its container ends within this many seconds.
const JUST: u64 = 5;
/// What such a part did, for a person: true at its own limit, and on a full computer.
pub(super) const TOO_MUCH: &str = "ran out of memory";

#[derive(Default)]
pub(super) struct Crashes {
    /// Podman's own count at the last look.
    pub(super) seen: Option<u32>,
    pub(super) at: Vec<Instant>,
    held: Option<Instant>,
    /// The start podman was last asked about, and whether that one runs.
    pub(super) asked: Option<(u64, bool)>,
    /// Whether the end that it rests after was for want of memory. Its container
    /// is gone by the next look, and podman with it.
    pub(super) rests: bool,
    /// When it last ended for want of memory.
    too_much: Option<Instant>,
}

impl Crashes {
    pub(super) fn count(&mut self, restarts: u32, now: Instant) {
        let new = restarts.saturating_sub(self.seen.unwrap_or(restarts));
        self.seen = Some(restarts);
        let new = (new as usize).min(CRASHES);
        self.at.extend(std::iter::repeat_n(now, new));
    }

    /// Whether it is left alone now.
    pub(super) fn held(&mut self, now: Instant) -> bool {
        self.at.retain(|at| now.duration_since(*at) < WITHIN);
        if self.at.len() >= CRASHES {
            // Ending once after the rest is enough for the next.
            self.at = vec![now; CRASHES - 1];
            self.held = Some(now + PAUSE);
        }
        self.held.is_some_and(|until| now < until)
    }

    pub(super) fn too_much(&self, now: Instant) -> bool {
        self.too_much
            .is_some_and(|at| now.duration_since(at) < SAID)
    }
}

impl<M: Machine> Containers<M> {
    /// Which of those that started or ended since the last look had ended for
    /// want of memory.
    pub(super) fn ask_why(&mut self, new: &[(String, (u64, bool))], now: Instant) {
        for (name, (started, running)) in new {
            if !self.wanted_more(name, *started) {
                continue;
            }
            let since = Duration::from_secs(crate::who::now().saturating_sub(*started));
            let at = match running {
                true => now.checked_sub(since),
                false => Some(now),
            };
            if let (Some(at), Some(all)) = (at, self.crashes.get_mut(name)) {
                all.too_much = Some(at);
            }
        }
    }

    /// Whether the end around `at`, a time in seconds since 1970, was for want
    /// of memory: it has to have been a kill, and podman or the kernel says
    /// which one. Nothing is known of an end before the computer started.
    pub(super) fn wanted_more(&mut self, name: &str, at: u64) -> bool {
        let since = at.saturating_sub(WITHIN.as_secs()).to_string();
        if self.died(name, &since).last().map(String::as_str) != Some("137") {
            return false;
        }
        let what = "--format={{.State.OOMKilled}} {{.Id}} {{.State.FinishedAt.UnixMilli}}";
        let said = self.podman(&["container", "inspect", what, name]);
        let said = said.unwrap_or_default();
        let mut said = said.split_whitespace();
        // Podman's flag stays for every later end, and podman 4.9 never sets it.
        if said.next() == Some("true") {
            return true;
        }
        let (Some(id), Some(Ok(ended))) = (said.next(), said.next().map(str::parse::<u64>)) else {
            return false;
        };
        let log = self.m.kernel_log((ended / 1000).saturating_sub(JUST));
        let Some(killed) = kernel_killed(&log, id, ended) else {
            return false;
        };
        // It ended once since then: not an earlier end, with a later one after it.
        let since = format!("{}.{:06}", killed / 1_000_000, killed % 1_000_000);
        self.died(name, &since).len() <= 1
    }

    /// The exit codes a container ended with since then, the newest last.
    fn died(&mut self, name: &str, since: &str) -> Vec<String> {
        let ends = self.podman(&[
            "events",
            "--stream=false",
            &format!("--since={since}"),
            &format!("--filter=container={name}"),
            "--filter=event=died",
            "--format={{.ContainerExitCode}}",
        ]);
        let ends = ends.unwrap_or_default();
        ends.split_whitespace().map(String::from).collect()
    }

    /// An app of which a part ended lately because it needed more memory.
    pub(super) fn too_much(&self, id: &str, app: &App) -> bool {
        let now = self.m.now();
        let mut parts = app.runs.keys().map(|run| render::container(id, run));
        parts.any(|name| self.crashes.get(&name).is_some_and(|c| c.too_much(now)))
    }
}

/// When the kernel last ended a process of this container for want of memory,
/// in microseconds since 1970, if that was just before `ended`, in milliseconds:
/// a part of an app may be killed while the app goes on. `log` is the journal's
/// JSON, a line each.
fn kernel_killed(log: &str, id: &str, ended: u64) -> Option<u64> {
    let just = (ended.saturating_sub(JUST * 1000))..=(ended + 1000);
    let line = |line: &str| {
        let line: serde_json::Value = serde_json::from_str(line).ok()?;
        let at: u64 = line["__REALTIME_TIMESTAMP"].as_str()?.parse().ok()?;
        let words = line["MESSAGE"].as_str()?.strip_prefix("oom-kill:")?;
        // The process's own name comes after this, so it cannot stand for it.
        let (group, _) = words.split_once(",task_memcg=")?.1.split_once(",task=")?;
        let of = |part: &str| part.trim_end_matches(".scope").strip_prefix("libpod-") == Some(id);
        (just.contains(&(at / 1000)) && group.split('/').any(of)).then_some(at)
    };
    log.lines().filter_map(line).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "b05168db635becc1196c41647e1dde61cf190c486c5345598a02b5d1eb45d2be";
    const OTHER: &str = "927bc8d86281562de6c8fc637588f4b3d1d1028120a0f6e0fe6cfff849b3f9c7";
    /// When it was killed, in microseconds; it ended 40 ms later.
    const AT: u64 = 1_798_670_633_120_000;
    const ENDED: u64 = 1_798_670_633_160;

    /// As Ubuntu 24.04's kernel 6.8 writes it.
    fn words(id: &str) -> String {
        let group =
            format!("/user.slice/user-999.slice/user@999.service/user.slice/libpod-{id}.scope");
        format!(
            "oom-kill:constraint=CONSTRAINT_MEMCG,nodemask=(null),cpuset=user.slice,\
             mems_allowed=0,oom_memcg={group},task_memcg={group}/container,task=tail,pid=5119,uid=999"
        )
    }

    fn at(at: u64, words: &str) -> String {
        let at = at.to_string();
        serde_json::json!({"__REALTIME_TIMESTAMP": at, "MESSAGE": words}).to_string() + "\n"
    }

    #[test]
    fn the_kernel_s_line_is_of_that_container_and_that_end() {
        let killed = |log: &str| kernel_killed(log, ID, ENDED);
        let its = words(ID);
        let more = "Memory cgroup out of memory: Killed process 5119 (tail) total-vm:66680kB";
        let log = at(AT, "tail invoked oom-killer: order=0") + &at(AT, &its) + &at(AT, more);
        assert_eq!(killed(&log), Some(AT));
        // The whole computer was full.
        let full = its.replace("CONSTRAINT_MEMCG", "CONSTRAINT_NONE");
        let full = full.replace("oom_memcg=", "global_oom,was=");
        assert_eq!(killed(&at(AT, &full)), Some(AT));
        assert_eq!(killed(&at(AT, &words(OTHER))), None);
        // A longer or a shorter name is another one's.
        assert_eq!(kernel_killed(&at(AT, &its), &ID[..12], ENDED), None);
        // Its end was a while after, or before.
        assert_eq!(killed(&at(AT - 6_000_000, &its)), None);
        assert_eq!(killed(&at(AT + 6_000_000, &its)), None);
        // Cut anywhere before the process, it says nothing.
        let whole = its.find(",task=").unwrap() + ",task=".len();
        for end in 0..whole {
            assert_eq!(killed(&at(AT, &its[..end])), None, "{end}");
        }
        assert_eq!(killed(&log[..log.len() / 2]), None);
        // A process called like the line, in another container.
        let named =
            words(OTHER).replace("task=tail", &format!("task=,task_memcg=/libpod-{ID},task="));
        assert_eq!(killed(&at(AT, &named)), None);
    }
}

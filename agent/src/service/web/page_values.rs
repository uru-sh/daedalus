//! What an app's boards show (contract, section 5): the values its page.json
//! takes, asked of the app by the modules reader, which holds its key. The
//! boards themselves came with the first answer (controller/folders.rs), so this
//! knows no app: a name, its reads, and what came of each.
//!
//! An app is not trusted. It is asked only while somebody looks, once in `KEPT`
//! however many look, a few reads at a time, and nobody waits longer than `ALL`
//! for one that is slow.
use super::operations::{input, output, Context, Reply};
use daedalus_folders::page::Page;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use std::{future::Future, pin::Pin};
use tokio::sync::Semaphore;

/// How long an answer stands, a missing one too.
const KEPT: Duration = Duration::from_secs(30);
/// The longest a page waits for all of an app's reads.
const ALL: Duration = Duration::from_secs(15);
/// Reads on their way at once, of every app together: half of what the reader
/// serves (edge/src/modules.rs, `CAPACITY`).
const AT_ONCE: usize = 4;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Of {
    module: String,
}

/// By read: its values, or null where the app did not answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Values {
    reads: BTreeMap<String, Option<Value>>,
    /// The reads this home has no key for: they were not asked.
    no_key: Vec<String>,
}

/// Who asks: the module's name, the read's, and the day it is here.
type Ask = Arc<dyn Fn(&str, &str, &str) -> Option<Value> + Send + Sync>;

pub(super) fn entry(_: &Context, v: Value) -> Pin<Box<dyn Future<Output = Reply> + Send + '_>> {
    static HERE: LazyLock<Asked> = LazyLock::new(|| Asked::new(KEPT, ALL));
    Box::pin(async move {
        let of: Of = input(v)?;
        let entry = crate::controller::folders::folders()
            .index
            .apps
            .get(&of.module);
        let Some(page) = entry.and_then(|e| e.page.as_ref()) else {
            return output(&None::<Values>);
        };
        let known = |read: &str| crate::controller::api::is_a_call(&of.module, read);
        let ask: Ask = Arc::new(|app, read, today| {
            let none = BTreeMap::new();
            crate::controller::api::declared_call(app.into(), read.into(), none, Some(today.into()))
        });
        output(&HERE.values(&of.module, page, known, ask).await)
    })
}

type Last = Arc<tokio::sync::Mutex<Option<(Instant, Values)>>>;

/// Every app asked since the start, and what it said last.
struct Asked {
    kept: Duration,
    all: Duration,
    last: Mutex<HashMap<String, Last>>,
    at_once: Arc<Semaphore>,
}

impl Asked {
    fn new(kept: Duration, all: Duration) -> Self {
        Self {
            kept,
            all,
            last: Mutex::default(),
            at_once: Arc::new(Semaphore::new(AT_ONCE)),
        }
    }

    async fn values(
        &self,
        app: &str,
        page: &Page,
        known: impl Fn(&str) -> bool,
        ask: Ask,
    ) -> Values {
        let last = {
            let mut all = self.last.lock().unwrap_or_else(|e| e.into_inner());
            Arc::clone(all.entry(app.into()).or_default())
        };
        // Whoever comes while it is asked waits for the same answer.
        let mut last = last.lock().await;
        if let Some((at, values)) = &*last {
            if at.elapsed() < self.kept {
                return values.clone();
            }
        }
        let values = self.ask(app, page, known, ask).await;
        *last = Some((Instant::now(), values.clone()));
        values
    }

    async fn ask(&self, app: &str, page: &Page, known: impl Fn(&str) -> bool, ask: Ask) -> Values {
        let today = chrono::Local::now().date_naive().to_string();
        let mut values = Values::default();
        let mut asked = tokio::task::JoinSet::new();
        for (name, read) in &page.reads {
            if !known(name) && read.key.is_some() {
                values.no_key.push(name.clone());
                continue;
            }
            values.reads.insert(name.clone(), None);
            let (app, name, today) = (app.to_owned(), name.clone(), today.clone());
            let (ask, at_once) = (Arc::clone(&ask), Arc::clone(&self.at_once));
            asked.spawn(async move {
                let turn = at_once.acquire_owned().await.ok()?;
                let got = tokio::task::spawn_blocking(move || {
                    // Held until the reader is done, also when nobody waits any more.
                    let _turn = turn;
                    let got = ask(&app, &name, &today)?;
                    Some((name, got))
                });
                got.await.ok()?
            });
        }
        let until = tokio::time::Instant::now() + self.all;
        while let Ok(Some(got)) = tokio::time::timeout_at(until, asked.join_next()).await {
            if let Ok(Some((name, got))) = got {
                values.reads.insert(name, Some(got));
            }
        }
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn page(reads: usize) -> Page {
        let reads = (0..reads).map(|n| {
            let read = json!({"get": "/a", "take": {"n": "n"}});
            (format!("r{n}"), read)
        });
        let mut reads: serde_json::Map<_, _> = reads.collect();
        reads.insert(
            "keyed".into(),
            json!({"get": "/k", "take": {"n": "n"}, "key": {"header": "X-Api-Key", "secret": "key"}}),
        );
        serde_json::from_value(json!({"reads": reads})).unwrap()
    }

    #[tokio::test]
    async fn one_question_for_all_who_look() {
        static ASKED: AtomicUsize = AtomicUsize::new(0);
        let ask: Ask = Arc::new(|app, read, today| {
            ASKED.fetch_add(1, Ordering::SeqCst);
            assert_eq!((app, today.len()), ("notes", 10));
            (read != "r1").then(|| json!({"n": 1}))
        });
        let here = Asked::new(KEPT, ALL);
        let page = page(2);
        let look = || here.values("notes", &page, |read| read != "keyed", Arc::clone(&ask));
        let (one, two) = tokio::join!(look(), look());
        assert_eq!(one, two);
        assert_eq!(look().await, one);
        // The one that failed is kept too, or a dead app would be asked for ever.
        assert_eq!(ASKED.load(Ordering::SeqCst), 2);
        assert_eq!(
            json!(one),
            json!({"reads": {"r0": {"n": 1}, "r1": null}, "noKey": ["keyed"]})
        );
        let again = Asked::new(Duration::ZERO, ALL);
        for _ in 0..2 {
            again.values("notes", &page, |_| true, ask.clone()).await;
        }
        assert_eq!(ASKED.load(Ordering::SeqCst), 2 + 6);
    }

    #[tokio::test]
    async fn a_slow_app_holds_nobody_up_and_no_more_than_a_few_reads() {
        static NOW: AtomicUsize = AtomicUsize::new(0);
        static MOST: AtomicUsize = AtomicUsize::new(0);
        let ask: Ask = Arc::new(|_, _, _| {
            let now = NOW.fetch_add(1, Ordering::SeqCst) + 1;
            MOST.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(300));
            NOW.fetch_sub(1, Ordering::SeqCst);
            Some(json!({}))
        });
        let here = Asked::new(KEPT, Duration::from_millis(100));
        let at = Instant::now();
        let values = here.values("notes", &page(7), |_| true, ask).await;
        assert!(at.elapsed() < Duration::from_millis(280));
        assert!(values.reads.len() == 8 && values.reads.values().all(Option::is_none));
        assert_eq!(MOST.load(Ordering::SeqCst), AT_ONCE);
    }
}

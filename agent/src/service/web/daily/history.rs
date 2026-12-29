use super::*;
use daedalus_queries::history::{Chart, History, Lines, LIMIT as HISTORY_LIMIT};

pub(super) async fn chart(path: &Path, time: Daily, chart: Chart) -> (&'static str, Lines) {
    let q = History::new(chart, time);
    optional(Some(path.to_owned()), |socket| async move {
        let body = read_scoped(socket, q.encode(), q.scope(), HISTORY_LIMIT).await?;
        q.reply(&body).context("invalid history")
    })
    .await
    .expect("configured input")
}

pub(super) async fn populate(data: &mut Value, path: PathBuf, time: Daily) -> Result<()> {
    ensure!(
        data["tab"] == "general"
            && data["historyState"] == "pending"
            && data["wire"].is_object()
            && data["proxy"].is_object()
            && data["hops"].as_array().is_some_and(|h| h.len() == 2
                && h[0]["id"] == "gateway"
                && h[1]["id"] == "internet"),
        "unexpected chart input"
    );
    // Bound per-tab parallelism. Failure of one window leaves the others usable.
    let (wire, proxy, hops) = tokio::join!(
        chart(&path, time, Chart::Wire),
        chart(&path, time, Chart::Proxy),
        chart(&path, time, Chart::Hops)
    );
    data["historyAsOf"] = json!(time.as_of());
    data["historyState"] = json!({"wire":wire.0,"proxy":proxy.0,"hops":hops.0});
    for (section, lines) in [("wire", wire.1), ("proxy", proxy.1)] {
        for (key, values) in lines {
            ensure!(
                data[section][&key] == json!([]),
                "unexpected historical values"
            );
            data[section][&key] = json!(values);
        }
    }
    for (i, key) in ["gateway", "internet"].iter().enumerate() {
        ensure!(
            data["hops"][i]["history"] == json!([]),
            "unexpected latency values"
        );
        if let Some(values) = hops.1.get(*key) {
            data["hops"][i]["history"] = json!(values);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn only_pending_general_accepts_history_and_disabled_preserves_live_inputs() {
        let mut data = json!({"tab":"general","historyState":"pending","wire":{"inMbps":7},"proxy":{},"hops":[{"id":"gateway","history":[]},{"id":"internet","history":[]}]});
        let time = Daily::now(1800000000).unwrap();
        populate(&mut data, "disabled".into(), time).await.unwrap();
        assert_eq!(data["historyState"]["wire"], "disabled");
        assert_eq!(data["wire"]["inMbps"], 7);
        assert!(populate(&mut data, "disabled".into(), time).await.is_err());
    }
}

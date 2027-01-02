//! The answer of `shell.shell` as text.
use daedalus_deploy::ojson::OJson as J;
use serde_json::Value;

pub(super) fn shell_text(
    theme: &str,
    modules: Vec<J>,
    site: &str,
    engine: &str,
    timezone: String,
) -> String {
    format!(
        "{{\"theme\":{theme},\"modules\":{},\"site\":{site},\"engineOverride\":{engine},\"computer\":{},\"timezone\":{}}}",
        J::Array(modules).compact(),
        Value::String(crate::core::facts::hostname()),
        Value::String(timezone)
    )
}

#[cfg(test)]
mod tests {
    use super::super::super::{committed_in, zone_in};
    use super::*;
    use serde_json::json;

    /// The picture on Home takes its hour from it: the zone Settings holds, UTC where none is.
    #[tokio::test]
    async fn the_shell_says_the_time_zone_of_its_home() {
        let dir = std::env::temp_dir().join(format!("shell-zone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zone = |site: Option<Value>| {
            let text = shell_text("{}", vec![], "{}", "false", zone_in(site.as_ref()));
            serde_json::from_str::<Value>(&text).unwrap()["timezone"].clone()
        };
        assert_eq!(zone(committed_in(&dir).await), "UTC");
        let site = json!({
            "schemaVersion": 1,
            "identity": {"owner": "o", "hostname": "h", "baseDomain": "example.org",
                "timezone": "Europe/Lisbon", "operator": {"group": "g", "user": "u"}},
            "network": {"lanIp": "192.0.2.2", "interface": null, "gateway": null,
                "wanHost": "w.example.org", "ddns": {"host": "w", "interval": "5m"},
                "dhcp": {"active": false, "router": "r", "start": "s", "end": "e", "leaseTime": "1h"},
                "dnsUpstreams": ["8.8.8.8"]},
            "mail": {"sender": "a@example.org", "alertTo": "b@example.org"},
            "cloudflare": {"accountId": "a", "zoneId": "z", "tunnelId": "t"}
        });
        std::fs::write(dir.join("site.json"), site.to_string()).unwrap();
        assert_eq!(zone(committed_in(&dir).await), "Europe/Lisbon");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

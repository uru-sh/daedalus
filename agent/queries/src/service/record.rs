//! Health › Record: what its knowledge base says of itself.
use super::projection::Projection;
use serde_json::{json, Value};

/// Health › Record: the getbased knowledge base's unauthenticated /health,
/// readiness and chunk count only.
pub fn rag(health: Option<&[u8]>) -> Option<Value> {
    let mut p = Projection::default();
    let health = p.read("health", health, |v| {
        Some(
            json!({"ready": v["rag_ready"] == true, "chunks": match v.get("chunks") {
                None | Some(Value::Null) => json!(0),
                Some(n) if n.is_number() => n.clone(),
                Some(_) => return None,
            }}),
        )
    });
    p.finish(json!({ "health": health }))
}

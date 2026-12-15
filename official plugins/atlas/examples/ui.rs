#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
fn handle(r: &Value) -> Value {
    let s = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => update(json!({"transfers":0}), json!([])),
        "validate_state" if s["transfers"].is_u64() => valid(),
        "query" if query(r) => read(s.clone()),
        "query" => reject("expected {}"),
        "on_event" if region(&r["event"]["message"]["payload"]["region"]).is_some() => update(
            json!({"transfers":s["transfers"].as_u64().unwrap()+1}),
            json!([]),
        ),
        _ => fault("invalid notification"),
    }
}

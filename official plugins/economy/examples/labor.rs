#![no_std]
use wgss_guest::*;

plugin!(handle);

// State, command and event share the same complete snapshot in province order.
fn workforce(v: &Value) -> bool {
    v.as_object().is_some_and(|o| o.len() == 1)
        && v["workers"]
            .as_array()
            .is_some_and(|a| a.len() == 6 && a.iter().all(|n| matches!(n.as_u64(), Some(0..=100))))
}

fn handle(r: &Value) -> Value {
    let state = &r["state"];
    let payload = &r["message"]["payload"];
    match r["op"].as_str() {
        Some("init") if r["config"] == json!({}) => applied(
            json!({"workers": [50, 50, 50, 50, 50, 50]}),
            Value::Null,
            json!([]),
        ),
        Some("validate_state") if workforce(state) => read(Value::Null),
        Some("validate_event") if workforce(payload) => read(Value::Null),
        Some("query") if *payload == json!({}) => read(state.clone()),
        Some("query") => reject("expected_empty_query"),
        Some("command") if workforce(payload) => applied(
            payload.clone(),
            payload.clone(),
            json!([{"name": "workforce", "schema": 1, "payload": payload}]),
        ),
        Some("command") => reject("invalid_workers"),
        _ => fault("invalid labor request"),
    }
}

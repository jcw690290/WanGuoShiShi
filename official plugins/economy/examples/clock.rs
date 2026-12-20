#![no_std]

use wgss_guest::*;

plugin!(handle);

fn handle(r: &Value) -> Value {
    match r["op"].as_str() {
        Some("init") if r["config"] == json!({}) => applied(json!(0), Value::Null, json!([])),
        Some("validate_state") if r["state"] == 0 => read(Value::Null),
        Some("validate_event")
            if matches!(r["message"]["payload"].as_u64(), Some(1..=1_000_000)) =>
        {
            read(Value::Null)
        }
        Some("on_step") => {
            let Some(step) = r["step"].as_str().and_then(|s| s.parse::<u64>().ok()) else {
                return fault("invalid step");
            };
            // Next-step delivery keeps settlement on steps 4, 8, ...
            let events = if step % 4 == 3 {
                json!([{"name":"close_day","schema":1,"payload":step/4+1}])
            } else {
                json!([])
            };
            applied(json!(0), Value::Null, events)
        }
        _ => fault("invalid economy clock"),
    }
}

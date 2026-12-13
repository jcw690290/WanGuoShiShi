#![no_std]
use wgss_guest::*;
plugin!(handle);

// Fulfil a standing order of five units against the latest stock notification.
// Only the inventory provider owns the actual stock.
fn handle(r: &Value) -> Value {
    let state = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => applied(Value::Null, Value::Null, json!([])),
        "validate_state" if state.is_null() || state.as_u64().is_some_and(|v| v <= 5) => {
            read(Value::Null)
        }
        "on_event" => {
            let Some(stock) = r["event"]["message"]["payload"]["value"].as_u64() else {
                return fault("invalid inventory event");
            };
            applied(json!(stock.min(5)), Value::Null, json!([]))
        }
        "query" if r["message"]["payload"] == json!({}) => read(state.clone()),
        "query" => reject("expected {}"),
        _ => fault("invalid operation or state"),
    }
}

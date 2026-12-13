#![no_std]
use wgss_guest::*;
plugin!(handle);
fn handle(r: &Value) -> Value {
    let state = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => applied(json!(0), Value::Null, json!([])),
        "validate_state" if state.as_u64().is_some_and(|n| n <= 25) => read(Value::Null),
        "query" if r["message"]["payload"] == json!({}) => read(json!({"awards":state})),
        "query" => reject("expected {}"),
        "on_event" => {
            let Some(n) = r["event"]["message"]["payload"]
                .as_u64()
                .filter(|n| *n <= 100)
            else {
                return fault("invalid enrollment");
            };
            applied(json!(n / 4), Value::Null, json!([]))
        }
        _ => fault("invalid scholarship data"),
    }
}

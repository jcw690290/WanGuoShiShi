#![no_std]
use wgss_guest::*;
plugin!(handle);
fn field(obj: &Value, key: &str) -> Option<u32> {
    if obj.as_object()?.len() != 1 {
        return None;
    }
    u32::try_from(obj[key].as_u64()?).ok()
}
fn handle(r: &Value) -> Value {
    let payload = &r["message"]["payload"];
    let state = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => applied(json!({"value":0}), Value::Null, json!([])),
        "validate_state" if field(state, "value").is_some() => read(Value::Null),
        "validate_event" if field(payload, "value").is_some() => read(Value::Null),
        "query" if *payload != json!({}) => reject("expected {}"),
        "query" if r["message"]["name"] == "value" => read(state.clone()),
        "command" => {
            let sample = random();
            let Some(value) = field(payload, "amount")
                .filter(|n| *n > 0)
                .and_then(|n| field(state, "value")?.checked_add(n))
            else {
                return reject("invalid amount");
            };
            applied(
                json!({"value":value}),
                json!({"value":value,"sample":sample.to_string()}),
                json!([{"name":"changed","schema":1,"payload":{"value":value}}]),
            )
        }
        _ => fault("invalid data"),
    }
}

#![no_std]
use wgss_guest::*;
plugin!(handle);

fn decimal(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.parse::<u64>().is_ok_and(|n| n.to_string() == s))
}
fn handle(r: &Value) -> Value {
    let state = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => applied(Value::Null, Value::Null, json!([])),
        "query" if r["message"]["payload"] == json!({}) => read(state.clone()),
        "query" => reject("expected {}"),
        "validate_state"
            if state.is_null()
                || state.as_object().is_some_and(|s| {
                    s.len() == 3
                        && state["value"]
                            .as_i64()
                            .is_some_and(|v| (-2147483648..=4294967295).contains(&v))
                        && decimal(&state["step"])
                        && decimal(&state["seq"])
                }) =>
        {
            read(Value::Null)
        }
        "on_event" => {
            let e = &r["event"];
            applied(
                json!({"step":r["step"],"seq":e["seq"],"value":e["message"]["payload"]["value"]}),
                Value::Null,
                json!([]),
            )
        }
        _ => fault("invalid data"),
    }
}

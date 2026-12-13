#![no_std]
use wgss_guest::*;
use world::*;
plugin!(handle);

fn handle(r: &Value) -> Value {
    let state = &r["state"];
    let payload = &r["message"]["payload"];
    match r["op"].as_str().unwrap() {
        "init" => applied(json!({"queued":false}), Value::Null, json!([])),
        "validate_state"
            if state["queued"].is_boolean() && state.as_object().is_some_and(|v| v.len() == 1) =>
        {
            read(Value::Null)
        }
        "validate_event" if valid_harvest(payload) => read(Value::Null),
        "command" if *payload != json!({}) => reject("expected {}"),
        "command" if state["queued"] == true => reject("harvest already queued"),
        "command" => {
            let harvest: Harvest = core::array::from_fn(|_| [1, (random() & 1) as u32]);
            publish(json!({"queued":true}), "harvest", json!(harvest))
        }
        "on_step" => applied(json!({"queued":false}), Value::Null, json!([])),
        _ => fault("invalid production data"),
    }
}

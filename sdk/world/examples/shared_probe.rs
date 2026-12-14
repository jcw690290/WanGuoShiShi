//! Synthetic monthly edits under a single step budget. No game rules.
#![no_std]
use wgss_guest::*;
plugin!(handle);

fn handle(r: &Value) -> Value {
    let state = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => applied(Value::Null, Value::Null, json!([])),
        "validate_state"
            if state.is_null()
                || state["base"].is_array()
                || (state["cells"].is_array() && state["history"].is_array()) =>
        {
            read(Value::Null)
        }
        "on_step" => {
            let mut next = state.clone();
            let Some(cells) = next["cells"].as_array_mut() else {
                return fault("missing cells");
            };
            for cell in cells {
                if let Some(n) = cell.as_u64() {
                    *cell = json!(n + 1);
                }
            }
            let history = next["history"].as_array_mut().unwrap();
            if history.len() == 12 {
                history.remove(0);
            }
            history.push(r["step"].clone());
            applied(next, Value::Null, json!([]))
        }
        _ => fault("invalid shared probe"),
    }
}

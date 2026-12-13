//! Read-only storage probe. Never interprets the legacy game rules.
#![no_std]
use wgss_guest::*;
plugin!(handle);

fn handle(r: &Value) -> Value {
    let state = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => applied(Value::Null, Value::Null, json!([])),
        "validate_state" if state.is_null() => read(Value::Null),
        "validate_state"
            if state["format"] == 1
                && state["shapes"].is_array()
                && state["atoms"].is_array()
                && state["rows"].as_array().is_some_and(|rows| {
                    rows.iter().all(|row| {
                        row[0].is_string()
                            && (row[1].is_u64() || row[1].is_null())
                            && row[2].is_string()
                    })
                }) =>
        {
            read(Value::Null)
        }
        "query" => {
            let Some(rows) = state["rows"].as_array() else {
                return reject("not loaded");
            };
            let Some(total) = rows.iter().try_fold(0_u64, |n, row| {
                n.checked_add(row[1].as_u64().unwrap_or_default())
            }) else {
                return fault("count overflow");
            };
            read(json!([rows.len(), total]))
        }
        _ => fault("invalid region"),
    }
}

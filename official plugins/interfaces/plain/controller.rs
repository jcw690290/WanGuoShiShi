//! UI-local state only. Each event runs in a fresh, import-free instance.
#![no_std]
use wgss_guest::{Value, json, plugin};
plugin!(handle);

fn handle(input: &Value) -> Value {
    let clicks = match input["event"].as_str() {
        Some("mount") => 0,
        _ => (input["state"]["clicks"].as_u64().unwrap_or(0) + 1) % 1_000_000,
    };
    json!({"state":{"clicks":clicks}})
}

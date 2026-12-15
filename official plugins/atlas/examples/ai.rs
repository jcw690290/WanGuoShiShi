#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
// Advisory only. No automatic allocation of labour before the economic rules exist.
fn handle(r: &Value) -> Value {
    let s = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" => update(json!({"last":0,"decline":0}), json!([])),
        "validate_state" if s["last"].is_u64() && matches!(s["decline"].as_u64(), Some(0 | 1)) => {
            valid()
        }
        "query" if query(r) => read(s.clone()),
        "query" => reject("expected {}"),
        "on_event" => {
            let Some(n) = r["event"]["message"]["payload"]["workforce"].as_u64() else {
                return fault("invalid census");
            };
            update(
                json!({"last":n,"decline":u8::from(n<s["last"].as_u64().unwrap())}),
                json!([]),
            )
        }
        _ => fault("invalid advisor"),
    }
}

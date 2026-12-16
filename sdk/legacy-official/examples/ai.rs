#![no_std]
use official_plugins::*;
use wgss_guest::*;
plugin!(handle);
fn handle(r: &Value) -> Value {
    run(
        r,
        json!({"target":0}),
        |s| {
            s.as_object().is_some_and(|m| m.len() == 1)
                && matches!(s["target"].as_u64(), Some(0 | 40 | 80))
        },
        quota,
        |_, op, p| {
            if op != "valley_owner" || !owner(p) {
                return fault("invalid territory");
            }
            let target = if p == 2 { 80 } else { 40 };
            update(
                json!({"target":target}),
                event("train", json!({"amount":target})),
            )
        },
    )
}

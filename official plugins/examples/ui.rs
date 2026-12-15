#![no_std]
use official_plugins::*;
use serde::{Deserialize, Serialize};
use wgss_guest::*;
plugin!(handle);
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    date: u64,
    valley: u8,
    total: u32,
    home: u32,
    trained: u32,
}
fn handle(r: &Value) -> Value {
    run(
        r,
        View {
            date: 0,
            valley: 0,
            total: 0,
            home: 0,
            trained: 0,
        },
        |s| {
            (s.date == 0 || date_ok(&json!(s.date)))
                && s.valley <= 2
                && summary_ok(&json!([s.total, s.home, s.trained]))
        },
        |_| false,
        |mut s, op, p| {
            match op {
                "day" if date_ok(p) => s.date = p.as_u64().unwrap(),
                "valley_owner" if owner(p) => s.valley = p.as_u64().unwrap() as u8,
                "census" if summary_ok(p) => {
                    [s.total, s.home, s.trained] =
                        serde_json::from_value::<[u32; 3]>(p.clone()).unwrap()
                }
                _ => return fault("invalid report"),
            }
            update(s, json!([]))
        },
    )
}

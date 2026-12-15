#![no_std]
extern crate alloc;
pub use alloc::vec::Vec;
use wgss_guest::*;
include!("../target/data.rs");

pub fn update(s: Value, events: Value) -> Value {
    applied(s, Value::Null, events)
}
pub fn event(name: &str, payload: Value) -> Value {
    json!([{"name":name,"schema":1,"payload":payload}])
}
pub fn year(r: &Value) -> Option<u64> {
    let c = &r["config"];
    if *c == json!({}) || *c == json!({"year":1913}) {
        Some(1913)
    } else if *c == json!({"year":1820}) {
        Some(1820)
    } else {
        None
    }
}
pub fn valid() -> Value {
    read(Value::Null)
}
pub fn query(r: &Value) -> bool {
    r["op"] == "query" && r["message"]["payload"] == json!({})
}
pub fn region(v: &Value) -> Option<usize> {
    IDS.iter().position(|id| v == *id)
}
pub fn days(y: u64, m: u64) -> u64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}
pub fn month(v: &Value) -> bool {
    v.as_u64()
        .is_some_and(|n| (1820..=9999).contains(&(n / 100)) && (1..=12).contains(&(n % 100)))
}

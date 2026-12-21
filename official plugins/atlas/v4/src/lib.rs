#![no_std]
extern crate alloc;
pub use alloc::vec::Vec;
use wgss_guest::*;

pub fn update(s: Value, events: Value) -> Value {
    applied(s, Value::Null, events)
}
pub fn event(name: &str, payload: Value) -> Value {
    json!([{"name":name,"schema":1,"payload":payload}])
}
pub fn opening(r: &Value, year: &Value) -> bool {
    matches!(year.as_u64(), Some(1..=9999))
        && (r["config"] == json!({}) || r["config"] == json!({"year":year}))
}
pub fn valid() -> Value {
    read(Value::Null)
}
pub fn query(r: &Value) -> bool {
    r["op"] == "query" && r["message"]["payload"] == json!({})
}
pub fn region(ids: &Value, v: &Value) -> Option<usize> {
    ids.as_array()?.iter().position(|id| v == id)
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
        .is_some_and(|n| (1..=9999).contains(&(n / 100)) && (1..=12).contains(&(n % 100)))
}

pub fn ids(v: &Value) -> bool {
    let mut seen = alloc::collections::BTreeSet::new();
    v.as_array().is_some_and(|a| {
        !a.is_empty()
            && a.iter()
                .all(|k| k.as_str().is_some_and(|s| !s.is_empty() && seen.insert(s)))
    })
}

// A layout is an ordered column contract. Check IDs as well as labels so
// equal-size scenarios with permuted rows cannot silently attach to this map.
pub fn aligned(r: &Value, data: &Value) -> bool {
    let geo = &r["resources"]["geo"];
    opening(r, &data["year"])
        && data["year"] == r["resources"]["year"]
        && geo["map"].as_str().is_some_and(|id| {
            !id.is_empty()
                && id.len() <= 128
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        && geo["layout"].as_u64().is_some_and(|v| v > 0)
        && data["map"] == geo["map"]
        && data["layout"] == geo["layout"]
        && ids(&geo["districts"])
        && data["districts"] == geo["districts"]
}

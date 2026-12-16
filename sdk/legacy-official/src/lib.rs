#![no_std]
use serde::{Serialize, de::DeserializeOwned};
use wgss_guest::*;

pub fn update(s: impl Serialize, events: Value) -> Value {
    applied(json!(s), Value::Null, events)
}
pub fn event(name: &str, data: impl Serialize) -> Value {
    json!([{"name":name,"schema":1,"payload":data}])
}
pub fn amount(v: &Value) -> Option<u64> {
    (v.as_object()?.len() == 1)
        .then(|| v["amount"].as_u64())
        .flatten()
}
pub fn run<T: Serialize + DeserializeOwned>(
    r: &Value,
    initial: T,
    valid: fn(&T) -> bool,
    valid_event: fn(&Value) -> bool,
    apply: impl FnOnce(T, &str, &Value) -> Value,
) -> Value {
    let op = r["op"].as_str().unwrap();
    let payload = &r["message"]["payload"];
    match op {
        "init" => return update(initial, json!([])),
        "validate_event" => {
            return if valid_event(payload) {
                read(Value::Null)
            } else {
                fault("invalid event")
            };
        }
        _ => {}
    }
    let Ok(s) = serde_json::from_value::<T>(r["state"].clone()) else {
        return fault("invalid state");
    };
    if !valid(&s) {
        return fault("invalid state fields");
    }
    match op {
        "validate_state" => read(Value::Null),
        "query" if *payload == json!({}) => read(json!(s)),
        "query" => reject("expected {}"),
        "on_event" => apply(
            s,
            r["event"]["message"]["name"].as_str().unwrap(),
            &r["event"]["message"]["payload"],
        ),
        _ => apply(s, op, payload),
    }
}

pub fn owner(v: &Value) -> bool {
    matches!(v.as_u64(), Some(1 | 2))
}
pub fn quota(v: &Value) -> bool {
    matches!(amount(v), Some(1..=100))
}
pub fn date_ok(v: &Value) -> bool {
    let Some(date) = v.as_u64() else { return false };
    let (year, month, day) = (date / 10000, date / 100 % 100, date % 100);
    (1913..=9999).contains(&year) && day > 0 && day <= month_length(year, month)
}
pub fn month_length(y: u64, m: u64) -> u64 {
    match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}
pub fn summary_ok(v: &Value) -> bool {
    let Ok([total, home, trained]) = serde_json::from_value::<[u32; 3]>(v.clone()) else {
        return false;
    };
    total <= 300000000 && home <= total && trained <= total / 2
}

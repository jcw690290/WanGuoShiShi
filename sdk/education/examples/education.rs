#![no_std]
use serde::{Deserialize, Serialize};
use wgss_guest::*;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct School {
    budget: u32,
    allocated: u32,
    monthly_students: u32,
    grain: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Spend {
    amount: u32,
}

plugin!(handle);
fn handle(r: &Value) -> Value {
    let payload = &r["message"]["payload"];
    let op = r["op"].as_str().unwrap();
    match op {
        "init" => {
            return applied(
                json!(School {
                    budget: 100,
                    allocated: 0,
                    monthly_students: 0,
                    grain: 0
                }),
                Value::Null,
                json!([]),
            );
        }
        "validate_event" => {
            return if payload.as_u64().is_some_and(|v| v <= 100) {
                read(Value::Null)
            } else {
                fault("invalid school report")
            };
        }
        _ => {}
    }
    let Ok(mut s) = serde_json::from_value::<School>(r["state"].clone()) else {
        return fault("invalid school state");
    };
    let mut events = json!([]);
    match op {
        "validate_state"
            if s.budget.checked_add(s.allocated).is_some_and(|n| n <= 100)
                && s.monthly_students <= 100 =>
        {
            return read(Value::Null);
        }
        "query" if *payload == json!({}) => return read(json!(s)),
        "query" => return reject("expected {}"),
        "command" => {
            let Ok(Spend { amount }) = serde_json::from_value(payload.clone()) else {
                return reject("invalid amount");
            };
            if amount == 0 || amount > s.budget {
                return reject("insufficient_budget");
            }
            s.budget -= amount;
            s.allocated += amount;
        }
        "on_event" => {
            let Some(grain) = r["event"]["message"]["payload"]["stock"][0]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
            else {
                return fault("invalid stock view");
            };
            s.grain = grain;
        }
        "on_step" => {
            if r["step"].as_str().unwrap().parse::<u64>().unwrap() % 30 == 0 {
                // Inventory is a read-only indicator of school meal capacity.
                s.monthly_students = (s.allocated / 2).min(s.grain);
                s.allocated = 0;
                events = json!([{"name":"enrolled","schema":1,"payload":s.monthly_students}]);
            }
        }
        _ => return fault("invalid school operation or state"),
    }
    applied(json!(s), Value::Null, events)
}

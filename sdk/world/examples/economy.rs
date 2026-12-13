//! Synthetic workload. Each of 17 region packages owns disjoint state records.
//! State i belongs to country i % 47. Sales -> market -> revenue -> AI -> spending.
#![no_std]
extern crate alloc;
use alloc::{vec, vec::Vec};
use wgss_guest::*;
plugin!(handle);

const COUNTRIES: usize = 47;
fn region(id: &str) -> Option<usize> {
    id.strip_prefix("load.r")?
        .parse::<usize>()
        .ok()
        .filter(|n| *n < 17)
}
fn start(i: usize) -> usize {
    i * 660 / 17
}
fn event(name: &str, payload: Value) -> Value {
    json!([{"name":name,"schema":1,"payload":payload}])
}
fn quantities(v: &Value, n: usize) -> bool {
    v.as_array().is_some_and(|a| {
        a.len() == n
            && a.iter()
                .all(|x| x.as_u64().is_some_and(|q| q <= u32::MAX as u64))
    })
}
fn handle(r: &Value) -> Value {
    let op = r["op"].as_str().unwrap();
    let id = r["module_id"].as_str().unwrap();
    let shard = region(id);
    let mut s = r["state"].clone();
    let msg = &r["event"]["message"];
    let data = &msg["payload"];
    let mut events = json!([]);
    match op {
        "init" => {
            s = if let Some(i) = shard {
                // Residents, daily grain output, local demand, unsold grain.
                json!(
                    (start(i)..start(i + 1))
                        .map(|j| [10000 + j * 20, 90 + j % 15, 60 + j % 8, 0])
                        .collect::<Vec<_>>()
                )
            } else {
                json!(vec![
                    if id == "load.treasury" { 1000 } else { 0 };
                    COUNTRIES
                ])
            };
        }
        "validate_state" => {
            let valid = if let Some(i) = shard {
                s.as_array().is_some_and(|a| {
                    a.len() == start(i + 1) - start(i) && a.iter().all(|row| quantities(row, 4))
                })
            } else {
                quantities(&s, COUNTRIES)
            };
            return if valid {
                read(Value::Null)
            } else {
                fault("invalid scale state")
            };
        }
        "validate_event" => {
            let p = &r["message"]["payload"];
            return if quantities(p, shard.map_or(COUNTRIES, |i| start(i + 1) - start(i))) {
                read(Value::Null)
            } else {
                fault("invalid batch")
            };
        }
        "query" => {
            return read(
                json!({"sum":s.as_array().unwrap().iter().map(|v|v.as_u64().unwrap()).sum::<u64>()}),
            );
        }
        "on_event" => {
            let source = msg["module_id"].as_str().unwrap();
            let offset = region(source).map_or(0, start);
            for (j, x) in data.as_array().unwrap().iter().enumerate() {
                let k = (offset + j) % COUNTRIES;
                let old = s[k].as_u64().unwrap();
                let v = x.as_u64().unwrap();
                s[k] = json!(match (id, source) {
                    ("load.market", _) => old + v,
                    ("load.treasury", "load.market") => old + v,
                    ("load.treasury", "load.ai") => old.saturating_sub(v),
                    ("load.ai", "load.treasury") => v,
                    _ => return fault("unknown route"),
                });
            }
        }
        "on_step" => {
            let day = r["step"].as_str().unwrap().parse::<usize>().unwrap();
            if let Some(i) = shard {
                let ship = r["config"]["burst"] == true || day % 7 == i % 7;
                let mut sales = Vec::new();
                for row in s.as_array_mut().unwrap() {
                    let n = row[3].as_u64().unwrap() + row[1].as_u64().unwrap()
                        - row[2].as_u64().unwrap();
                    if ship {
                        sales.push(n);
                    }
                    row[3] = json!(if ship { 0 } else { n });
                }
                if ship {
                    events = event("supply", json!(sales))
                }
            } else if id == "load.market" {
                // Inverse demand curve, one tenth of turnover as tax.
                let tax: Vec<_> = s
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| {
                        let volume = x.as_u64().unwrap();
                        volume * (10000 / (100 + volume)) / 10
                    })
                    .collect();
                events = event("tax", json!(tax));
                s = json!(vec![0; COUNTRIES]);
            } else if id == "load.treasury" && day % 7 == 0 {
                events = event("balance", s.clone());
            } else if id == "load.ai" && day % 7 == 1 && day > 1 {
                let spend: Vec<_> = s
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_u64().unwrap() / 20)
                    .collect();
                events = event("spend", json!(spend));
            }
        }
        _ => return fault("invalid operation"),
    }
    applied(s, Value::Null, events)
}

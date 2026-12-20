#![no_std]
extern crate alloc;
use alloc::vec::Vec;
use official_economy::atlas::{Atlas, population};
use serde::Deserialize;
use wgss_guest::*;
plugin!(handle);

fn index(ids: &Value, id: &Value) -> Option<usize> {
    ids.as_array()?.iter().position(|v| v == id)
}

fn handle(r: &Value) -> Value {
    let res = &r["resources"];
    let geo = &res["geo"];
    let ids = &geo["districts"];
    let opening = &res["opening"];
    let countries = &opening["countries"];
    let people = &res["people"];
    let base = || Vec::<u64>::deserialize(&people["base"]);
    let op = r["op"].as_str().unwrap_or_default();
    let msg = &r["message"];
    let p = &msg["payload"];
    if op == "init" {
        if (r["config"] != json!({}) && r["config"] != json!({"year":1913}))
            || opening["year"] != 1913
            || people["year"] != 1913
            || [geo, opening, people]
                .iter()
                .any(|v| v["layout"] != 1 || v["map"] != "official.map.earth")
            || ids.as_array().map(Vec::len) != Some(660)
            || countries.as_array().map(Vec::len) != Some(47)
        {
            return fault("expected 1913 layout 1");
        }
        let (Ok(owners), Ok(base)) = (Vec::<u8>::deserialize(&opening["owners"]), base()) else {
            return fault("missing 1913 data");
        };
        let Some(s) = Atlas::new(owners, &base) else {
            return fault("invalid 1913 data");
        };
        return applied(json!(s), Value::Null, json!([]));
    }
    let Ok(mut s) = Atlas::deserialize(&r["state"]) else {
        return fault("invalid national accounts");
    };
    match op {
        "validate_state" if s.valid() => read(Value::Null),
        "query" if msg["name"] == "report" && *p == json!({}) => read(json!({
         "map":"official.map.earth","layout":1,"months":s.months,"workers":s.workers,"regions":s.owners.len(),
         "countries":s.markets.len(),"owned":s.owners.iter().filter(|&&x|x!=0).count(),"production":s.production,"imports":s.imports
        })),
        "query" if msg["name"] == "region" && p.as_object().map(|o| o.len()) == Some(1) => {
            let Some(i) = index(ids, &p["region"]) else {
                return reject("unknown_region");
            };
            let Some(n) = people["base"][i].as_u64() else {
                return fault("missing residents");
            };
            let (residents, workers) = population(n, s.months);
            let mut view = json!({"region":p["region"],"owner":null,"workers":workers,"residents":residents,
     "months":s.months,"production":s.last_output(i,workers),"treasury":0,"tax":0,"grain":0,"food_gap":0,"receipts":0});
            if let Some(j) = s.owners[i].checked_sub(1) {
                let c = &s.markets[j as usize];
                view["owner"] = countries[j as usize].clone();
                view["treasury"] = json!(c.treasury);
                view["tax"] = json!(c.tax);
                view["grain"] = json!(c.stock[0]);
                view["food_gap"] = json!(c.food_gap);
                view["receipts"] = json!(c.receipts);
            }
            read(view)
        }
        "query" => reject("invalid_query"),
        "command" => {
            let Some(j) = index(countries, &p["country"]) else {
                return reject("unknown_country");
            };
            let Some(rate @ 0..=50) = p["rate"].as_u64() else {
                return reject("invalid_rate");
            };
            if p.as_object().map(|v| v.len()) != Some(2) {
                return reject("invalid_tax");
            }
            s.markets[j].tax = rate;
            applied(json!(s), Value::Null, json!([]))
        }
        "on_event" => {
            let event = &r["event"]["message"];
            let payload = &event["payload"];
            match event["name"].as_str() {
                Some("transferred") => {
                    let Some(i) = index(ids, &payload["region"]) else {
                        return fault("unknown region");
                    };
                    s.owners[i] = match payload.get("owner") {
                        Some(Value::Null) => 0,
                        Some(id) => match index(countries, id) {
                            Some(j) => j as u8 + 1,
                            None => return fault("unknown country"),
                        },
                        _ => return fault("unknown country"),
                    };
                }
                Some("census") => {
                    let (Ok(base), Some(total), Some(workers)) = (
                        base(),
                        payload["total"].as_u64(),
                        payload["workforce"].as_u64(),
                    ) else {
                        return fault("invalid census");
                    };
                    if !s.close(&base, (total, workers)) {
                        return fault("incompatible 1913 census");
                    }
                }
                _ => return fault("invalid economy event"),
            }
            applied(json!(s), Value::Null, json!([]))
        }
        _ => fault("invalid economy operation or accounts"),
    }
}

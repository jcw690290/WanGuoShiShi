#![no_std]
extern crate alloc;

mod accounts;
#[path = "../../src/market.rs"]
mod market;

type Goods = [u64; 5];

use accounts::{Accounts, Part};
use serde::Deserialize;
use wgss_guest::*;
plugin!(handle);

fn index(ids: &Value, id: &Value) -> Option<usize> {
    ids.as_array()?.iter().position(|v| v == id)
}

fn init(r: &Value) -> Option<Accounts> {
    let geo = &r["resources"]["geo"];
    let opening = &r["resources"]["opening"];
    let year = opening["year"].as_u64()?;
    if !(1..=9999).contains(&year)
        || year != r["resources"]["year"]
        || (r["config"] != json!({}) && r["config"] != json!({"year":year}))
        || opening["map"] != geo["map"]
        || opening["layout"] != geo["layout"]
        || opening["districts"] != geo["districts"]
        || opening["owners"].as_array()?.len() != geo["districts"].as_array()?.len()
    {
        return None;
    }
    Some(Accounts::new(
        geo["map"].as_str()?.into(),
        geo["layout"].as_u64()?,
        year,
        Deserialize::deserialize(&opening["owners"]).ok()?,
        opening["countries"].as_array()?.len(),
    ))
}

fn handle(r: &Value) -> Value {
    let opening = &r["resources"]["opening"];
    let ids = &opening["districts"];
    let countries = &opening["countries"];
    let op = r["op"].as_str().unwrap_or_default();
    let msg = &r["message"];
    let p = &msg["payload"];
    if op == "init" {
        let Some(s) = init(r) else {
            return fault("incompatible map and scenario");
        };
        return applied(json!(s), Value::Null, json!([]));
    }
    let Ok(mut s) = Accounts::deserialize(&r["state"]) else {
        return fault("invalid accounts");
    };
    match op {
        "validate_state"
            if s.map == opening["map"]
                && s.layout == opening["layout"]
                && s.year == opening["year"]
                && s.valid(
                    ids.as_array().unwrap().len(),
                    countries.as_array().unwrap().len(),
                ) =>
        {
            read(Value::Null)
        }
        "query" if msg["name"] == "report" && *p == json!({}) => read(json!({
            "map":s.map,"layout":s.layout,"months":s.months,"ready":s.ready(),
            "workers":s.current.workers.iter().sum::<u64>(),"regions":s.owners.len(),
            "countries":s.markets.len(),"owned":s.owners.iter().filter(|&&x|x!=0).count(),
            "production":s.production,"imports":s.imports
        })),
        "query" if msg["name"] == "region" && p.as_object().map(|o| o.len()) == Some(1) => {
            let Some(i) = index(ids, &p["region"]) else {
                return reject("unknown_region");
            };
            let mut view = json!({"region":p["region"],"owner":null,"ready":s.ready(),
                "workers":s.current.workers.get(i),"residents":s.current.residents.get(i),
                "months":s.months,"production":s.last_output(i),"treasury":0,"tax":0,"grain":0,"food_gap":0,"receipts":0});
            if let Some(j) = s.owners[i].checked_sub(1) {
                let c = &s.markets[j];
                view["owner"] = countries[j].clone();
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
                            Some(j) => j + 1,
                            None => return fault("unknown country"),
                        },
                        None => return fault("missing owner"),
                    };
                }
                Some("district_census") => {
                    let Ok(part) = Part::deserialize(payload) else {
                        return fault("malformed district census");
                    };
                    if !s.receive(part) {
                        return fault("invalid district census batch");
                    }
                }
                _ => return fault("invalid economy event"),
            }
            applied(json!(s), Value::Null, json!([]))
        }
        _ => fault("invalid operation or accounts"),
    }
}

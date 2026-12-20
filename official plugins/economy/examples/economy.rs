#![no_std]

use official_economy::{Opening, Recipes, State, Workforce};
use serde::Deserialize;
use wgss_guest::*;

plugin!(handle);

fn recipe_set(r: &Value) -> Option<Recipes> {
    let config = &r["config"];
    let key = if *config == json!({}) {
        "basic"
    } else if *config == json!({"recipe":"scarce"}) {
        "scarce"
    } else {
        return None;
    };
    Recipes::deserialize(&r["resources"]["recipes"][key]).ok()
}

fn opening(r: &Value) -> Option<Opening> {
    Opening::deserialize(&r["resources"]["opening"]).ok()
}

fn report(s: &State, o: &Opening) -> Value {
    let steel: u64 = s
        .firms
        .iter()
        .zip(&o.plants)
        .filter(|(_, p)| p.region < 3 && p.good == 3)
        .map(|(f, _)| f.output)
        .sum();
    json!({"day":s.day,"treasury":s.accounts[6].cash,"grain":s.accounts[6].stock[0],
        "food_gap":s.last.food_gap[..3].iter().sum::<u64>(),"imports":s.last.imports[0][0],
        "steel":steel,"tax":s.last.tax[0],"escrow":s.orders[0].map_or(0,|p|p.escrow())})
}

fn handle(r: &Value) -> Value {
    let op = r["op"].as_str().unwrap_or_default();
    let msg = &r["message"];
    let p = &msg["payload"];
    let name = msg["name"].as_str().unwrap_or_default();
    let raw = &r["state"];
    if op == "init" {
        let (Some(o), Some(recipes)) = (opening(r), recipe_set(r)) else {
            return fault("missing economy data or invalid config");
        };
        if !o.valid(&recipes) {
            return fault("invalid economy opening");
        }
        return applied(json!(State::new(&o, &recipes)), Value::Null, json!([]));
    }
    if op == "validate_event" {
        return if p.as_object().is_some_and(|m| m.len() == 2)
            && matches!(p["day"].as_u64(), Some(1..=1_000_000))
            && Workforce::deserialize(&p["food_gap"]).is_ok_and(|gap| gap.iter().all(|&v| v <= 10))
        {
            read(Value::Null)
        } else {
            fault("invalid settlement")
        };
    }
    if op == "on_step" {
        let Some(tick) = r["step"].as_str().and_then(|v| v.parse::<u64>().ok()) else {
            return fault("invalid step");
        };
        if !tick.is_multiple_of(4) {
            return applied(raw.clone(), Value::Null, json!([]));
        }
    }
    let Ok(mut s) = State::deserialize(raw) else {
        return fault("invalid economy state");
    };
    match op {
        "validate_state" if opening(r).is_some_and(|o| s.valid(&o)) => read(Value::Null),
        "query" if *p != json!({}) => reject("expected_empty_query"),
        "query" if name == "ledger" => read(raw.clone()),
        "query" if name == "catalog" => {
            read(json!({"opening":r["resources"]["opening"],"recipes":recipe_set(r)}))
        }
        "query" if name == "report" => match opening(r) {
            Some(o) => read(report(&s, &o)),
            None => fault("missing opening"),
        },
        "command" => {
            let Some(o) = opening(r) else {
                return fault("missing opening");
            };
            match s.command(&o, name, p) {
                Ok(()) => applied(json!(s), report(&s, &o), json!([])),
                Err(e) => reject(e),
            }
        }
        "on_event" => {
            let payload = &r["event"]["message"]["payload"];
            let Ok(workers) = Workforce::deserialize(&payload["workers"]) else {
                return fault("invalid workforce");
            };
            if payload.as_object().is_none_or(|m| m.len() != 1) || workers.iter().any(|&w| w > 100)
            {
                return fault("invalid workforce");
            }
            s.workers = workers;
            applied(json!(s), Value::Null, json!([]))
        }
        "on_step" => {
            let (Some(o), Some(recipes)) = (opening(r), recipe_set(r)) else {
                return fault("missing rules");
            };
            if let Err(e) = s.settle(&o, &recipes) {
                return fault(e);
            }
            let event = json!([{"name":"settled","schema":1,"payload":{"day":s.day,"food_gap":s.last.food_gap}}]);
            applied(json!(s), Value::Null, event)
        }
        _ => fault("invalid economy operation or state"),
    }
}

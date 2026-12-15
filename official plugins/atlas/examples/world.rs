#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
fn countries(y: u64) -> &'static [&'static str] {
    if y == 1820 {
        &COUNTRIES_1820
    } else {
        &COUNTRIES_1913
    }
}
fn district(v: &Value) -> Option<usize> {
    DISTRICTS.iter().position(|id| v == *id)
}
fn handle(r: &Value) -> Value {
    let p = &r["message"]["payload"];
    let s = &r["state"];
    if r["op"] == "validate_event" {
        return if district(&p["region"]).is_some()
            && (p["owner"].is_null()
                || COUNTRIES_1820
                    .iter()
                    .chain(COUNTRIES_1913.iter())
                    .any(|id| p["owner"] == *id))
        {
            valid()
        } else {
            fault("invalid transfer")
        };
    }
    let Some(y) = year(r) else {
        return fault("invalid opening year");
    };
    let ids = countries(y);
    match r["op"].as_str().unwrap() {
        "init" => {
            let owners = if y == 1820 {
                &OWNERS_1820
            } else {
                &OWNERS_1913
            };
            update(
                json!({"map":MAP,"layout":LAYOUT,"year":y,"owners":&owners[..],"revision":0}),
                json!([]),
            )
        }
        "validate_state"
            if s["map"] == MAP
                && s["layout"] == LAYOUT
                && s["year"] == y
                && s["revision"].is_u64()
                && s["owners"].as_array().is_some_and(|a| {
                    a.len() == DISTRICTS.len()
                        && a.iter()
                            .all(|v| v.as_u64().is_some_and(|n| n <= ids.len() as u64))
                }) =>
        {
            valid()
        }
        "query" if r["message"]["name"] == "neighbors" => {
            let Some(i) = region(p) else {
                return reject("unknown region");
            };
            read(json!(LINKS[i].iter().map(|n| IDS[*n]).collect::<Vec<_>>()))
        }
        "query" if query(r) => read(s.clone()),
        "query" => reject("expected {}"),
        "command" => {
            if p.as_object().map(|o| o.len()) != Some(2) || p.get("owner").is_none() {
                return reject("expected region and owner");
            }
            let Some(i) = district(&p["region"]) else {
                return reject("unknown region");
            };
            let owner = if p["owner"].is_null() {
                0
            } else if let Some(j) = ids.iter().position(|id| p["owner"] == *id) {
                j + 1
            } else {
                return reject("unknown country");
            };
            if s["owners"][i] == owner {
                return reject("unchanged");
            }
            let mut next = s.clone();
            next["owners"][i] = json!(owner);
            next["revision"] = json!(s["revision"].as_u64().unwrap() + 1);
            update(next, event("transferred", p.clone()))
        }
        _ => fault("invalid world"),
    }
}

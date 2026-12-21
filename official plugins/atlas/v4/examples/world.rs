#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
fn handle(r: &Value) -> Value {
    let p = &r["message"]["payload"];
    let s = &r["state"];
    let geo = &r["resources"]["geo"];
    let districts = &geo["districts"];
    let initial = &r["resources"]["opening"];
    let countries = &initial["countries"];
    let known = |id: &Value| id.is_null() || region(countries, id).is_some();
    match r["op"].as_str().unwrap() {
        "init" => {
            if !aligned(r, initial)
                || !ids(countries)
                || !ids(&geo["ids"])
                || !initial["owners"]
                    .as_array()
                    .is_some_and(|a| a.len() == districts.as_array().unwrap().len())
            {
                return fault("incompatible opening and geography");
            }
            update(
                json!({"map":geo["map"],"layout":geo["layout"],"year":initial["year"],"owners":initial["owners"],"revision":0}),
                json!([]),
            )
        }
        "validate_event"
            if region(districts, &p["region"]).is_some() && p.get("owner").is_some_and(known) =>
        {
            valid()
        }
        "validate_state"
            if s["map"] == initial["map"]
                && s["layout"] == initial["layout"]
                && s["year"] == initial["year"]
                && s["revision"].as_u64().is_some_and(|n| n < 1 << 53)
                && s["owners"].as_array().is_some_and(|a| {
                    a.len() == initial["owners"].as_array().unwrap().len()
                        && a.iter().all(|v| {
                            v.as_u64()
                                .is_some_and(|n| n <= countries.as_array().unwrap().len() as u64)
                        })
                }) =>
        {
            valid()
        }
        "query" if r["message"]["name"] == "neighbors" => {
            let ids = &geo["ids"];
            let Some(i) = region(ids, p) else {
                return reject("unknown region");
            };
            let Some(links) = r["resources"]["links"][i].as_array() else {
                return fault("missing neighbors");
            };
            if !links.iter().all(|n| {
                n.as_u64()
                    .is_some_and(|n| n < ids.as_array().unwrap().len() as u64)
            }) {
                return fault("unknown neighbor");
            }
            read(json!(
                links
                    .iter()
                    .map(|n| &ids[n.as_u64().unwrap() as usize])
                    .collect::<Vec<_>>()
            ))
        }
        "query" if query(r) => read(s.clone()),
        "query" => reject("expected {}"),
        "command" => {
            if p.as_object().map(|o| o.len()) != Some(2) || p.get("owner").is_none() {
                return reject("expected region and owner");
            }
            let Some(i) = region(districts, &p["region"]) else {
                return reject("unknown region");
            };
            let owner = if p["owner"].is_null() {
                0
            } else if let Some(j) = region(countries, &p["owner"]) {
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

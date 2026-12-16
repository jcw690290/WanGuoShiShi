#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
fn report(resources: &Value, y: u64, months: u64) -> Value {
    let people = &resources["people"];
    let base = people["base"].as_array().unwrap();
    let growth = resources["rates"]["growth_divisor"].as_u64().unwrap();
    let participation = resources["rates"]["workforce_percent"].as_u64().unwrap();
    // Demo growth is linear. Store only the elapsed months, not a daily copy of the atlas.
    let residents: Vec<_> = base
        .iter()
        .map(|n| {
            let n = n.as_u64().unwrap();
            n + n * months / growth
        })
        .collect();
    let total = residents.iter().sum::<u64>();
    let workers: Vec<_> = residents.iter().map(|n| n * participation / 100).collect();
    let workforce = workers.iter().sum::<u64>();
    json!({"map":people["map"],"layout":people["layout"],"year":y,"months":months,"workers":workers,"residents":residents,"total":total,"workforce":workforce})
}
fn handle(r: &Value) -> Value {
    let s = &r["state"];
    let p = &r["message"]["payload"];
    match r["op"].as_str().unwrap() {
        "init" => {
            let res = &r["resources"];
            let data = &res["people"];
            if !opening(r, &data["year"])
                || !data["base"].as_array().is_some_and(|a| {
                    a.len() == 660 && a.iter().all(|v| matches!(v.as_u64(), Some(1..=100000000)))
                })
                || !matches!(res["rates"]["growth_divisor"].as_u64(), Some(100..=1000000))
                || !matches!(res["rates"]["workforce_percent"].as_u64(), Some(0..=100))
            {
                return fault("invalid population resources");
            }
            update(json!({"year":data["year"],"months":0}), json!([]))
        }
        "validate_state"
            if opening(r, &s["year"]) && s["months"].as_u64().is_some_and(|m| m < 100000) =>
        {
            valid()
        }
        "validate_event" if p["workforce"].is_u64() && p["total"].is_u64() => valid(),
        "query" if query(r) => read(report(
            &r["resources"],
            s["year"].as_u64().unwrap(),
            s["months"].as_u64().unwrap(),
        )),
        "query" => reject("expected {}"),
        "on_event" => {
            let m = &r["event"]["message"]["payload"];
            let y = s["year"].as_u64().unwrap();
            let months = s["months"].as_u64().unwrap() + 1;
            if !month(m) || *m != (y + months / 12) * 100 + months % 12 + 1 {
                return fault("inconsistent calendar");
            }
            let totals = report(&r["resources"], y, months);
            update(
                json!({"year":y,"months":months}),
                event(
                    "census",
                    json!({"total":totals["total"],"workforce":totals["workforce"]}),
                ),
            )
        }
        _ => fault("invalid population"),
    }
}

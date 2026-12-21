#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);

// With the supported rate and time bounds each count fits in 12 digits.
// Two columns of 128 entries leave room for the header in a 4096-byte event.
const ROWS: usize = 128;

fn report(resources: &Value, y: u64, months: u64) -> Value {
    let people = &resources["people"];
    let base = people["base"].as_array().unwrap();
    let growth = resources["rates"]["growth_divisor"].as_u64().unwrap();
    let participation = resources["rates"]["workforce_percent"].as_u64().unwrap();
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

fn publish(r: &Value, year: u64, months: u64) -> Value {
    let view = report(&r["resources"], year, months);
    let residents = view["residents"].as_array().unwrap();
    let workers = view["workers"].as_array().unwrap();
    let mut events = Vec::new();
    for (part, (people, labor)) in residents.chunks(ROWS).zip(workers.chunks(ROWS)).enumerate() {
        events.push(json!({"name":"district_census","schema":1,"payload":{
            "map":view["map"],"layout":view["layout"],
            "month":(year+months/12)*100+months%12+1,
            "part":part,"parts":residents.len().div_ceil(ROWS),"offset":part*ROWS,
            "total":view["total"],"workforce":view["workforce"],
            "residents":people,"workers":labor
        }}));
    }
    // Preserve the original monthly summary event for the advisor.
    if months > 0 {
        events.push(json!({"name":"census","schema":1,"payload":{
            "total":view["total"],"workforce":view["workforce"]
        }}));
    }
    update(json!({"year":year,"months":months}), Value::Array(events))
}

fn valid_part(p: &Value) -> bool {
    let Some(rows) = p["residents"].as_array() else {
        return false;
    };
    let Some(workers) = p["workers"].as_array() else {
        return false;
    };
    let Some(part) = p["part"].as_u64() else {
        return false;
    };
    !rows.is_empty()
        && rows.len() <= ROWS
        && rows.len() == workers.len()
        && rows
            .iter()
            .zip(workers)
            .all(|(n, w)| matches!((n.as_u64(),w.as_u64()),(Some(n),Some(w)) if w<=n))
        && month(&p["month"])
        && p["map"].is_string()
        && p["layout"].is_u64()
        && p["parts"].as_u64().is_some_and(|parts| part < parts)
        && p["offset"] == part * ROWS as u64
        && p.to_string().len() <= 4096
}

fn handle(r: &Value) -> Value {
    let s = &r["state"];
    let p = &r["message"]["payload"];
    let res = &r["resources"];
    match r["op"].as_str().unwrap() {
        "init" => {
            let data = &res["people"];
            if !aligned(r, data)
                || !data["base"].as_array().is_some_and(|a| {
                    a.len() == data["districts"].as_array().unwrap().len()
                        && a.iter().all(|v| matches!(v.as_u64(), Some(1..=100000000)))
                })
                || !matches!(res["rates"]["growth_divisor"].as_u64(), Some(100..=1000000))
                || !matches!(res["rates"]["workforce_percent"].as_u64(), Some(0..=100))
            {
                return fault("invalid population resources");
            }
            publish(r, data["year"].as_u64().unwrap(), 0)
        }
        "validate_state"
            if s["year"] == res["year"]
                && opening(r, &s["year"])
                && s["months"]
                    .as_u64()
                    .is_some_and(|m| m < 12 * (10000 - s["year"].as_u64().unwrap())) =>
        {
            valid()
        }
        "validate_event"
            if p["workforce"].is_u64()
                && p["total"].is_u64()
                && (r["message"]["name"] == "census" || valid_part(p)) =>
        {
            valid()
        }
        "query" if query(r) => read(report(
            res,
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
            publish(r, y, months)
        }
        _ => fault("invalid population"),
    }
}

#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
fn report(y: u64, months: u64) -> Value {
    let base = if y == 1820 { &POP_1820 } else { &POP_1913 };
    // Demo growth is linear. Store only the elapsed months, not a daily copy of the atlas.
    let residents: Vec<_> = base
        .iter()
        .map(|&n| u64::from(n) + u64::from(n) * months / 2000)
        .collect();
    let total = residents.iter().sum::<u64>();
    let workers: Vec<_> = residents.iter().map(|n| n * 2 / 5).collect();
    let workforce = workers.iter().sum::<u64>();
    json!({"map":MAP,"layout":LAYOUT,"year":y,"months":months,"workers":workers,"residents":residents,"total":total,"workforce":workforce})
}
fn handle(r: &Value) -> Value {
    let s = &r["state"];
    let p = &r["message"]["payload"];
    match r["op"].as_str().unwrap() {
        "init" => match year(r) {
            Some(y) => update(json!({"year":y,"months":0}), json!([])),
            None => fault("invalid opening year"),
        },
        "validate_state"
            if year(r).is_some_and(|y| s["year"] == y)
                && s["months"].as_u64().is_some_and(|m| m < 100000) =>
        {
            valid()
        }
        "validate_event" if p["workforce"].is_u64() && p["total"].is_u64() => valid(),
        "query" if query(r) => read(report(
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
            let totals = report(y, months);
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

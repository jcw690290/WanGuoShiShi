#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
const TICKS_PER_DAY: u64 = 4;

fn handle(r: &Value) -> Value {
    let s = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" if opening(r, &r["resources"]["year"]) => update(
            json!({"date":r["resources"]["year"].as_u64().unwrap()*10000+101,"tick_in_day":0}),
            json!([]),
        ),
        "validate_event" if month(&r["message"]["payload"]) => valid(),
        "validate_state"
            if s["date"]
                .as_u64()
                .is_some_and(|n| n / 10000 >= r["resources"]["year"].as_u64().unwrap())
                && s["tick_in_day"].as_u64().is_some_and(|t| t < TICKS_PER_DAY)
                && s["date"].as_u64().is_some_and(|n| {
                    month(&json!(n / 100))
                        && (1..=days(n / 10000, n / 100 % 100)).contains(&(n % 100))
                }) =>
        {
            valid()
        }
        "query" if query(r) => {
            let date = s["date"].as_u64().unwrap();
            let (y, m, d) = (date / 10000, date / 100 % 100, date % 100);
            let before_year = |year: u64| {
                let n = year - 1;
                365 * n + n / 4 - n / 100 + n / 400
            };
            let elapsed_days = before_year(y)
                - before_year(r["resources"]["year"].as_u64().unwrap())
                + (1..m).map(|month| days(y, month)).sum::<u64>()
                + d
                - 1;
            let tick = s["tick_in_day"].as_u64().unwrap();
            read(
                json!({"date":date,"tick_in_day":tick,"ticks_per_day":TICKS_PER_DAY,"ticks":elapsed_days*TICKS_PER_DAY+tick}),
            )
        }
        "query" => reject("expected {}"),
        "on_step" => {
            let n = s["date"].as_u64().unwrap();
            let tick = s["tick_in_day"].as_u64().unwrap() + 1;
            if tick < TICKS_PER_DAY {
                return update(json!({"date":n,"tick_in_day":tick}), json!([]));
            }
            let (y, m, d) = (n / 10000, n / 100 % 100, n % 100);
            let date = if d < days(y, m) {
                n + 1
            } else if m < 12 {
                (n / 100 + 1) * 100 + 1
            } else if y < 9999 {
                (y + 1) * 10000 + 101
            } else {
                return fault("end of calendar");
            };
            update(
                json!({"date":date,"tick_in_day":0}),
                if date % 100 == 1 {
                    event("month", json!(date / 100))
                } else {
                    json!([])
                },
            )
        }
        _ => fault("invalid calendar"),
    }
}

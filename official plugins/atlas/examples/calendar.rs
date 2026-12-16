#![no_std]
use official_atlas::*;
use wgss_guest::*;
plugin!(handle);
fn handle(r: &Value) -> Value {
    let s = &r["state"];
    match r["op"].as_str().unwrap() {
        "init" if opening(r, &r["resources"]["year"]) => update(
            json!({"date":r["resources"]["year"].as_u64().unwrap()*10000+101}),
            json!([]),
        ),
        "validate_event" if month(&r["message"]["payload"]) => valid(),
        "validate_state"
            if s["date"].as_u64().is_some_and(|n| {
                month(&json!(n / 100)) && (1..=days(n / 10000, n / 100 % 100)).contains(&(n % 100))
            }) =>
        {
            valid()
        }
        "query" if query(r) => read(s.clone()),
        "query" => reject("expected {}"),
        "on_step" => {
            let n = s["date"].as_u64().unwrap();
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
                json!({"date":date}),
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

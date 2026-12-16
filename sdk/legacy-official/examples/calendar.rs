#![no_std]
use official_plugins::*;
use wgss_guest::*;
plugin!(handle);
fn handle(r: &Value) -> Value {
    run(
        r,
        json!({"date":19130101}),
        |s| s.as_object().is_some_and(|m| m.len() == 1) && date_ok(&s["date"]),
        date_ok,
        |s, op, _| {
            if op != "on_step" {
                return fault("expected day");
            }
            let date = s["date"].as_u64().unwrap();
            let (y, m, d) = (date / 10000, date / 100 % 100, date % 100);
            let next = if d < month_length(y, m) {
                date + 1
            } else if m < 12 {
                y * 10000 + (m + 1) * 100 + 1
            } else if y < 9999 {
                (y + 1) * 10000 + 101
            } else {
                return fault("end of calendar");
            };
            update(json!({"date":next}), event("day", next))
        },
    )
}

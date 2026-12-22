#![no_std]
use official_modes::Office;
use serde::{Deserialize, Serialize};
use wgss_guest::*;
plugin!(handle);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct People {
    current: Office,
    pending: Option<Office>,
}

fn handle(r: &Value) -> Value {
    let op = r["op"].as_str().unwrap_or_default();
    let p = &r["message"]["payload"];
    if op == "init" && r["config"] == json!({}) {
        return applied(
            json!({"current":Office::initial(),"pending":null}),
            Value::Null,
            json!([]),
        );
    }
    if op == "validate_event" {
        return if Office::deserialize(p).is_ok_and(Office::valid) {
            read(Value::Null)
        } else {
            fault("invalid appointment")
        };
    }
    let Ok(mut people) = People::deserialize(&r["state"]) else {
        return fault("invalid people state or configuration");
    };
    let current = people.current;
    match op {
        "validate_state"
            if current.valid()
                && people.pending.is_none_or(|next| {
                    (1..=4).any(|choice| current.change(choice) == Some(next))
                }) =>
        {
            read(Value::Null)
        }
        "query" if *p == json!({}) => read(json!({
            "person":current.person, "choices":["林岚","沈舟"],
            "in_office":u8::from(current.in_office), "terms":current.terms,
            "pending":u8::from(people.pending.is_some())
        })),
        "query" => reject("invalid_query"),
        "command" => {
            if people.pending.is_some() {
                return reject("pending_change");
            }
            let Some(next) = p["amount"].as_u64().and_then(|n| current.change(n)) else {
                return reject("invalid_change");
            };
            if p.as_object().map(|o| o.len()) != Some(1) {
                return reject("invalid_change");
            }
            // Commit only at event delivery so authorization and the public
            // report agree even when saved between the request and next step.
            people.pending = Some(next);
            applied(
                json!(people),
                Value::Null,
                json!([{"name":"office","schema":1,"payload":next}]),
            )
        }
        "on_event" => {
            let Some(next) = people.pending.take() else {
                return fault("unexpected office event");
            };
            if r["event"]["message"]["payload"] != json!(next) {
                return fault("office event differs from request");
            }
            people.current = next;
            applied(json!(people), Value::Null, json!([]))
        }
        _ => fault("invalid people operation or state"),
    }
}

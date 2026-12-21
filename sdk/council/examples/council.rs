#![no_std]
//! Only the signature count is mutable. The scenario owns the signing order.
use wgss_guest::*;
plugin!(handle);

fn handle(r: &Value) -> Value {
    let Some(countries) = r["resources"]["opening"]["countries"].as_array() else {
        return fault("missing countries");
    };
    let msg = &r["message"];
    let args = &msg["payload"];
    if r["op"] == "init" {
        if r["config"] != json!({})
            || countries.is_empty()
            || countries.len() > 256
            || countries
                .iter()
                .enumerate()
                .any(|(i, v)| v.as_str().is_none_or(str::is_empty) || countries[..i].contains(v))
        {
            return fault("expected distinct country IDs and empty config");
        }
        return applied(json!(0), Value::Null, json!([]));
    }
    let Some(signed) = r["state"].as_u64().filter(|n| *n <= countries.len() as u64) else {
        return fault("invalid signature count");
    };
    let next = countries.get(signed as usize);
    match r["op"].as_str() {
        Some("validate_state") => read(Value::Null),
        Some("query") if msg["name"] == "authorize" => {
            if next.is_some()
                && args["actor"] == "player"
                && args["service"] == "game.mode"
                && args["service_version"] == 1
                && args["name"] == "sign"
                && args["schema"] == 1
            {
                read(json!({"allow":true}))
            } else {
                read(json!({"allow":false,"reason":"signature_only"}))
            }
        }
        Some("query") if msg["name"] == "report" && *args == json!({}) => read(json!({
            "countries":countries, "signed":signed, "next":next, "won":next.is_none()
        })),
        Some("command") if msg["name"] == "sign" => {
            if next.is_none() || *args != json!({"country":next}) {
                return reject("wrong_signatory");
            }
            applied(json!(signed + 1), json!(signed + 1), json!([]))
        }
        _ => reject("unknown_request"),
    }
}

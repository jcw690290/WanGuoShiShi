use super::{Mode, Office, country};
use serde::Deserialize;
use wgss_guest::*;

pub fn handle(request: &Value, leader: bool) -> Value {
    let op = request["op"].as_str().unwrap_or_default();
    let home = || country(&request["config"], &request["resources"]["opening"]);
    if op == "init" {
        let Some(country) = home() else {
            return fault("expected a scenario country");
        };
        let mode = Mode {
            country: country.into(),
            office: leader.then(Office::initial),
            won: false,
        };
        return applied(json!(mode), Value::Null, json!([]));
    }
    let Ok(mut mode) = Mode::deserialize(&request["state"]) else {
        return fault("invalid mode");
    };
    let msg = &request["message"];
    let input = &msg["payload"];
    match op {
        "validate_state"
            if home() == Some(&mode.country)
                && mode.office.is_some() == leader
                && mode
                    .office
                    .is_none_or(|o| o.valid() && mode.won == (o.terms >= 2)) =>
        {
            read(Value::Null)
        }
        "query" if msg["name"] == "authorize" => match mode.permitted(input) {
            Ok(()) => read(json!({"allow":true})),
            Err(reason) => read(json!({"allow":false,"reason":reason})),
        },
        "query" if msg["name"] == "report" && *input == json!({}) => {
            let office = mode.office;
            let goal = if leader {
                "离任后再度执政"
            } else {
                "接管一个新州"
            };
            read(json!({
                "kind":if leader {"leader"} else {"strategy"}, "country":mode.country,
                "person":office.map_or(0, |o| o.person), "terms":office.map_or(0, |o| o.terms),
                "in_office":u8::from(office.is_none_or(|o| o.in_office)),
                "won":u8::from(mode.won), "goal":goal
            }))
        }
        "query" => reject("invalid_query"),
        "on_event" => {
            let event = &request["event"]["message"];
            let data = &event["payload"];
            match (leader, event["name"].as_str()) {
                (true, Some("office")) => {
                    let Ok(office) = Office::deserialize(data) else {
                        return fault("invalid office");
                    };
                    if !office.valid() {
                        return fault("inconsistent office");
                    }
                    mode.won = office.terms >= 2;
                    mode.office = Some(office);
                }
                (false, Some("transferred")) => {
                    mode.won |= data["owner"].as_str() == Some(&mode.country);
                }
                _ => return fault("invalid mode event"),
            }
            applied(json!(mode), Value::Null, json!([]))
        }
        _ => fault("invalid mode operation or state"),
    }
}

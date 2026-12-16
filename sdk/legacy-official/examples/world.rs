#![no_std]
use official_plugins::*;
use serde::{Deserialize, Serialize};
use wgss_guest::*;
plugin!(handle);
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct World {
    north: u8,
    valley: u8,
    south: u8,
    announced: bool,
}
fn handle(r: &Value) -> Value {
    run(
        r,
        World {
            north: 1,
            valley: 1,
            south: 2,
            announced: false,
        },
        |s| s.north == 1 && s.south == 2 && matches!(s.valley, 1 | 2),
        owner,
        |mut s, op, p| {
            match op {
                "command" => match amount(p) {
                    Some(id @ 1..=2) => s.valley = id as u8,
                    _ => return reject("invalid_owner"),
                },
                "on_step" if s.announced => return update(s, json!([])),
                "on_step" => {}
                _ => return fault("invalid world operation"),
            }
            s.announced = true;
            let events = event("valley_owner", s.valley);
            update(s, events)
        },
    )
}

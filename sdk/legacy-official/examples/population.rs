#![no_std]
use official_plugins::*;
use serde::{Deserialize, Serialize};
use wgss_guest::*;
plugin!(handle);
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct People {
    residents: [u32; 3],
    trained: [u32; 3],
    player_quota: u32,
    ai_quota: u32,
    valley: u8,
    months: u32,
}
fn valid(s: &People) -> bool {
    s.player_quota <= 100
        && s.ai_quota <= 100
        && s.valley <= 2
        && s.months <= 100000
        && (0..3).all(|i| {
            (1..=100000000).contains(&s.residents[i]) && s.trained[i] <= s.residents[i] / 2
        })
}
fn handle(r: &Value) -> Value {
    let initial = People {
        residents: [60000, 20000, 40000],
        trained: [0; 3],
        player_quota: 0,
        ai_quota: 0,
        valley: 0,
        months: 0,
    };
    run(r, initial, valid, summary_ok, |mut s, op, p| {
        match op {
            "command" | "train" => {
                if !quota(p) {
                    return if op == "command" {
                        reject("invalid_quota")
                    } else {
                        fault("invalid AI quota")
                    };
                }
                let value = amount(p).unwrap() as u32;
                if op == "command" {
                    s.player_quota = value
                } else {
                    s.ai_quota = value
                }
                return update(s, json!([]));
            }
            "valley_owner" if owner(p) => s.valley = p.as_u64().unwrap() as u8,
            "day" if date_ok(p) => {
                if p.as_u64().unwrap() % 100 != 1 {
                    return update(s, json!([]));
                }
                if s.valley == 0 {
                    return fault("missing ownership");
                }
                let mut quotas = [s.player_quota, s.ai_quota];
                for (i, country) in [1, s.valley, 2].into_iter().enumerate() {
                    let n = &mut s.residents[i];
                    *n = (*n + *n / 2000).min(100000000);
                    let available = &mut quotas[country as usize - 1];
                    let seats = (*available).min(*n / 2 - s.trained[i]);
                    s.trained[i] += seats;
                    *available -= seats;
                }
                s.months += 1;
            }
            _ => return fault("invalid population input"),
        }
        let total = s.residents.iter().sum::<u32>();
        let home = s.residents[0] + if s.valley == 1 { s.residents[1] } else { 0 };
        let notes = event("census", [total, home, s.trained.iter().sum::<u32>()]);
        update(s, notes)
    })
}

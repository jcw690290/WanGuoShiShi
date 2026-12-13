#![no_std]
use serde::{Deserialize, Serialize};
use wgss_guest::*;
use world::*;
plugin!(handle);

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Buyer {
    visible: Goods,
    consumed: Goods,
    outstanding: Option<Goods>,
    last: Option<Receipt>,
}
fn handle(r: &Value) -> Value {
    let op = r["op"].as_str().unwrap();
    let payload = &r["message"]["payload"];
    match op {
        "init" => return applied(json!(Buyer::default()), Value::Null, json!([])),
        "validate_event" => {
            return if valid_order(payload) {
                read(Value::Null)
            } else {
                fault("invalid order")
            };
        }
        _ => {}
    }
    let Some(mut b) = decode::<Buyer>(&r["state"]) else {
        return fault("invalid buyer");
    };
    match op {
        "validate_state" if b.outstanding != Some([0, 0]) => read(Value::Null),
        "query" if *payload == json!({}) => read(json!(b)),
        "query" => reject("expected {}"),
        "command" => {
            if b.outstanding.is_some() {
                return reject("order pending");
            }
            let Some(order) = decode::<Goods>(payload) else {
                return reject("expected two quantities");
            };
            if order == [0, 0] || order.iter().zip(b.visible).any(|(&q, n)| q > n) {
                return reject("order exceeds visible stock or is empty");
            }
            b.outstanding = Some(order);
            publish(json!(b), "order", json!(order))
        }
        "on_event" => {
            let Some(view) = decode::<View>(&r["event"]["message"]["payload"]) else {
                return fault("invalid view");
            };
            let Some(i) = BUYERS.iter().position(|id| r["module_id"] == *id) else {
                return fault("unknown buyer");
            };
            b.visible = view.stock;
            if let Some(receipt) = view.receipts[i] {
                let Some(order) = b.outstanding.take() else {
                    return fault("unexpected receipt");
                };
                if let Receipt::Filled(goods) = receipt {
                    if goods != order {
                        return fault("incorrect receipt");
                    }
                    for (n, q) in b.consumed.iter_mut().zip(goods) {
                        let Some(next) = n.checked_add(q) else {
                            return fault("consumption overflow");
                        };
                        *n = next;
                    }
                }
                b.last = Some(receipt);
            }
            applied(json!(b), Value::Null, json!([]))
        }
        _ => fault("invalid buyer data"),
    }
}

#![no_std]
use serde::{Deserialize, Serialize};
use wgss_guest::*;
use world::*;
plugin!(handle);

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Warehouse {
    view: View,
    inbound: Option<Harvest>,
    orders: Orders,
}

fn handle(r: &Value) -> Value {
    let op = r["op"].as_str().unwrap();
    match op {
        "init" => return applied(json!(Warehouse::default()), Value::Null, json!([])),
        "validate_event" => {
            return if decode::<View>(&r["message"]["payload"]).is_some() {
                read(Value::Null)
            } else {
                fault("invalid view")
            };
        }
        _ => {}
    }
    let Some(mut w) = decode::<Warehouse>(&r["state"]) else {
        return fault("invalid warehouse");
    };
    match op {
        "validate_state"
            if w.inbound.is_none_or(|h| valid_harvest(&json!(h)))
                && !w.orders.contains(&Some([0, 0])) =>
        {
            read(Value::Null)
        }
        "query" if r["message"]["payload"] == json!({}) => read(json!(w.view)),
        "query" => reject("expected {}"),
        "on_event" => {
            let msg = &r["event"]["message"];
            let payload = &msg["payload"];
            // Only the host-supplied origin identifies the buyer.
            if msg["module_id"] == "world.production"
                && w.inbound.is_none()
                && valid_harvest(payload)
            {
                w.inbound = decode(payload);
            } else if let Some(i) = BUYERS.iter().position(|id| msg["module_id"] == *id)
                && w.orders[i].is_none()
                && valid_order(payload)
            {
                w.orders[i] = decode(payload);
            } else {
                return fault("duplicate or invalid delivery");
            }
            applied(json!(w), Value::Null, json!([]))
        }
        "on_step" => {
            if w.inbound.is_none() && w.orders == [None; 3] {
                return applied(json!(w), Value::Null, json!([]));
            }
            if let Some(harvest) = w.inbound.take() {
                w.view.last_harvest = [[0; 2]; 3];
                for (state, goods) in harvest.into_iter().enumerate() {
                    let country = state % BUYERS.len();
                    for (subtotal, amount) in w.view.last_harvest[country].iter_mut().zip(goods) {
                        *subtotal += amount;
                    }
                }
                for goods in w.view.last_harvest {
                    for (stock, amount) in w.view.stock.iter_mut().zip(goods) {
                        let Some(next) = stock.checked_add(amount) else {
                            return fault("stock overflow");
                        };
                        *stock = next;
                    }
                }
            }
            // Settle complete baskets in country order, regardless of delivery order.
            for (slot, request) in w.orders.iter_mut().enumerate() {
                w.view.receipts[slot] = request.take().map(|basket| {
                    let [grain, cloth] = w.view.stock;
                    match (grain.checked_sub(basket[0]), cloth.checked_sub(basket[1])) {
                        (Some(g), Some(c)) => {
                            w.view.stock = [g, c];
                            Receipt::Filled(basket)
                        }
                        _ => Receipt::Insufficient,
                    }
                });
            }
            publish(json!(w), "settled", json!(w.view))
        }
        _ => fault("invalid warehouse data"),
    }
}

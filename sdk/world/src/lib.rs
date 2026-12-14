//! Contract shared by the miniature world's independent WASM guests.
#![no_std]
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use wgss_guest::*;

pub const BUYERS: [&str; 3] = ["world.a", "world.b", "world.c"];
pub type Goods = [u32; 2]; // grain, cloth
pub type Harvest = [Goods; 10]; // state index modulo 3 identifies its country
pub type Orders = [Option<Goods>; 3];

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Receipt {
    Filled(Goods),
    Insufficient,
}
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub stock: Goods,
    pub last_harvest: [Goods; 3],
    pub receipts: [Option<Receipt>; 3],
}
pub fn decode<T: DeserializeOwned>(v: &Value) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}
pub fn valid_order(v: &Value) -> bool {
    decode::<Goods>(v).is_some_and(|g| g != [0, 0])
}
pub fn valid_harvest(v: &Value) -> bool {
    decode::<Harvest>(v).is_some_and(|h| h.iter().all(|[grain, cloth]| *grain == 1 && *cloth <= 1))
}
pub fn publish(state: Value, name: &str, payload: Value) -> Value {
    applied(
        state,
        Value::Null,
        json!([{"name":name,"schema":1,"payload":payload}]),
    )
}

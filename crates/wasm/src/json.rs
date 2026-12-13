use crate::policy::*;
use anyhow::{Result, ensure};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;
use std::fmt;

// serde_json::Value normally accepts duplicate keys. Detect them before
// conversion, including escaped spellings and nested business objects.
struct Strict(Value);
struct Reader;
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(Reader)
    }
}
impl<'de> Visitor<'de> for Reader {
    type Value = Strict;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("ABI integer JSON")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
        Ok(Strict(v.into()))
    }
    fn visit_unit<E>(self) -> Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Strict, A::Error> {
        let mut map = serde_json::Map::new();
        while let Some((k, Strict(v))) = a.next_entry::<String, Strict>()? {
            if map.insert(k, v).is_some() {
                return Err(de::Error::custom("duplicate key"));
            }
        }
        Ok(Strict(Value::Object(map)))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Strict, A::Error> {
        let mut items = vec![];
        while let Some(Strict(v)) = a.next_element()? {
            if items.len() >= ARRAY {
                return Err(de::Error::custom("array limit"));
            }
            items.push(v)
        }
        Ok(Strict(Value::Array(items)))
    }
}
fn check(v: &Value, d: usize, n: &mut usize) -> Result<()> {
    *n += 1;
    ensure!(d <= DEPTH && *n <= NODES, "JSON depth/node limit");
    match v {
        Value::Number(x) => ensure!(
            x.as_i64().is_some_and(|i| i.unsigned_abs() < 1 << 53),
            "unsafe JSON number"
        ),
        Value::String(s) => ensure!(s.len() <= TEXT, "string limit"),
        Value::Array(a) => {
            ensure!(a.len() <= ARRAY, "array limit");
            for item in a {
                check(item, d + 1, n)?
            }
        }
        Value::Object(o) => {
            for (k, item) in o {
                ensure!(k.len() <= TEXT, "key limit");
                check(item, d + 1, n)?
            }
        }
        _ => (),
    }
    Ok(())
}
pub fn parse(bytes: &[u8]) -> Result<Value> {
    ensure!(bytes.len() <= WIRE, "wire limit");
    let Strict(v) = serde_json::from_slice(bytes)?;
    check(&v, 1, &mut 0)?;
    Ok(v)
}
pub fn encode(v: &Value, limit: usize) -> Result<Vec<u8>> {
    check(v, 1, &mut 0)?;
    let bytes = serde_json::to_vec(v)?;
    ensure!(bytes.len() <= limit, "JSON byte limit {limit}");
    Ok(bytes)
}

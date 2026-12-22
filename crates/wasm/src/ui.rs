//! Presentation callbacks use the same bounded ABI as a guest but no simulation
//! context. State is supplied by the view and never becomes part of a checkpoint.
use crate::{Catalog, engine, json, package::Role};
use anyhow::{Context, Result, ensure};
use serde_json::Value;

const UI_INPUT: usize = 32 * 1024;
const UI_OUTPUT: usize = 128 * 1024;

impl Catalog {
    pub fn ui_event(&self, id: &str, version: &str, input: Value) -> Result<Value> {
        let package = self
            .packages
            .get(&(id.into(), version.into()))
            .context("missing UI")?;
        ensure!(package.role == Role::Ui, "expected UI controller");
        let bytes = self.display_definition(id, version, "assets/ui.wasm")?;
        controller(bytes, &input)
    }
}

fn controller(bytes: &[u8], input: &Value) -> Result<Value> {
    ensure!(
        input["event"]
            .as_str()
            .is_some_and(|e| !e.is_empty() && e.len() <= 128)
            && input["state"].is_object(),
        "invalid UI event"
    );
    let request = json::encode(input, UI_INPUT)?;
    // No imports, including RNG. A trap only fails this view.
    let module = engine::compile(bytes, false)?;
    let budget = engine::Budget::default();
    let response = budget.run(|| engine::execute(&module, &budget, &request, None))?;
    ensure!(response.len() <= UI_OUTPUT, "UI response limit");
    let result = json::parse(&response)?;
    ensure!(
        result["state"].is_object()
            && result
                .as_object()
                .is_some_and(|o| o.keys().all(|k| matches!(k.as_str(), "state" | "view"))),
        "invalid UI response"
    );
    json::encode(&result["state"], UI_INPUT)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn callback(response: &str) -> Vec<u8> {
        let escaped = response.replace('"', "\\22");
        wat::parse_str(format!(
            r#"(module
          (memory (export "memory") 1 1)
          (data (i32.const 16) "{escaped}")
          (func (export "wgss_alloc") (param i32) (result i32) i32.const 512)
          (func (export "wgss_call") (param i32 i32) (result i32) i32.const 0)
          (func (export "wgss_response_ptr") (result i32) i32.const 16)
          (func (export "wgss_response_len") (result i32) i32.const {}))"#,
            response.len()
        ))
        .unwrap()
    }

    #[test]
    fn accepts_view_state_but_never_commands() {
        let mount = json!({"event":"mount","state":{}});
        let good = callback(r#"{"state":{"n":3}}"#);
        assert_eq!(controller(&good, &mount).unwrap()["state"]["n"], 3);
        let cmd = callback(r#"{"state":{},"dispatch":{}}"#);
        assert!(controller(&cmd, &mount).is_err());
        assert!(controller(&good, &json!({"state":{}})).is_err());
        assert!(
            controller(
                &good,
                &json!({"event":"x","state":{"value":"a".repeat(UI_INPUT)}})
            )
            .is_err()
        );
    }
}

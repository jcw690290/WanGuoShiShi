#[path = "wgss-plugin/migrate.rs"]
mod migrate;
#[path = "wgss-plugin/replay.rs"]
mod replay;
use anyhow::{Result, bail, ensure};
use serde_json::{Value, json};
use std::path::Path;
use wgss_kernel_api::*;
use wgss_kernel_lab::{builtins, message, profile};
use wgss_wasm::{Catalog, Versions, check, read_package};

const C: &str = "example.counter";
const O: &str = "example.observer";
fn applied(out: Outcome) -> Result<Value> {
    match out {
        Outcome::Applied(v) => Ok(v),
        other => bail!("{other:?}"),
    }
}
fn demo(catalog: &Catalog) -> Result<Value> {
    let mut p = profile(false);
    let mut versions = Versions::from([("fixture.counter".into(), "0.1.0".into())]);
    for id in [C, O] {
        p.config.insert(id.into(), json!({}));
        versions.insert(id.into(), "1.0.0".into());
    }
    let mut limited = p.clone();
    limited.max_queue = 1;
    let mut broken = catalog.create(limited, &versions)?;
    let add = message(C, "add", json!({"amount":1}));
    applied(broken.dispatch(add.clone()))?;
    ensure!(
        matches!(broken.dispatch(add), Outcome::Fault(_)),
        "queue overflow did not fault"
    );
    ensure!(
        broken.step().is_err()
            && broken.snapshot().is_err()
            && matches!(
                broken.query(message(C, "value", json!({}))),
                Outcome::Fault(_)
            ),
        "fault did not stop session"
    );
    let mut session = catalog.create(p, &versions)?;
    let first = applied(session.dispatch(message(C, "add", json!({"amount":7}))))?;
    let snapshot = session.snapshot().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    // All candidates must fail without touching the live session.
    for (path, bad) in [
        (
            "/modules/example.counter/state/manifest_sha256",
            json!("0".repeat(64)),
        ),
        (
            "/modules/example.counter/state/wasm_sha256",
            json!("0".repeat(64)),
        ),
        ("/modules/example.counter/state/wasm_abi", json!(2)),
        ("/modules/example.counter/state/profile", json!("unknown")),
        (
            "/modules/example.counter/state/execution_policy",
            json!("incompatible"),
        ),
        ("/modules/example.counter/state_schema", json!(2)),
        ("/modules/example.counter/version", json!("4.5.6")),
        ("/modules/example.counter/state/state/value", json!(-1)),
        ("/pending_events/0/message/payload/value", json!(-1)),
    ] {
        let mut edited = json!(snapshot);
        *edited.pointer_mut(path).unwrap() = bad;
        ensure!(
            catalog.restore(serde_json::from_value(edited)?).is_err(),
            "accepted corrupt {path}"
        );
        ensure!(
            session.snapshot().unwrap() == snapshot,
            "live session changed"
        );
    }
    let mut restored = catalog.restore(serde_json::from_slice(&serde_json::to_vec(&snapshot)?)?)?;
    let mut trace = vec![];
    for s in [&mut session, &mut restored] {
        let initial = applied(s.query(message(O, "summary", json!({}))))?;
        ensure!(initial.is_null(), "early delivery");
        s.step().map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let changed = applied(s.query(message(O, "summary", json!({}))))?;
        ensure!(
            changed == json!({"seq":"1","step":"1","value":7}),
            "bad changed"
        );
        applied(s.dispatch(message("fixture.counter", "add", json!({"amount":11}))))?;
        s.step().map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let builtin = applied(s.query(message(O, "summary", json!({}))))?;
        ensure!(
            builtin == json!({"seq":"2","step":"2","value":11}),
            "bad native event"
        );
        trace.push(json!({"first":first,"changed":changed,"builtin":builtin}))
    }
    let before = restored.snapshot().unwrap();
    ensure!(
        matches!(
            restored.dispatch(message(C, "add", json!({"amount":0}))),
            Outcome::Rejected(_)
        ),
        "expected rejection"
    );
    ensure!(before == restored.snapshot().unwrap(), "rejection effects");
    let next = message(C, "add", json!({"amount":3}));
    let result = applied(restored.dispatch(next.clone()))?;
    ensure!(
        result == applied(session.dispatch(next))?
            && trace[0] == trace[1]
            && session.snapshot().unwrap() == restored.snapshot().unwrap(),
        "divergence"
    );
    for payload in [
        json!({"amount":-1}),
        json!({"amount":4294967295u32}),
        json!({"amount":1,"extra":true}),
    ] {
        ensure!(
            matches!(
                restored.dispatch(message(C, "add", payload)),
                Outcome::Rejected(_)
            ),
            "accepted invalid amount"
        );
    }
    ensure!(
        session.snapshot().unwrap() == restored.snapshot().unwrap(),
        "invalid command effects"
    );
    let value = applied(restored.query(message(C, "value", json!({}))))?;
    ensure!(value == json!({"value":10}), "bad value");
    let start = std::time::Instant::now();
    for _ in 0..32 {
        applied(session.dispatch(message(C, "add", json!({"amount":1}))))?;
    }
    session.step().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    ensure!(
        applied(session.query(message(O, "summary", json!({}))))?
            == json!({"seq":"35","step":"3","value":42}),
        "batch order"
    );
    eprintln!("32 commands and 33 deliveries: {:?}", start.elapsed());
    Ok(json!({"events":trace[0],"next":result,"query":value}))
}
// Use the same consumer bytes for both implementations and exercise a real
// serialized checkpoint while notifications from both providers are pending.
fn inventory(catalog: &Catalog, providers: &[String], selected: Option<&str>) -> Result<Value> {
    const CONSUMER: &str = "stock.consumer";
    let mut p = profile(false);
    p.config.clear();
    p.update_order.clear();
    let mut versions = Versions::new();
    for id in providers.iter().map(String::as_str).chain([CONSUMER]) {
        p.config.insert(id.into(), json!({}));
        versions.insert(id.into(), "1.0.0".into());
    }
    if let Some(id) = selected {
        p.providers.insert("inventory".into(), id.into());
    }
    let mut session = catalog.create(p, &versions)?;
    for id in providers {
        let amount = if id == "stock.a" { 3 } else { 8 };
        applied(session.dispatch(message(id, "add", json!({"amount":amount}))))?;
    }
    let snapshot = session.snapshot().map_err(|d| anyhow::anyhow!("{d:?}"))?;
    let mut restored = catalog.restore(serde_json::from_slice(&serde_json::to_vec(&snapshot)?)?)?;
    ensure!(
        session.bindings() == restored.bindings(),
        "provider changed on restore"
    );
    let query = message(CONSUMER, "available", json!({}));
    ensure!(
        applied(restored.query(query.clone()))?.is_null(),
        "early delivery"
    );
    restored.step().map_err(|d| anyhow::anyhow!("{d:?}"))?;
    Ok(
        json!({"provider": restored.bindings()["inventory"].provider,
              "available": applied(restored.query(query))?}),
    )
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let open = |dir: &str| Catalog::open(Path::new(dir), builtins());
    let output = match args.as_slice() {
        [op, dir, input, output] if op == "migrate-production" => {
            migrate::run(&open(dir)?, Path::new(input), Path::new(output))?
        }
        [op, path] if op == "check" => {
            let checked = check(&read_package(Path::new(path))?)?;
            ensure!(
                !builtins()
                    .iter()
                    .any(|(m, _)| m.id == checked["manifest"]["id"]),
                "reserved module ID"
            );
            checked
        }
        [op, dir, path] if op == "install" => {
            open(dir)?.install(&read_package(Path::new(path))?)?
        }
        [op, dir] if op == "list" => json!(open(dir)?.list()),
        [op, dir, path, days] if op == "bench" => replay::bench(&open(dir)?, path, days.parse()?)?,
        [op, dir, path] if op == "replay" => replay::run(&open(dir)?, path, usize::MAX, false)?,
        [op, dir, path, n] if op == "replay" => replay::run(&open(dir)?, path, n.parse()?, false)?,
        [op, dir, path, n, mode] if op == "replay" && mode == "restore" => {
            replay::run(&open(dir)?, path, n.parse()?, true)?
        }
        [op, dir] if op == "demo" => demo(&open(dir)?)?,
        [op, dir, choice, ids @ ..] if op == "inventory" => inventory(
            &open(dir)?,
            ids,
            (choice != "auto").then_some(choice.as_str()),
        )?,
        _ => bail!(
            "wgss-plugin check FILE | install DIR FILE | list DIR | migrate-production DIR OLD NEW | demo DIR | bench DIR LOG DAYS | replay DIR LOG [BATCH [restore]] | inventory DIR auto|ID [PROVIDER ...]"
        ),
    };
    println!("{output}");
    Ok(())
}

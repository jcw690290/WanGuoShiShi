//! Built-in registry shared by both hosts.
use serde_json::{Value, json};
use wgss_fixture_counter::{Counter, ID as C};
use wgss_fixture_observer::{ID as O, Observer};
use wgss_kernel::Session;
use wgss_kernel_api::*;

pub fn builtins() -> Vec<wgss_wasm::Builtin> {
    vec![
        (Counter::metadata(), || Box::<Counter>::default()),
        (Observer::metadata(), || Box::<Observer>::default()),
    ]
}
pub fn available() -> Modules {
    builtins().into_iter().map(|(_, f)| f()).collect()
}
/// Shared session limits. Module selection belongs to the caller.
pub fn base_profile() -> Profile {
    Profile {
        providers: Default::default(),
        config: Default::default(),
        update_order: vec![],
        seed: 42,
        max_queue: 256,
        max_payload: 4096,
        max_work: 1024,
    }
}
pub fn profile(observer: bool) -> Profile {
    let mut p = Profile {
        config: [(C.into(), json!({}))].into(),
        update_order: vec![C.into()],
        ..base_profile()
    };
    if observer {
        p.config.insert(O.into(), json!({}));
    }
    p
}
fn resolve(p: &Profile) -> Modules {
    builtins()
        .into_iter()
        .filter(|(m, _)| p.config.contains_key(&m.id))
        .map(|(_, f)| f())
        .collect()
}
pub fn create(p: Profile) -> Result<Session, Diagnostic> {
    let modules = resolve(&p);
    Session::create(p, modules)
}
pub fn load(slot: &mut Option<Session>, s: Snapshot) -> Result<(), Diagnostic> {
    let modules = resolve(&s.profile);
    *slot = Some(Session::restore(s, modules)?);
    Ok(())
}
pub fn message(id: &str, name: &str, payload: Value) -> Message {
    Message {
        module_id: id.into(),
        name: name.into(),
        schema: 1,
        payload,
    }
}
pub fn add(n: i32) -> Message {
    message(C, "add", json!({"amount":n}))
}
pub fn read(s: &mut Session, id: &str, name: &str) -> Value {
    let Outcome::Applied(v) = s.query(message(id, name, json!({}))) else {
        panic!("query failed")
    };
    v
}
pub fn demo() {
    let mut a = create(profile(true)).unwrap();
    let initial = read(&mut a, O, "summary");
    assert_eq!(read(&mut a, C, "value")["value"], 0);
    assert_eq!(initial, json!({"changes":[],"confirmations":[]}));
    assert_eq!(a.dispatch(add(7)), Outcome::Applied(json!({"value":7})));
    assert_eq!(read(&mut a, C, "value")["value"], 7);
    assert_eq!(read(&mut a, O, "summary"), initial);
    let bytes = serde_json::to_vec(&a.snapshot().unwrap()).unwrap();
    println!(
        "Applied +7, observer unchanged. Saved {} bytes before delivery",
        bytes.len()
    );
    let mut restored = None;
    load(&mut restored, serde_json::from_slice(&bytes).unwrap()).unwrap();
    let mut b = restored.unwrap();
    for i in 1..=2 {
        a.step().unwrap();
        b.step().unwrap();
        let summary = read(&mut b, O, "summary");
        println!("step {i}: {summary}");
        assert_eq!(
            summary["changes"],
            json!([{"seq":"1","step":"1","value":7}])
        );
        assert_eq!(
            summary["confirmations"],
            if i == 1 { json!([]) } else { json!(["2"]) }
        );
        assert_eq!(a.snapshot().unwrap(), b.snapshot().unwrap());
    }
    let before = b.snapshot().unwrap();
    for msg in [add(i32::MAX), message(C, "add", json!({"amount":false}))] {
        assert!(matches!(b.dispatch(msg), Outcome::Rejected(_)));
        assert_eq!(b.snapshot().unwrap(), before);
    }
    let mut p = profile(true);
    p.config.insert(C.into(), json!({"test_fault":true}));
    let mut broken = create(p).unwrap();
    let error = broken.step().unwrap_err();
    assert_eq!(
        (
            &*error.module_id,
            &*error.completed_step,
            &*error.attempted_step
        ),
        (C, "0", "1")
    );
    assert!(matches!(broken.dispatch(add(1)), Outcome::Fault(_)));
    assert!(broken.step().is_err() && broken.snapshot().is_err());
    println!("Rejected unchanged. Faulted and stopped: {error:?}");
}
#[test]
fn end_to_end() {
    demo()
}

/// Canonical hash shared by the CLI and the IPC benchmark.
pub fn canonical_hash(value: impl serde::Serialize) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    let mut v = serde_json::to_value(value)?;
    v.sort_all_objects();
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&v)?)))
}
pub mod checkpoint;

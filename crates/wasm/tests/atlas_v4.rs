//! Real v4 archives and the unchanged v3.1 baseline. Use the desktop event budget.
use serde_json::{Value, json};
use std::{fs, path::Path};
use wgss_kernel_api::{Message, Outcome, Profile, Snapshot};
use wgss_wasm::{Catalog, Runtime, Versions};

const ECON: &str = "official.economy.regional";
const OLD_ECON: &str = "official.economy.1913";
const POP: &str = "official.population";

fn world(legacy: bool) -> (Catalog, Runtime) {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../official plugins");
    for name in [
        "ai",
        "calendar",
        "earth",
        "opening",
        "population",
        "ui",
        "world",
        "atlas-economy",
    ] {
        let kind = if name == "atlas-economy" {
            "economy"
        } else {
            "atlas"
        };
        let variant = if legacy { "" } else { "v4/" };
        let path = root.join(format!("{kind}/{variant}packages/{name}.wgss-plugin"));
        catalog.install(&fs::read(path).unwrap()).unwrap();
    }
    let versions: Versions = catalog
        .list()
        .into_iter()
        .map(|v| {
            (
                v["id"].as_str().unwrap().into(),
                v["version"].as_str().unwrap().into(),
            )
        })
        .collect();
    let profile = Profile {
        providers: Default::default(),
        config: versions.keys().map(|id| (id.clone(), json!({}))).collect(),
        update_order: vec!["official.calendar".into()],
        seed: 42,
        max_queue: 256,
        max_payload: 4096,
        max_work: 1024,
    };
    let runtime = catalog.create(profile, &versions).unwrap();
    (catalog, runtime)
}

fn view(rt: &mut Runtime, id: &str, query: &str, payload: Value) -> Value {
    match rt.query(Message {
        module_id: id.into(),
        name: query.into(),
        schema: 1,
        payload,
    }) {
        Outcome::Applied(value) => value,
        other => panic!("{other:?}"),
    }
}

fn report(rt: &mut Runtime, id: &str) -> Value {
    view(rt, id, "report", json!({}))
}

fn check_parts(snapshot: &Snapshot, month: u64) {
    let parts: Vec<_> = snapshot
        .pending_events
        .iter()
        .filter(|e| e.message.name == "district_census")
        .collect();
    assert!(parts.len() > 1);
    let mut offset = 0;
    for (i, e) in parts.iter().enumerate() {
        assert_eq!(e.message.module_id, POP);
        let payload = &e.message.payload;
        assert!(serde_json::to_vec(payload).unwrap().len() <= 4096);
        assert_eq!(payload["month"], month);
        assert_eq!(payload["map"], "official.map.earth");
        assert_eq!(payload["layout"], 1);
        assert_eq!(payload["part"], i);
        assert_eq!(payload["parts"], parts.len());
        assert_eq!(payload["offset"], offset);
        let residents = payload["residents"].as_array().unwrap();
        let workers = payload["workers"].as_array().unwrap();
        assert_eq!(residents.len(), workers.len());
        offset += residents.len();
    }
    assert_eq!(offset, 660);
}

#[test]
fn next_step_census_and_first_settlement_match_original() {
    let (catalog, mut rt) = world(false);
    let initial = rt.snapshot().unwrap();
    check_parts(&initial, 191301);
    assert_eq!(report(&mut rt, ECON)["ready"], false);
    rt.step().unwrap();
    assert_eq!(
        report(&mut rt, ECON)["workers"],
        report(&mut rt, POP)["workforce"]
    );
    for _ in 1..125 {
        rt.step().unwrap();
    }
    assert_eq!(report(&mut rt, POP)["months"], 1);
    assert_eq!(report(&mut rt, ECON)["months"], 0);
    let pending = rt.snapshot().unwrap();
    check_parts(&pending, 191302);
    assert!(
        pending
            .pending_events
            .iter()
            .any(|e| e.message.name == "census")
    );
    let mut replay = catalog.restore(pending).unwrap();
    replay.step().unwrap();
    rt.step().unwrap();
    assert_eq!(rt.snapshot().unwrap(), replay.snapshot().unwrap());
    assert_eq!(report(&mut rt, ECON)["months"], 1);
    let (_, mut old) = world(true);
    for _ in 0..126 {
        old.step().unwrap();
    }
    for (name, payload) in [
        ("report", json!({})),
        ("region", json!({"region":"Beijing"})),
    ] {
        let mut result = view(&mut rt, ECON, name, payload.clone());
        assert_eq!(
            result.as_object_mut().unwrap().remove("ready"),
            Some(json!(true))
        );
        assert_eq!(result, view(&mut old, OLD_ECON, name, payload));
    }
    println!("First settlement usage {}", json!(rt.usage()));
}

#[test]
fn partial_census_survives_restore_and_rejects_mixed_batches() {
    let (catalog, mut rt) = world(false);
    // Model a different population provider spreading the same ordered batch
    // over two ticks. Preserve the contiguous queue and sequence at each save.
    let mut first = rt.snapshot().unwrap();
    let original = first.pending_events.clone();
    let suffix = first.pending_events.split_off(2);
    first.next_event_seq -= suffix.len() as u64;
    let mut split = catalog.restore(first).unwrap();
    split.step().unwrap();
    assert_eq!(report(&mut split, ECON)["ready"], false);
    let mut saved = split.snapshot().unwrap();
    assert_eq!(saved.modules[ECON].state["state"]["pending"]["next"], 2);
    saved.next_event_seq += suffix.len() as u64;
    saved.pending_events = suffix;
    let bytes = serde_json::to_vec(&saved).unwrap();
    let mut resumed = catalog
        .restore(serde_json::from_slice(&bytes).unwrap())
        .unwrap();
    resumed.step().unwrap();
    rt.step().unwrap();
    rt.step().unwrap();
    assert_eq!(resumed.snapshot().unwrap(), rt.snapshot().unwrap());

    for field in ["layout", "month", "total", "parts"] {
        let mut invalid = saved.clone();
        let p = &mut invalid.pending_events[0].message.payload;
        p[field] = json!(p[field].as_u64().unwrap() + 1);
        let mut bad = catalog.restore(invalid).unwrap();
        assert_eq!(bad.step().unwrap_err().module_id, ECON);
        assert!(bad.snapshot().is_err());
    }
    for i in [1, 3] {
        let mut invalid = saved.clone();
        invalid.pending_events[0].message.payload = original[i].message.payload.clone();
        let mut bad = catalog.restore(invalid).unwrap();
        assert_eq!(bad.step().unwrap_err().module_id, ECON);
    }
}

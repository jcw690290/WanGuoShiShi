//! Real 1913 packages under the standard Wasm host policy.
use serde_json::{Value, json};
use wgss_kernel_api::{Message, Outcome, Profile};
use wgss_wasm::{Catalog, Runtime, Versions};

const ECONOMY: &str = "official.economy.1913";
const POPULATION: &str = "official.population";
const WORLD: &str = "official.world";
const CALENDAR: &str = "official.calendar";

fn message(module: &str, name: &str, payload: Value) -> Message {
    Message {
        module_id: module.into(),
        name: name.into(),
        schema: 1,
        payload,
    }
}

fn applied(outcome: Outcome) -> Value {
    match outcome {
        Outcome::Applied(value) => value,
        other => panic!("{other:?}"),
    }
}

fn report(rt: &mut Runtime, module: &str) -> Value {
    applied(rt.query(message(module, "report", json!({}))))
}

fn beijing(rt: &mut Runtime) -> Value {
    applied(rt.query(message(ECONOMY, "region", json!({"region":"Beijing"}))))
}

#[test]
#[ignore = "runs a full year with the shipped 0.2.0 package"]
fn full_atlas_year_and_pending_events() {
    check_year("economy/packages/atlas-economy.wgss-plugin");
}

#[test]
#[ignore = "requires running official plugins/economy/build.py"]
fn rebuilt_atlas_year_and_pending_events() {
    check_year("economy/target/packages/atlas-economy.wgss-plugin");
}

fn check_year(archive: &str) {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../official plugins");
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    let mut versions = Versions::new();
    for (package, id) in [
        ("ai", "official.ai"),
        ("calendar", CALENDAR),
        ("earth", "official.map.earth"),
        ("opening", "official.scenario.1913"),
        ("population", POPULATION),
        ("ui", "official.ui"),
        ("world", WORLD),
    ] {
        let path = root.join(format!("atlas/packages/{package}.wgss-plugin"));
        catalog.install(&std::fs::read(path).unwrap()).unwrap();
        versions.insert(id.into(), "3.1.0".into());
    }
    let mut profile = Profile {
        providers: Default::default(),
        config: versions.keys().map(|id| (id.clone(), json!({}))).collect(),
        update_order: vec![CALENDAR.into()],
        seed: 42,
        max_queue: 256,
        max_payload: 4096,
        max_work: 1024,
    };
    {
        let mut base = catalog.create(profile.clone(), &versions).unwrap();
        base.step().unwrap();
        assert_eq!(report(&mut base, POPULATION)["workforce"], 5_638_400);
    }

    let path = root.join(archive);
    catalog.install(&std::fs::read(path).unwrap()).unwrap();
    versions.insert(ECONOMY.into(), "0.2.0".into());
    profile.config.insert(ECONOMY.into(), json!({}));
    let mut rt = catalog.create(profile, &versions).unwrap();
    let panels = json!(rt.panels());
    let district = &panels[ECONOMY]["district"];
    assert_eq!(district["query"], "region");
    assert_eq!(district["metrics"].as_array().unwrap().len(), 10);
    assert_eq!(district["action"]["command"], "tax");
    let initial = report(&mut rt, ECONOMY);
    assert_eq!(initial["regions"], 660);
    assert_eq!(initial["owned"], 650);
    assert_eq!(initial["countries"], 47);
    assert_eq!(initial["workers"], 5_638_400);
    let home = beijing(&mut rt);
    assert_eq!(home["region"], "Beijing");
    assert_ne!(home["owner"], "country_29");

    let tax =
        |country: &str, rate: i32| message(ECONOMY, "tax", json!({"country":country,"rate":rate}));
    let before = rt.snapshot().unwrap();
    for invalid in [
        tax("country_29", 51),
        tax("country_29", -1),
        tax("unknown", 10),
    ] {
        assert!(matches!(rt.dispatch(invalid), Outcome::Rejected(_)));
    }
    assert_eq!(rt.snapshot().unwrap(), before);
    assert_eq!(applied(rt.dispatch(tax("country_29", 50))), Value::Null);

    // The calendar emits month, then population emits census one tick later.
    for _ in 0..124 {
        rt.step().unwrap();
    }
    assert_eq!(report(&mut rt, POPULATION)["months"], 0);
    rt.step().unwrap();
    assert_eq!(report(&mut rt, POPULATION)["months"], 1);
    assert_eq!(report(&mut rt, ECONOMY)["months"], 0);
    applied(rt.dispatch(message(
        WORLD,
        "transfer",
        json!({"region":"Beijing","owner":"country_29"}),
    )));
    assert_eq!(beijing(&mut rt)["owner"], home["owner"]);
    let pending = rt.snapshot().unwrap();
    for (id, name) in [(POPULATION, "census"), (WORLD, "transferred")] {
        assert!(
            pending
                .pending_events
                .iter()
                .any(|e| { e.message.module_id == id && e.message.name == name })
        );
    }
    let save = serde_json::to_vec(&pending).unwrap();
    let mut replay = catalog
        .restore(serde_json::from_slice(&save).unwrap())
        .unwrap();
    rt.step().unwrap();
    replay.step().unwrap();
    assert_eq!(rt.snapshot().unwrap(), replay.snapshot().unwrap());
    let moved = beijing(&mut rt);
    assert_eq!(moved["owner"], "country_29");
    assert_eq!(moved["tax"], 50);
    assert_eq!(moved["months"], 1);

    let mut sizes = Vec::new();
    for (i, days) in [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        .into_iter()
        .enumerate()
    {
        // January has already settled at tick 126.
        if i > 0 {
            for _ in 0..days * 4 {
                rt.step().unwrap();
            }
        }
        let economy = report(&mut rt, ECONOMY);
        let people = report(&mut rt, POPULATION);
        assert_eq!(economy["months"], i + 1);
        assert_eq!(economy["months"], people["months"]);
        assert_eq!(economy["workers"], people["workforce"]);
        assert_eq!(economy["owned"], 650);
        let production = economy["production"].as_array().unwrap();
        assert_eq!(production.len(), 5);
        assert!(
            production
                .iter()
                .all(|quantity| quantity.as_u64().unwrap() > 0)
        );
        let snapshot = rt.snapshot().unwrap();
        let bytes = serde_json::to_vec(&snapshot.modules[ECONOMY].state["state"])
            .unwrap()
            .len();
        assert!((1..=1_048_576).contains(&bytes));
        sizes.push(bytes);
    }
    assert_eq!(report(&mut rt, CALENDAR)["date"], 19140101);
    assert_eq!(beijing(&mut rt)["owner"], "country_29");
    assert!(rt.usage().peak_fuel > 0 && rt.usage().peak_fuel <= 300_000_000);
    assert!(rt.usage().peak_callbacks <= 256);
    println!(
        "1462 ticks: usage={} monthly_state_bytes={sizes:?}",
        json!(rt.usage())
    );
}

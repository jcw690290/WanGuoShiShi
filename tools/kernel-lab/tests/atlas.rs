use serde_json::{Value, json};
use wgss_kernel_api::Message;
use wgss_kernel_lab::{builtins, profile};
use wgss_wasm::{Catalog, Runtime, Versions};

// These archives are the inputs of the historical scenario test. Neither the
// lab library nor its CLI should need to ship a particular distribution.
fn install_atlas(catalog: &mut Catalog) {
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../official plugins/atlas/packages");
    for name in [
        "calendar",
        "world",
        "population",
        "ai",
        "ui",
        "earth",
        "opening",
    ] {
        let archive =
            wgss_wasm::read_package(&packages.join(format!("{name}.wgss-plugin"))).unwrap();
        catalog.install(&archive).unwrap();
    }
}

fn report(s: &mut Runtime, id: &str) -> Value {
    let v = json!(s.panel_call(&format!("official.{id}"), None).unwrap());
    assert!(v["Applied"].is_object(), "{v}");
    v["Applied"].clone()
}
fn msg(name: &str, payload: Value) -> Message {
    Message {
        module_id: "official.world".into(),
        name: name.into(),
        schema: 1,
        payload,
    }
}
#[test]
fn historical_atlas() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Catalog::open(dir.path(), builtins()).unwrap();
    install_atlas(&mut c);
    {
        let (year, count) = (1913, 650);
        let mut p = profile(false);
        let versions: Versions = [
            "world",
            "population",
            "calendar",
            "ai",
            "ui",
            "map.earth",
            "scenario.1913",
        ]
        .iter()
        .map(|id| (format!("official.{id}"), "3.1.0".into()))
        .collect();
        p.update_order = vec!["official.calendar".into()];
        p.config = versions.keys().map(|id| (id.clone(), json!({}))).collect();
        let mut s = c.create(p.clone(), &versions).unwrap();
        assert!(
            s.display_resource("official.map.earth", "data/earth.polygons")
                .unwrap()
                .len()
                > 1_000_000
        );
        assert!(
            s.display_resource("official.map.earth", "data/geography.json")
                .is_err()
        );
        assert!(
            s.display_resource("official.population", "data/rates.json")
                .is_err()
        );
        assert!(
            s.display_resource("official.ui", "data/coast.layer.json")
                .is_ok()
        );
        let mut tampered = s.snapshot().unwrap();
        let data = &mut tampered
            .modules
            .get_mut("official.map.earth")
            .unwrap()
            .state;
        assert_eq!(data["kind"], "data");
        assert!(data["state"].is_null());
        data["manifest_sha256"] = json!("changed");
        assert!(c.restore(tampered).is_err());
        let mut missing = versions.clone();
        let mut incomplete = p.clone();
        missing.remove("official.scenario.1913");
        incomplete.config.remove("official.scenario.1913");
        assert!(c.create(incomplete, &missing).is_err());
        let world = report(&mut s, "world");
        let pop = report(&mut s, "population");
        assert_eq!(pop["total"], 14096000);
        assert_eq!(pop["workforce"], 5638400);
        let owners = world["owners"].as_array().unwrap();
        assert_eq!(owners.len(), 660);
        assert_eq!(owners.iter().filter(|id| **id != 0).count(), count);
        assert!(
            json!(s.query(msg("neighbors", json!("Beijing"))))["Applied"]
                .as_array()
                .unwrap()
                .len()
                > 1
        );
        assert!(
            json!(s.dispatch(msg("transfer", json!({"region":"unknown","owner":null}))))
                .get("Rejected")
                .is_some()
        );
        assert!(
            json!(s.dispatch(msg(
                "transfer",
                json!({"region":"Beijing","owner":"country_29"})
            )))
            .get("Applied")
            .is_some()
        );
        for tick in 0..=4 {
            let time = report(&mut s, "calendar");
            assert_eq!(time["ticks"], tick);
            assert_eq!(time["tick_in_day"], tick % 4);
            assert_eq!(time["date"], 19130101 + tick / 4);
            assert_eq!(time["ticks_per_day"], 4);
            s.step().unwrap();
        }
        // Restore at 06:00, then again at midnight with a pending month event.
        let mut restored = c.restore(s.snapshot().unwrap()).unwrap();
        for (i, a) in [&mut s, &mut restored].into_iter().enumerate() {
            for _ in 5..124 {
                a.step().unwrap();
            }
            assert_eq!(report(a, "calendar")["date"], 19130201);
            assert_eq!(report(a, "population")["months"], 0);
            if i == 1 {
                *a = c.restore(a.snapshot().unwrap()).unwrap();
            }
            a.step().unwrap();
            assert_eq!(report(a, "population")["months"], 1);
            for _ in 125..132 {
                a.step().unwrap();
            }
            assert_eq!(report(a, "ui")["transfers"], 1);
            assert_eq!(report(a, "world")["revision"], 1);
            assert_eq!(report(a, "population")["months"], 1);
            assert_eq!(report(a, "calendar")["date"], year * 10000 + 203);
        }
        assert_eq!(
            json!(s.snapshot().unwrap()),
            json!(restored.snapshot().unwrap())
        );
        println!(
            "{year}: {} bytes {}",
            serde_json::to_vec(&s.snapshot().unwrap()).unwrap().len(),
            json!(s.usage())
        );
        let mut minimal = versions;
        for id in ["official.ai", "official.ui"] {
            p.config.remove(id);
            minimal.remove(id);
        }
        let mut headless = c.create(p, &minimal).unwrap();
        assert!(
            headless
                .display_resource("official.ui", "data/coast.layer.json")
                .is_err()
        );
        assert_eq!(report(&mut headless, "world"), world);
    }
}

#[test]
#[ignore = "660-region simulation, including a burst at the first month boundary"]
fn atlas_load() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Catalog::open(dir.path(), builtins()).unwrap();
    install_atlas(&mut c);
    let mut p = profile(false);
    let versions: Versions = [
        "world",
        "population",
        "calendar",
        "ai",
        "ui",
        "map.earth",
        "scenario.1913",
    ]
    .iter()
    .map(|id| (format!("official.{id}"), "3.1.0".into()))
    .collect();
    p.update_order = vec!["official.calendar".into()];
    p.config = versions.keys().map(|id| (id.clone(), json!({}))).collect();
    let mut s = c.create(p, &versions).unwrap();
    let mut times = vec![];
    for i in 0..4800 {
        if i == 124 {
            for _ in 0..4 {
                for owner in ["country_29", "country_01"] {
                    let result =
                        s.dispatch(msg("transfer", json!({"region":"Beijing","owner":owner})));
                    assert!(json!(result).get("Applied").is_some());
                }
            }
        }
        let start = std::time::Instant::now();
        s.step().unwrap();
        times.push(start.elapsed());
    }
    times.sort();
    assert_eq!(report(&mut s, "ui")["transfers"], 8);
    assert_eq!(report(&mut s, "population")["months"], 39);
    let snapshot = s.snapshot().unwrap();
    let size = serde_json::to_vec(&snapshot).unwrap().len();
    println!(
        "1200 days: P95 {:?}, {} bytes {}",
        times[4559],
        size,
        json!(s.usage())
    );
    let mut loaded = c.restore(snapshot).unwrap();
    assert_eq!(report(&mut s, "world"), report(&mut loaded, "world"));
}

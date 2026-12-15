use serde_json::{Value, json};
use wgss_kernel_api::Message;
use wgss_kernel_lab::{builtins, official, profile};
use wgss_wasm::{Catalog, Runtime, Versions};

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
    official::install(&mut c).unwrap();
    for (year, count) in [(1913, 650), (1820, 544)] {
        let mut p = profile(false);
        let versions: Versions = ["world", "population", "calendar", "ai", "ui"]
            .iter()
            .map(|id| (format!("official.{id}"), "2.0.0".into()))
            .collect();
        p.update_order = vec!["official.calendar".into()];
        p.config = versions
            .keys()
            .map(|id| (id.clone(), json!({"year":year})))
            .collect();
        let mut s = c.create(p.clone(), &versions).unwrap();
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
        let mut restored = c.restore(s.snapshot().unwrap()).unwrap();
        for a in [&mut s, &mut restored] {
            for _ in 0..33 {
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
        assert_eq!(report(&mut headless, "world"), world);
    }
}

#[test]
#[ignore = "660-region simulation, including a burst at the first month boundary"]
fn atlas_load() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Catalog::open(dir.path(), builtins()).unwrap();
    official::install(&mut c).unwrap();
    let mut p = profile(false);
    let versions: Versions = ["world", "population", "calendar", "ai", "ui"]
        .iter()
        .map(|id| (format!("official.{id}"), "2.0.0".into()))
        .collect();
    p.update_order = vec!["official.calendar".into()];
    p.config = versions.keys().map(|id| (id.clone(), json!({}))).collect();
    let mut s = c.create(p, &versions).unwrap();
    let mut times = vec![];
    for i in 0..1200 {
        if i == 31 {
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
        times[1139],
        size,
        json!(s.usage())
    );
    let mut loaded = c.restore(snapshot).unwrap();
    assert_eq!(report(&mut s, "world"), report(&mut loaded, "world"));
}

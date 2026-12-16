use serde_json::{Value, json};
use wgss_kernel_lab::{builtins, profile};
use wgss_wasm::{Catalog, Runtime, Versions};

fn view(s: &mut Runtime, id: &str, amount: Option<u32>) -> Value {
    json!(s.panel_call(&format!("official.{id}"), amount).unwrap())
}

#[test]
fn installed_world() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Catalog::open(dir.path(), builtins()).unwrap();
    install_legacy(&mut c);
    install_legacy(&mut c);
    let c = Catalog::open(dir.path(), builtins()).unwrap();
    let mut p = profile(false);
    let mut versions: Versions = ["calendar", "world", "ai", "population", "ui"]
        .iter()
        .map(|k| (format!("official.{k}"), "1.0.0".into()))
        .collect();
    p.config = versions.keys().map(|k| (k.clone(), json!({}))).collect();
    p.update_order = vec!["official.calendar".into(), "official.world".into()];
    let mut s = c.create(p.clone(), &versions).unwrap();
    assert_eq!(s.panels().len(), 5);
    assert!(
        view(&mut s, "population", Some(101))
            .get("Rejected")
            .is_some()
    );
    assert!(
        view(&mut s, "population", Some(20))
            .get("Applied")
            .is_some()
    );
    for _ in 0..31 {
        s.step().unwrap();
    }
    assert_eq!(view(&mut s, "calendar", None)["Applied"]["date"], 19130201);
    let mut restored = c.restore(s.snapshot().unwrap()).unwrap();
    for session in [&mut s, &mut restored] {
        session.step().unwrap();
        assert_eq!(
            view(session, "population", None)["Applied"]["trained"],
            json!([20, 0, 40])
        );
        session.step().unwrap();
        assert_eq!(view(session, "ui", None)["Applied"]["total"], 120060);
        assert!(view(session, "world", Some(2)).get("Applied").is_some());
        for _ in 0..2 {
            session.step().unwrap();
        }
        assert_eq!(view(session, "ui", None)["Applied"]["home"], 60030);
        assert_eq!(view(session, "population", None)["Applied"]["ai_quota"], 80);
    }
    assert_eq!(
        json!(s.snapshot().unwrap()),
        json!(restored.snapshot().unwrap())
    );
    for id in ["official.ai", "official.ui"] {
        versions.remove(id);
        p.config.remove(id);
    }
    let mut minimal = c.create(p.clone(), &versions).unwrap();
    for _ in 0..32 {
        minimal.step().unwrap();
    }
    assert_eq!(
        view(&mut minimal, "population", None)["Applied"]["ai_quota"],
        0
    );
    versions.remove("official.world");
    p.config.remove("official.world");
    p.update_order.pop();
    assert!(c.create(p, &versions).is_err());
}

#[test]
#[ignore = "multi-year simulation and shared budget measurement"]
fn long_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut c = Catalog::open(dir.path(), builtins()).unwrap();
    install_legacy(&mut c);
    let mut p = profile(false);
    let versions: Versions = ["calendar", "world", "ai", "population", "ui"]
        .iter()
        .map(|k| (format!("official.{k}"), "1.0.0".into()))
        .collect();
    p.config = versions.keys().map(|k| (k.clone(), json!({}))).collect();
    p.update_order = vec!["official.calendar".into(), "official.world".into()];
    let mut s = c.create(p, &versions).unwrap();
    let mut times = vec![];
    for i in 0..1200 {
        if i == 29 {
            for country in [1, 2, 1, 2, 1, 2, 1, 2] {
                assert!(
                    view(&mut s, "world", Some(country))
                        .get("Applied")
                        .is_some()
                );
            }
        }
        let start = std::time::Instant::now();
        s.step().unwrap();
        times.push(start.elapsed());
        if i == 1153 {
            assert_eq!(view(&mut s, "calendar", None)["Applied"]["date"], 19160229);
        }
    }
    times.sort();
    let size = serde_json::to_vec(&s.snapshot().unwrap()).unwrap().len();
    println!(
        "P95 {:?}, snapshot {} bytes, usage {}",
        times[1139],
        size,
        json!(s.usage())
    );
    assert!(size < 32768);
}

fn install_legacy(c: &mut Catalog) {
    for name in ["calendar", "world", "ai", "population", "ui"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../sdk/legacy-official/packages")
            .join(format!("{name}.wgss-plugin"));
        c.install(&std::fs::read(path).unwrap()).unwrap();
    }
}

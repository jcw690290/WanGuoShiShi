//! Public host acceptance for the optional economy experiment. Build packages first.
use serde_json::{Value, json};
use std::time::Instant;
use wgss_kernel_api::{Message, Outcome, Profile};
use wgss_wasm::{Catalog, Runtime, Versions};

const CLOCK: &str = "official.economy.clock";
const CORE: &str = "official.economy";
const DATA: &str = "official.economy.basic";
const LABOR: &str = "official.economy.labor";

fn install(dir: &std::path::Path) -> Catalog {
    let mut catalog = Catalog::open(dir, vec![]).unwrap();
    for name in ["basic", "economy", "labor", "clock"] {
        let path = format!(
            "{}/../../official plugins/economy/target/packages/{name}.wgss-plugin",
            env!("CARGO_MANIFEST_DIR")
        );
        catalog.install(&std::fs::read(path).unwrap()).unwrap();
    }
    catalog
}

fn setup(labor: bool) -> (Profile, Versions) {
    let mut profile = Profile {
        providers: Default::default(),
        config: Default::default(),
        update_order: vec![CLOCK.into()],
        seed: 42,
        max_queue: 64,
        max_payload: 4096,
        max_work: 128,
    };
    let mut versions = Versions::new();
    for id in [DATA, CORE, LABOR, CLOCK] {
        if id == LABOR && !labor {
            continue;
        }
        profile.config.insert(id.to_string(), json!({}));
        versions.insert(
            id.to_string(),
            if id == CORE { "0.2.0" } else { "0.1.0" }.into(),
        );
    }
    (profile, versions)
}

fn message(id: &str, name: &str, payload: Value) -> Message {
    Message {
        module_id: id.to_string(),
        name: name.to_string(),
        schema: 1,
        payload,
    }
}

fn value(outcome: Outcome) -> Value {
    match outcome {
        Outcome::Applied(result) => result,
        other => panic!("{other:?}"),
    }
}

fn ledger(rt: &mut Runtime) -> Value {
    value(rt.query(message(CORE, "ledger", json!({}))))
}

#[test]
#[ignore = "release timing probe, requires build.py packages or WGSS_ECON_BASELINE"]
fn profile_settlement_steps() {
    let dir = tempfile::tempdir().unwrap();
    let (mut profile, mut versions) = setup(true);
    let catalog = if let Some(root) = std::env::var_os("WGSS_ECON_BASELINE") {
        let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
        for name in ["basic", "economy", "labor"] {
            let path = std::path::Path::new(&root).join(format!("{name}.wgss-plugin"));
            catalog.install(&std::fs::read(path).unwrap()).unwrap();
        }
        profile.config.remove("official.economy.clock");
        versions.remove("official.economy.clock");
        versions.insert(CORE.into(), "0.1.0".into());
        profile.update_order = vec![CORE.into()];
        catalog
    } else {
        install(dir.path())
    };
    let mut world = catalog.create(profile, &versions).unwrap();
    println!("versions={versions:?}");
    let mut step = 0;
    for start in [116, 1556] {
        while step < start {
            world.step().unwrap();
            step += 1;
        }
        let snap = world.snapshot().unwrap();
        let state = &snap.modules[CORE].state;
        println!(
            "start={start} bytes={} history={}",
            serde_json::to_vec(state).unwrap().len(),
            state["state"]["history"].as_array().map_or(0, Vec::len)
        );
        let mut expected = None;
        for run in 1..=2 {
            let mut samples = [const { Vec::new() }; 8];
            for _ in 0..12 {
                let mut rt = catalog.restore(snap.clone()).unwrap();
                let mut prev = rt.usage();
                for bucket in &mut samples {
                    let t = Instant::now();
                    rt.step().unwrap();
                    let us = t.elapsed().as_micros();
                    let now = rt.usage();
                    bucket.push((
                        us,
                        now.callbacks - prev.callbacks,
                        prev.peak_fuel,
                        now.peak_fuel,
                    ));
                    prev = now;
                }
                let result = rt.snapshot().unwrap();
                assert_eq!(expected.get_or_insert_with(|| result.clone()), &result);
            }
            for (offset, mut bucket) in samples.into_iter().enumerate() {
                bucket.sort_unstable();
                let pct = |p: usize| bucket[(p * bucket.len()).div_ceil(100) - 1].0;
                let (_, calls, before, after) = bucket[0];
                assert!(
                    bucket
                        .iter()
                        .all(|&(_, c, b, a)| (c, b, a) == (calls, before, after))
                );
                println!(
                    "run={run} step={} p50_us={} p95_us={} callbacks={calls} cumulative_peak_fuel={before}->{after}",
                    start + offset + 1,
                    pct(50),
                    pct(95)
                );
            }
        }
    }
}

#[test]
#[ignore = "requires build.py packages"]
fn real_packages_require_data_and_allow_removing_labor() {
    let dir = tempfile::tempdir().unwrap();
    let catalog = install(dir.path());
    let (mut p, mut v) = setup(false);
    let mut base = catalog.create(p.clone(), &v).unwrap();
    assert!(base.unavailable()[CORE].contains_key("economy.labor"));
    assert_eq!(base.panels().len(), 1);
    let before = base.snapshot().unwrap();
    assert_eq!(value(base.panel_call(CORE, None).unwrap())["grain"], 30);
    assert!(matches!(
        base.query(message(CORE, "ledger", json!({"x":2}))),
        Outcome::Rejected(_)
    ));
    assert_eq!(before, base.snapshot().unwrap());
    let mut forged = before;
    forged.modules.get_mut(CORE).unwrap().state["state"]["accounts"][0]["cash"] = json!(0);
    assert!(catalog.restore(forged).is_err());

    p.config.insert(CORE.into(), json!({"recipe":"scarce"}));
    let mut scarce = catalog.create(p.clone(), &v).unwrap();
    for rt in [&mut base, &mut scarce] {
        for _ in 0..16 {
            rt.step().unwrap();
        }
    }
    assert_eq!(ledger(&mut base)["last"]["produced"][3], 2);
    assert!(ledger(&mut scarce)["last"]["produced"][3].as_u64().unwrap() < 2);
    assert_eq!(
        value(scarce.query(message(CORE, "catalog", json!({}))))["recipes"][3]["input"][2],
        3
    );
    p.config.insert(CORE.into(), json!({"recipe":"unknown"}));
    assert!(catalog.create(p.clone(), &v).is_err());
    p.config.insert(CORE.into(), json!({}));
    p.config.remove(DATA);
    v.remove(DATA);
    assert!(catalog.create(p, &v).is_err());
}

#[test]
#[ignore = "requires build.py packages"]
fn panel_commands_and_delayed_events_survive_restore() {
    let dir = tempfile::tempdir().unwrap();
    let catalog = install(dir.path());
    let (p, v) = setup(true);
    let mut player = catalog.create(p.clone(), &v).unwrap();
    let mut ai = catalog.create(p, &v).unwrap();
    for amount in [10, 25] {
        let action = player.panel_call(CORE, Some(amount)).unwrap();
        assert_eq!(matches!(action, Outcome::Applied(_)), amount == 10);
        assert_eq!(
            action,
            ai.dispatch(message(CORE, "relief", json!({"amount":amount})))
        );
    }
    for rt in [&mut player, &mut ai] {
        let before = rt.snapshot().unwrap();
        assert!(matches!(
            rt.dispatch(message(
                LABOR,
                "supply",
                json!({"workers":[101,50,50,50,50,50]})
            )),
            Outcome::Rejected(_)
        ));
        assert_eq!(rt.snapshot().unwrap(), before);
        value(rt.dispatch(message(
            CORE,
            "purchase",
            json!({"country":0,"good":0,"units":10,"limit":6}),
        )));
        for _ in 0..3 {
            rt.step().unwrap();
        }
        for n in 0..16 {
            value(rt.dispatch(message(
                LABOR,
                "supply",
                json!({"workers":[50,50,n,50,50,50]}),
            )));
        }
        assert_eq!(ledger(rt)["workers"][2], 50);
    }
    let queued = ai.snapshot().unwrap();
    assert_eq!(queued.pending_events.len(), 17);
    ai = catalog.restore(queued).unwrap();
    for step in 4..=125 {
        player.step().unwrap();
        ai.step().unwrap();
        let current = ai.snapshot().unwrap();
        assert_eq!(player.snapshot().unwrap(), current, "tick {step}");
        if step == 8 {
            assert_eq!(ledger(&mut ai)["firms"][2]["output"], 1);
        }
        if step == 4 {
            let state = ledger(&mut ai);
            assert_eq!(state["workers"][2], 15);
            // The clock queued the close before the late workforce changes.
            assert_eq!(state["firms"][2]["output"], 6);
            assert_eq!(state["last"]["spent"][0], 40);
            assert!(state["orders"][0].is_null());
            assert_eq!(current.pending_events[0].message.name, "settled");
            println!("burst usage {}", json!(player.usage()));
            ai = catalog.restore(current).unwrap();
        }
    }
}

#[test]
#[ignore = "long release test: ten years, build.py packages"]
fn ten_years_in_wasm() {
    let dir = tempfile::tempdir().unwrap();
    let catalog = install(dir.path());
    let (p, v) = setup(true);
    let mut rt = catalog.create(p, &v).unwrap();
    let mut steps = Vec::new();
    let mut peak = 0;
    let mut sizes = Vec::new();
    for tick in 1..=14_400 {
        let start = Instant::now();
        rt.step().unwrap();
        steps.push(start.elapsed());
        peak = peak.max(rt.usage().peak_fuel);
        if tick % 1440 == 0 {
            let save = rt.snapshot().unwrap();
            let bytes = serde_json::to_vec(&save.modules[CORE].state["state"])
                .unwrap()
                .len();
            sizes.push(bytes);
            rt = catalog.restore(save.clone()).unwrap();
            assert_eq!(rt.snapshot().unwrap(), save);
        }
    }
    steps.sort_unstable();
    let final_state = ledger(&mut rt);
    assert_eq!(final_state["day"], 3600);
    assert_eq!(final_state["history"].as_array().unwrap().len(), 12);
    assert!(
        final_state["last"]["produced"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n.as_u64().unwrap() > 0)
    );
    assert!(sizes.iter().all(|&s| s > 0 && s <= sizes[0] + 1024));
    println!(
        "14400 ticks: p95={:?} peak_fuel={peak} yearly_state_bytes={sizes:?}",
        steps[steps.len() * 95 / 100]
    );
}

//! Exercise the published packages through the same API as the host.
use serde_json::{Value, json};
use std::{fs, path::Path};
use wgss_kernel_api::{Message, Outcome, Profile};
use wgss_wasm::{Catalog, Runtime, Versions};

const STRATEGY: &str = "official.mode.strategy";
const LEADER: &str = "official.mode.leader";
const PEOPLE: &str = "official.people";
const WORLD: &str = "official.world";
const ECONOMY: &str = "official.economy.regional";
const CALENDAR: &str = "official.calendar";

fn install(catalog: &mut Catalog, class: &str, packages: &[&str]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../official plugins");
    for name in packages {
        let path = root.join(format!("{class}/packages/{name}.wgss-plugin"));
        catalog.install(&fs::read(path).unwrap()).unwrap();
    }
}

fn selection(catalog: &Catalog) -> (Profile, Versions) {
    let mut versions = Versions::new();
    let mut update_order = vec![];
    for m in catalog.list() {
        let id = m["id"].as_str().unwrap().to_string();
        if m["updates"] == true {
            update_order.push(id.clone());
        }
        versions.insert(id, m["version"].as_str().unwrap().into());
    }
    let profile = Profile {
        config: versions.keys().map(|id| (id.clone(), json!({}))).collect(),
        providers: Default::default(),
        update_order,
        seed: 42,
        max_queue: 256,
        max_payload: 4096,
        max_work: 1024,
    };
    (profile, versions)
}

fn msg(module: &str, name: &str, payload: Value) -> Message {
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

fn denied(outcome: Outcome, reason: &str) {
    match outcome {
        Outcome::Rejected(d) => assert_eq!(d.reason, reason),
        other => panic!("expected rejection, got {other:?}"),
    }
}

fn report(rt: &mut Runtime, id: &str) -> Value {
    applied(rt.panel_call(id, None).unwrap())
}

fn change(rt: &mut Runtime, choice: u32) {
    applied(rt.panel_call(PEOPLE, Some(choice)).unwrap());
}

fn restore(catalog: &Catalog, rt: &mut Runtime) -> Runtime {
    let save = serde_json::to_vec(&rt.snapshot().unwrap()).unwrap();
    catalog
        .restore(serde_json::from_slice(&save).unwrap())
        .unwrap()
}

#[test]
fn standalone_people_schedule_one_change_and_restore_before_delivery() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    install(&mut catalog, "modes", &["people"]);
    let (profile, versions) = selection(&catalog);
    let mut rt = catalog.create(profile, &versions).unwrap();
    assert_eq!(rt.mode_id(), None);
    change(&mut rt, 2);
    assert_eq!(report(&mut rt, PEOPLE)["pending"], 1);
    denied(rt.panel_call(PEOPLE, Some(3)).unwrap(), "pending_change");
    let mut replay = restore(&catalog, &mut rt);
    for session in [&mut rt, &mut replay] {
        session.step().unwrap();
        let state = report(session, PEOPLE);
        assert_eq!(state["person"], 2);
        assert_eq!(state["pending"], 0);
        denied(
            session.panel_call(PEOPLE, Some(4)).unwrap(),
            "invalid_change",
        );
    }
    assert_eq!(rt.snapshot().unwrap(), replay.snapshot().unwrap());
}

#[test]
fn strategy_controls_only_its_configured_country() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    install(
        &mut catalog,
        "atlas/v4",
        &["islands", "islands-opening", "world"],
    );
    install(&mut catalog, "modes", &["strategy", "people"]);
    let (mut profile, versions) = selection(&catalog);
    profile
        .config
        .insert(STRATEGY.into(), json!({"country":"unknown"}));
    assert!(catalog.create(profile.clone(), &versions).is_err());
    profile
        .config
        .insert(STRATEGY.into(), json!({"country":"dusk"}));
    let mut rt = catalog.create(profile, &versions).unwrap();
    assert_eq!(rt.mode_id(), Some(STRATEGY));
    assert_eq!(report(&mut rt, STRATEGY)["country"], "dusk");
    let before = rt.snapshot().unwrap();
    let to = |owner: &str| msg(WORLD, "transfer", json!({"region":"Reef","owner":owner}));
    denied(
        rt.panel_call(PEOPLE, Some(3)).unwrap(),
        "command_not_authorized",
    );
    denied(rt.dispatch(to("aurora")), "foreign_country");
    assert_eq!(rt.snapshot().unwrap(), before);
    applied(rt.dispatch(to("dusk")));
    assert_eq!(report(&mut rt, STRATEGY)["won"], 0);
    let mut replay = restore(&catalog, &mut rt);
    replay.step().unwrap();
    assert_eq!(report(&mut replay, STRATEGY)["won"], 1);

    // Explicit service selection cannot enable two concurrent mode plugins.
    install(&mut catalog, "modes", &["leader"]);
    let (mut profile, versions) = selection(&catalog);
    profile
        .providers
        .insert("game.mode".into(), STRATEGY.into());
    assert!(catalog.create(profile, &versions).is_err());
}

#[test]
fn leader_authority_changes_with_the_committed_office_and_survives_restore() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    install(
        &mut catalog,
        "atlas/v4",
        &["earth", "opening", "world", "calendar", "population"],
    );
    install(&mut catalog, "economy/v4", &["atlas-economy"]);
    install(&mut catalog, "modes", &["leader"]);
    let (profile, versions) = selection(&catalog);
    assert!(catalog.create(profile, &versions).is_err()); // missing people
    install(&mut catalog, "modes", &["people"]);
    let (profile, versions) = selection(&catalog);
    let mut rt = catalog.create(profile, &versions).unwrap();
    assert_eq!(rt.mode_id(), Some(LEADER));
    let tax =
        |country: &str, rate: u32| msg(ECONOMY, "tax", json!({"country":country,"rate":rate}));
    let home = "country_01";
    assert_eq!(report(&mut rt, LEADER)["country"], home);
    denied(
        rt.dispatch_ai(msg(PEOPLE, "office", json!({"amount":3}))),
        "command_not_authorized",
    );
    change(&mut rt, 2);
    rt.step().unwrap();
    assert_eq!(report(&mut rt, LEADER)["person"], 2);
    change(&mut rt, 3);
    denied(rt.dispatch(tax(home, 20)), "not_in_office");
    rt.step().unwrap();
    assert_eq!(report(&mut rt, PEOPLE)["in_office"], 1);
    applied(rt.dispatch(tax(home, 20)));
    applied(rt.dispatch_ai(tax(home, 25)));
    denied(rt.dispatch(tax("country_29", 20)), "foreign_country");
    denied(rt.dispatch(tax(home, 51)), "invalid_rate");
    denied(
        rt.dispatch(msg(
            WORLD,
            "transfer",
            json!({"region":"Beijing","owner":home}),
        )),
        "command_not_authorized",
    );
    change(&mut rt, 4);
    let mut replay = restore(&catalog, &mut rt);
    for session in [&mut rt, &mut replay] {
        session.step().unwrap();
        assert_eq!(report(session, LEADER)["in_office"], 0);
        assert_eq!(report(session, PEOPLE)["in_office"], 0);
        let before = session.snapshot().unwrap();
        denied(session.dispatch(tax(home, 10)), "not_in_office");
        denied(session.dispatch_ai(tax(home, 10)), "not_in_office");
        assert_eq!(session.snapshot().unwrap(), before);
        session.step().unwrap();
        assert_eq!(report(session, CALENDAR)["ticks"], 4);
        change(session, 3);
        session.step().unwrap();
        assert_eq!(report(session, LEADER)["won"], 1);
        applied(session.dispatch(tax(home, 10)));
    }
    assert_eq!(rt.snapshot().unwrap(), replay.snapshot().unwrap());
}

#[test]
fn standalone_ui_controller_works_without_a_simulation() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    install(&mut catalog, "interfaces", &["plain", "map"]);
    let send = |event: &str, clicks: u32| {
        catalog
            .ui_event(
                "test.ui.plain",
                "1.0.0",
                json!({"event":event,"state":{"clicks":clicks}}),
            )
            .unwrap()
    };
    assert_eq!(send("mount", 5), json!({"state":{"clicks":0}}));
    assert_eq!(send("click", 0), json!({"state":{"clicks":1}}));
    assert_eq!(send("click", 5), json!({"state":{"clicks":6}}));
    assert!(
        catalog
            .ui_event(
                "official.view.map",
                "1.0.0",
                json!({"event":"click","state":{}})
            )
            .is_err()
    );
}

#[test]
fn mixed_adjacency_fails_before_the_first_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    install(
        &mut catalog,
        "atlas/v4",
        &["islands", "earth", "opening", "world"],
    );
    let (mut profile, versions) = selection(&catalog);
    for service in ["map.geography", "map.links", "map.geometry", "map.metadata"] {
        profile
            .providers
            .insert(service.into(), "official.map.earth".into());
    }
    let mut rt = catalog.create(profile.clone(), &versions).unwrap();
    let report = report(&mut rt, WORLD);
    assert_eq!(
        report["district_ids"].as_array().unwrap().len(),
        report["owners"].as_array().unwrap().len()
    );
    assert!(report["country_ids"].as_array().unwrap().len() > 1);
    let expected = applied(rt.query(msg(WORLD, "neighbors", json!("Kola"))));
    profile
        .providers
        .insert("map.links".into(), "test.map.islands".into());
    let error = catalog
        .create(profile, &versions)
        .err()
        .unwrap()
        .to_string();
    assert!(
        error.contains("incompatible geography and links"),
        "{error}"
    );
    assert_eq!(
        expected,
        applied(restore(&catalog, &mut rt).query(msg(WORLD, "neighbors", json!("Kola"))))
    );
}

#[test]
fn reinstall_preserves_damaged_file_and_refuses_stale_repair() {
    let dir = tempfile::tempdir().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../official plugins/interfaces/packages/plain.wgss-plugin");
    let bytes = fs::read(path).unwrap();
    let mut c = Catalog::open_lenient(dir.path(), vec![]).unwrap();
    c.install(&bytes).unwrap();
    let archive = fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&archive, b"broken").unwrap();
    let mut c = Catalog::open_lenient(dir.path(), vec![]).unwrap();
    assert!(c.list().is_empty());
    fs::write(&archive, &bytes).unwrap();
    assert!(c.install(&bytes).is_err());
    assert_eq!(fs::read(&archive).unwrap(), bytes);
    fs::write(&archive, b"broken").unwrap();
    let mut c = Catalog::open_lenient(dir.path(), vec![]).unwrap();
    c.install(&bytes).unwrap();
    assert_eq!(Catalog::open(dir.path(), vec![]).unwrap().list().len(), 1);
    let backup = fs::read_dir(dir.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_dir())
        .unwrap();
    assert_eq!(
        fs::read(backup.join(archive.file_name().unwrap())).unwrap(),
        b"broken"
    );
}

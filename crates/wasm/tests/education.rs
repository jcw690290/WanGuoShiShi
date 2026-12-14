use serde_json::json;
use wgss_kernel_api::{Message, Outcome, Profile};
use wgss_wasm::{Catalog, Versions};

#[test]
#[ignore = "requires the seven SDK packages built in the integration job"]
fn independent_panels_match_headless_and_restore() {
    let temp = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(temp.path(), vec![]).unwrap();
    let mut log: serde_json::Value =
        serde_json::from_str(include_str!("../../../sdk/world/log.json")).unwrap();
    let mut profile: Profile = serde_json::from_value(log["profile"].take()).unwrap();
    let mut versions: Versions = serde_json::from_value(log["versions"].take()).unwrap();
    for name in [
        "world-a",
        "world-b",
        "world-c",
        "world-production",
        "world-warehouse",
        "education",
        "scholarship",
    ] {
        let path = format!(
            "{}/../../sdk/dist/{name}.wgss-plugin",
            env!("CARGO_MANIFEST_DIR")
        );
        catalog.install(&std::fs::read(path).unwrap()).unwrap();
    }
    let school = "school.education";
    let grants = "school.scholarship";
    for id in [school, grants] {
        versions.insert(id.into(), "1.0.0".into());
        profile.config.insert(id.into(), json!({}));
    }
    profile.update_order.push(school.into());
    let mut ui = catalog.create(profile.clone(), &versions).unwrap();
    let mut ai = catalog.create(profile.clone(), &versions).unwrap();
    assert_eq!(ui.panels().len(), 2);
    assert!(ui.panel_call("world.a", None).is_err());
    assert!(ui.panel_call(grants, Some(1)).is_err());
    let produce: Message = serde_json::from_value(log["frames"][0][0].take()).unwrap();
    for rt in [&mut ui, &mut ai] {
        assert!(matches!(rt.dispatch(produce.clone()), Outcome::Applied(_)));
    }
    for amount in [20, 99] {
        let outcome = ui.panel_call(school, Some(amount)).unwrap();
        assert_eq!(
            outcome,
            ai.dispatch(Message {
                module_id: school.into(),
                name: "fund".into(),
                schema: 1,
                payload: json!({"amount":amount})
            })
        );
        assert_eq!(matches!(outcome, Outcome::Rejected(_)), amount == 99);
    }
    for day in 1..=31 {
        ui.step().unwrap();
        ai.step().unwrap();
        if day == 30 {
            ui = catalog.restore(ui.snapshot().unwrap()).unwrap();
            assert_eq!(
                ui.panel_call(grants, None).unwrap(),
                Outcome::Applied(json!({"awards":0}))
            );
        }
        assert_eq!(ui.snapshot().unwrap(), ai.snapshot().unwrap());
    }
    assert_eq!(
        ui.panel_call(grants, None).unwrap(),
        Outcome::Applied(json!({"awards":2}))
    );
    versions.remove(grants);
    profile.config.remove(grants);
    let mut core = catalog.create(profile, &versions).unwrap();
    assert_eq!(core.panels().len(), 1);
    assert!(core.panel_call(grants, None).is_err());
}

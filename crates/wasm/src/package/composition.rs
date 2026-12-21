//! Independent of installed packages and guest build tools.
use super::{Package, digest};
use crate::{Catalog, Versions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs};
use wgss_kernel_api::{Message, Outcome, Profile};

fn manifest(id: &str, role: &str) -> Value {
    json!({
        "id":id,"role":role,"name":id,"version":"1.0.0","package_format":3,
        "kernel_api":1,"wasm_abi":1,"profile":"wgss-core32-v1","state_schema":1,
        "requires":[],"commands":[],"queries":[],"publishes":[],"subscribes":[],
        "capabilities":[],"updates":false
    })
}

fn package(spec: Value, files: &[(&str, &[u8])]) -> anyhow::Result<Package> {
    let mut contents: BTreeMap<_, _> = files
        .iter()
        .map(|(path, bytes)| (path.to_string(), bytes.to_vec()))
        .collect();
    contents.insert("manifest.json".into(), serde_json::to_vec(&spec)?);
    Package::from_files(contents)
}

fn selection(ids: &[&str]) -> (Profile, Versions) {
    let profile = Profile {
        providers: BTreeMap::new(),
        config: ids.iter().map(|&id| (id.into(), json!({}))).collect(),
        update_order: vec![],
        seed: 1,
        max_queue: 10,
        max_work: 100,
        max_payload: 4096,
    };
    (
        profile,
        ids.iter().map(|&id| (id.into(), "1.0.0".into())).collect(),
    )
}

#[test]
fn standalone_roles_never_become_simulation_modules() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    let files = [("data/view", &b"{}"[..])];
    for role in ["ui", "presentation", "collection"] {
        let mut spec = manifest(role, role);
        spec["resources"] = json!({"data/view":{"access":"display","sha256":digest(b"{}")}});
        catalog
            .register(package(spec.clone(), &files).unwrap())
            .unwrap();
        assert_eq!(
            catalog
                .display_definition(role, "1.0.0", "data/view")
                .unwrap(),
            b"{}"
        );
        let (profile, versions) = selection(&[role]);
        assert!(catalog.create(profile, &versions).is_err());
        for (key, bad) in [
            ("role", Value::Null),
            ("role", json!("unknown")),
            ("package_format", json!(2)),
            ("requires", json!([{"id":"other","version":"1.0.0"}])),
            ("services", json!({"requires":{"view":1}})),
        ] {
            let mut broken = spec.clone();
            broken[key] = bad;
            assert!(package(broken, &files).is_err(), "{key}");
        }
        spec["resources"]["data/view"]["access"] = json!("simulation");
        assert!(package(spec, &files).is_err());
    }
}

fn provider(id: &str, data: &[u8]) -> Value {
    let mut spec = manifest(id, "data");
    spec["services"] = json!({"provides":{"sample":1,"graphic":1}});
    spec["exports"] = json!({"sample":"data/number","graphic":"assets/picture"});
    spec["resources"] = json!({
        "data/number":{"access":"simulation","sha256":digest(data)},
        "assets/picture":{"access":"display","sha256":digest(data)}
    });
    spec
}

#[test]
fn resource_bindings_select_the_locked_provider_and_enforce_access() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
    for (id, data) in [("a", b"1"), ("b", b"2")] {
        let files = [("data/number", &data[..]), ("assets/picture", &data[..])];
        let mut spec = provider(id, data);
        catalog
            .register(package(spec.clone(), &files).unwrap())
            .unwrap();
        spec["resources"]["data/number"]["access"] = json!("private");
        assert!(package(spec, &files).is_err());
        let mut bad = provider(id, data);
        bad["exports"]["undeclared"] = json!("data/number");
        assert!(package(bad, &files).is_err());
    }
    let mut reader = manifest("reader", "simulation");
    reader["entry"] = json!("plugin.wasm");
    reader["reads"] = json!({"input":{"service":"sample","on":["init"]}});
    let files = [("plugin.wasm", &b""[..])];
    assert!(package(reader.clone(), &files).is_err());
    reader["services"] = json!({"requires":{"sample":1,"graphic":1}});
    let consumer = package(reader.clone(), &files).unwrap();
    reader["reads"]["input"]["service"] = json!("graphic");
    let forbidden = package(reader.clone(), &files).unwrap();
    reader["reads"]["input"]["path"] = json!("data/number");
    assert!(package(reader, &files).is_err());
    let (mut profile, versions) = selection(&["a", "b"]);
    assert!(catalog.create(profile.clone(), &versions).is_err());
    for (id, n) in [("a", 1), ("b", 2)] {
        profile.providers = [("sample".into(), id.into()), ("graphic".into(), id.into())].into();
        let mut rt = catalog.create(profile.clone(), &versions).unwrap();
        let save = rt.snapshot().unwrap();
        let reads = catalog
            .bind_resources(&consumer, &versions, save.services.as_ref())
            .unwrap();
        assert_eq!(reads["init"]["input"], n);
        assert!(
            catalog
                .bind_resources(&forbidden, &versions, save.services.as_ref())
                .is_err()
        );
        assert_eq!(
            rt.display_export("graphic").unwrap(),
            n.to_string().as_bytes()
        );
        assert!(rt.display_export("sample").is_err());
        assert_eq!(
            catalog.restore(save.clone()).unwrap().snapshot().unwrap(),
            save
        );
        let mut changed = save;
        changed
            .profile
            .providers
            .insert("sample".into(), if n == 1 { "b" } else { "a" }.into());
        assert!(catalog.restore(changed).is_err());
    }
}

// A test guest whose init/command writes are valid. Return a customizable answer
// to queries so a malformed authorization result can be exercised end to end.
fn guest(answer: Value) -> Vec<u8> {
    let write = r#"{"status":"applied","next_state":0,"result":null,"events":[],"notes":[]}"#;
    let validate = r#"{"status":"applied","result":null}"#;
    let query = json!({"status":"applied","result":answer}).to_string();
    let mut wat = String::from(
        r#"(module
        (memory (export "memory") 1 1)
        (global $ptr (mut i32) (i32.const 0))
        (global $len (mut i32) (i32.const 0))
        (func (export "wgss_alloc") (param i32) (result i32) i32.const 2048)
        (func (export "wgss_response_ptr") (result i32) global.get $ptr)
        (func (export "wgss_response_len") (result i32) global.get $len)"#,
    );
    for (pos, reply) in [(0, write), (256, validate), (512, &query)] {
        wat += &format!(
            "(data (i32.const {pos}) {})",
            json!(reply).to_string().replace("\\\"", "\\22")
        );
    }
    wat += &format!(
        r#"
        (func (export "wgss_call") (param $p i32) (param $n i32) (result i32)
          (global.set $len (i32.const {}))
          (loop
            (if (i64.eq (i64.load (local.get $p)) (i64.const {}))
                (then (global.set $ptr (i32.const 256)) (global.set $len (i32.const {}))))
            (if (i64.eq (i64.load (local.get $p)) (i64.const {}))
                (then (global.set $ptr (i32.const 512)) (global.set $len (i32.const {}))))
            (local.set $p (i32.add (local.get $p) (i32.const 1)))
            (br_if 0 (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))
          i32.const 0))"#,
        write.len(),
        i64::from_le_bytes(*b"\"op\":\"va"),
        validate.len(),
        i64::from_le_bytes(*b"\"op\":\"qu"),
        query.len()
    );
    wat::parse_str(wat).unwrap()
}

#[test]
fn mode_requires_its_contract_and_explicit_boolean_approval() {
    let mut mode = manifest("policy", "mode");
    mode["entry"] = json!("plugin.wasm");
    mode["services"] = json!({"provides":{"game.mode":1}});
    mode["queries"] = json!([{"name":"report","schema":1},{"name":"authorize","schema":1}]);
    mode["commands"] = json!([{"name":"select","schema":1}]);
    for (key, bad) in [
        ("role", json!("simulation")),
        ("queries", json!([{"name":"report","schema":1}])),
        ("services", json!({"provides":{"game.mode":2}})),
    ] {
        let mut broken = mode.clone();
        broken[key] = bad;
        assert!(package(broken, &[("plugin.wasm", b"")]).is_err());
    }
    for (reply, allowed) in [
        (json!({"allow":true}), true),
        (json!({"allow":false}), false),
        (json!({"allow":"true"}), false),
        (json!({"allow":true,"extra":1}), false),
        (json!({}), false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut catalog = Catalog::open(dir.path(), vec![]).unwrap();
        catalog
            .register(package(mode.clone(), &[("plugin.wasm", &guest(reply))]).unwrap())
            .unwrap();
        let (profile, versions) = selection(&["policy"]);
        let mut rt = catalog.create(profile, &versions).unwrap();
        let before = rt.snapshot().unwrap();
        let result = rt.dispatch(Message {
            module_id: "policy".into(),
            name: "select".into(),
            schema: 1,
            payload: json!({}),
        });
        if allowed {
            assert!(matches!(result, Outcome::Applied(_)));
            assert_eq!(rt.usage().peak_callbacks, 3); // authorize + command + validate_state
        } else {
            assert!(matches!(result, Outcome::Rejected(_)));
            assert_eq!(rt.snapshot().unwrap(), before);
        }
    }
}

#[test]
fn lenient_scan_reports_damaged_files_without_weakening_selection() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("bad.wgss-plugin"), b"bad").unwrap();
    assert!(Catalog::open(dir.path(), vec![]).is_err());
    let mut catalog = Catalog::open_lenient(dir.path(), vec![]).unwrap();
    assert!(catalog.warnings()[0].contains("bad.wgss-plugin"));
    let (profile, versions) = selection(&["missing"]);
    assert!(catalog.create(profile, &versions).is_err());
    assert!(catalog.remove("missing", "1.0.0").is_err());
}

#[test]
fn command_identity_uses_mode_dependencies_or_explicit_routes() {
    let mut mode = manifest("policy", "mode");
    mode["entry"] = json!("plugin.wasm");
    mode["services"] = json!({"provides":{"game.mode":1},"optional":{"taxes":1}});
    mode["queries"] = json!([{"name":"report","schema":1},{"name":"authorize","schema":1}]);
    let mut target = manifest("ledger", "simulation");
    target["entry"] = json!("plugin.wasm");
    target["services"] = json!({"provides":{"accounting":1,"taxes":1}});
    target["commands"] = json!([{"name":"set","schema":1}]);
    let code = guest(json!({"allow":true}));
    let files = [("plugin.wasm", code.as_slice())];
    let (profile, versions) = selection(&["policy", "ledger"]);
    let create = |mode: Value, target: Value| {
        let dir = tempfile::tempdir().unwrap();
        let mut c = Catalog::open(dir.path(), vec![]).unwrap();
        c.register(package(mode, &files).unwrap()).unwrap();
        c.register(package(target, &files).unwrap()).unwrap();
        c.create(profile.clone(), &versions)
    };
    let mut rt = create(mode.clone(), target.clone()).unwrap();
    assert_eq!(rt.routes["ledger"]["set"], ("taxes".into(), 1));
    assert!(rt.panels().is_empty());
    assert!(matches!(
        rt.ui_report("policy").unwrap(),
        Outcome::Applied(_)
    ));
    assert!(rt.ui_report("ledger").is_err());
    mode["services"]["optional"]["accounting"] = json!(1);
    assert!(create(mode.clone(), target.clone()).is_err());
    target["command_services"] = json!({"set":"taxes"});
    target["capabilities"] = json!(["ui_report"]);
    target["queries"] = json!([{"name":"report","schema":1}]);
    let mut rt = create(mode, target.clone()).unwrap();
    assert_eq!(rt.routes["ledger"]["set"], ("taxes".into(), 1));
    assert!(matches!(
        rt.ui_report("ledger").unwrap(),
        Outcome::Applied(_)
    ));
    target["command_services"] = json!({"set":"absent"});
    assert!(package(target, &files).is_err());
}

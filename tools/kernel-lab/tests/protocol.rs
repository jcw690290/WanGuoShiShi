use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use wgss_fixture_counter::ID as C;
use wgss_fixture_observer::ID as O;
use wgss_kernel::Session;
use wgss_kernel_api::*;
use wgss_kernel_lab::*;

#[test]
fn repeat_reorder_and_isolate() {
    let mut modules = available();
    modules.reverse();
    let mut a = Session::create(profile(true), modules).unwrap();
    let mut b = create(profile(true)).unwrap();
    let mut solo = create(profile(false)).unwrap();
    for n in 1..=20 {
        for s in [&mut a, &mut b, &mut solo] {
            for amount in [n, -1] {
                assert!(matches!(s.dispatch(add(amount)), Outcome::Applied(_)))
            }
            s.step().unwrap();
        }
        let snap = a.snapshot().unwrap();
        assert_eq!(snap, b.snapshot().unwrap());
        assert_eq!(
            snap.random.streams[C],
            solo.snapshot().unwrap().random.streams[C]
        );
        assert_ne!(snap.random.streams[C], snap.random.streams[O]);
        if n == 5 {
            b = Session::restore(snap, available()).unwrap()
        }
    }
    let data = read(&mut a, O, "summary");
    assert_eq!(data["changes"][1], json!({"seq":"2","step":"1","value":0}));
}

#[test]
fn invalid_restore_preserves_live_session() {
    let mut a = create(profile(true)).unwrap();
    a.dispatch(add(8));
    let original = a.snapshot().unwrap();
    let mut slot = Some(a);
    let encoded = json!(original);
    for (path, value) in [
        ("/format_version", json!(2)),
        ("/kernel_api", json!(2)),
        ("/random/version", json!(2)),
        ("/modules/fixture.counter/version", json!("wrong")),
        ("/modules/fixture.counter/state_schema", json!(0)),
        ("/modules/fixture.counter/state", json!({})),
        ("/random/streams", json!({})),
        ("/pending_events/0/seq", json!(2)),
        ("/pending_events/0/message/module_id", json!("unknown")),
        ("/pending_events/0/message/schema", json!(3)),
        ("/pending_events/0/message/payload", json!({})),
        ("/next_event_seq", json!(0)),
        ("/profile/update_order", json!([])),
        ("/profile/config/fixture.counter", json!(true)),
    ] {
        let mut v = encoded.clone();
        *v.pointer_mut(path).unwrap() = value;
        assert!(
            load(&mut slot, serde_json::from_value(v).unwrap()).is_err(),
            "{path}"
        );
        assert_eq!(slot.as_mut().unwrap().snapshot().unwrap(), original)
    }
    assert!(Session::restore(original.clone(), vec![]).is_err());
    let mut unknown = original.clone();
    unknown
        .modules
        .insert("missing".into(), original.modules[C].clone());
    unknown.profile.config.insert("missing".into(), json!({}));
    unknown.random.streams.insert("missing".into(), 1);
    assert!(load(&mut slot, unknown).is_err());
    assert_eq!(slot.unwrap().snapshot().unwrap(), original)
}
#[test]
fn envelope_and_limits() {
    let mut p = profile(true);
    p.max_queue = 1;
    let mut a = create(p).unwrap();
    a.dispatch(add(1));
    let before = a.snapshot().unwrap();
    for m in [
        Message {
            schema: 2,
            ..add(1)
        },
        message("bad", "add", json!({})),
        message(C, "wrong", json!({})),
        message(C, "add", json!("a".repeat(5000))),
    ] {
        assert!(matches!(a.dispatch(m), Outcome::Rejected(_)));
        assert_eq!(before, a.snapshot().unwrap());
    }
    assert!(matches!(a.dispatch(add(2)), Outcome::Fault(_)));
    assert!(a.snapshot().is_err());
    let mut p = profile(true);
    p.max_work = 2;
    let mut a = create(p).unwrap();
    a.dispatch(add(1));
    assert_eq!(a.step().unwrap_err().reason, "work limit");
    assert_eq!(a.completed(), 0);
}
type Log = Arc<Mutex<Vec<String>>>;
struct Probe(Manifest, Log, bool);
impl Module for Probe {
    fn manifest(&self) -> Manifest {
        self.0.clone()
    }
    fn init(&mut self, _: &Value, c: &mut dyn Context) -> Result<(), String> {
        if self.2 {
            return Err("init failure".into());
        }
        self.1.lock().unwrap().push(format!("+{}", self.0.id));
        if self.0.id == "b" || self.0.services.provides.contains_key("inventory") {
            c.publish("ping", 1, json!({}))?
        }
        Ok(())
    }
    fn command(&mut self, msg: &Message, c: &mut dyn Context) -> Call {
        match msg.name.as_str() {
            "reject_after_publish" => {
                c.random();
                c.publish("ping", 1, json!({})).map_err(Failure::Fault)?;
                c.note("discard this note".into());
                Err(Failure::Rejected("probe rejection".into()))
            }
            "draw" => Ok(json!(c.random())),
            _ => Err(Failure::Fault("unexpected probe command".into())),
        }
    }
    fn validate_event(&self, _: &Message) -> Result<(), String> {
        Ok(())
    }
    fn on_event(&mut self, event: &Event, c: &mut dyn Context) -> Result<(), String> {
        let mut entry = format!("{}@{}", self.0.id, c.step());
        if !self.0.services.subscribes.is_empty() {
            entry.push_str(&format!(":{}", event.message.module_id));
        }
        self.1.lock().unwrap().push(entry);
        c.random();
        Ok(())
    }
    fn on_step(&mut self, _: &mut dyn Context) -> Result<(), String> {
        self.1.lock().unwrap().push(self.0.id.clone());
        Ok(())
    }
    fn stop(&mut self) {
        self.1.lock().unwrap().push(format!("-{}", self.0.id))
    }
    fn export(&self) -> Result<Value, String> {
        Ok(json!({}))
    }
    fn restore(&mut self, _: Value) -> Result<(), String> {
        Ok(())
    }
}
fn pair() -> (Profile, Manifest, Manifest) {
    let mut p = profile(false);
    p.config = [("a".into(), json!({})), ("b".into(), json!({}))].into();
    p.update_order = vec!["a".into(), "b".into()];
    let b = Manifest {
        id: "b".into(),
        version: "1".into(),
        kernel_api: API,
        state_schema: 1,
        services: Services::default(),
        requires: vec![],
        commands: vec![],
        queries: vec![],
        publishes: vec![("ping".into(), 1)],
        subscribes: vec![("b".into(), "ping".into(), 1)],
        updates: true,
    };
    let a = Manifest {
        id: "a".into(),
        requires: vec![("b".into(), "1".into())],
        publishes: vec![],
        ..b.clone()
    };
    (p, a, b)
}
fn probes(a: Manifest, b: Manifest, l: &Log, fail: bool) -> Modules {
    vec![
        Box::new(Probe(b, l.clone(), false)),
        Box::new(Probe(a, l.clone(), fail)),
    ]
}
#[test]
fn lifecycle_and_stable_subscribers() {
    let (p, a, b) = pair();
    let log = Log::default();
    assert!(Session::create(p.clone(), probes(a.clone(), b.clone(), &log, true)).is_err());
    assert_eq!(*log.lock().unwrap(), ["+b", "-b"]);
    log.lock().unwrap().clear();
    let mut s = Session::create(p, probes(a.clone(), b.clone(), &log, false)).unwrap();
    s.step().unwrap();
    let snap = s.snapshot().unwrap();
    drop(s);
    assert_eq!(
        *log.lock().unwrap(),
        ["+b", "+a", "a@1", "b@1", "a", "b", "-a", "-b"]
    );
    let mut restored = Session::restore(snap.clone(), probes(a, b, &log, false)).unwrap();
    assert_eq!(restored.snapshot().unwrap(), snap);
}
#[test]
fn rejection_preserves_pending_events_sequence_and_randomness() {
    let (p, a, mut b) = pair();
    b.commands = vec![("reject_after_publish".into(), 1), ("draw".into(), 1)];
    let tail = Log::default();
    let control_log = Log::default();
    let mut rejected =
        Session::create(p.clone(), probes(a.clone(), b.clone(), &tail, false)).unwrap();
    let mut control =
        Session::create(p, probes(a.clone(), b.clone(), &control_log, false)).unwrap();
    let before = rejected.snapshot().unwrap();
    assert_eq!(before.pending_events.len(), 1);
    assert_eq!(before.pending_events[0].seq, 1);
    assert_eq!(before.next_event_seq, 2);
    assert_eq!(control.snapshot().unwrap(), before);

    assert!(matches!(
        rejected.dispatch(message("b", "reject_after_publish", json!({}))),
        Outcome::Rejected(d) if d.reason == "probe rejection"
    ));
    let after = rejected.snapshot().unwrap();
    assert_eq!(after, before);
    assert!(rejected.notes().is_empty());

    let restored_log = Log::default();
    let mut restored = Session::restore(after, probes(a, b, &restored_log, false)).unwrap();
    restored_log.lock().unwrap().clear();
    for session in [&mut rejected, &mut restored, &mut control] {
        session.step().unwrap();
    }
    assert_eq!(*restored_log.lock().unwrap(), ["a@1", "b@1", "a", "b"]);
    let draw = message("b", "draw", json!({}));
    let expected = control.dispatch(draw.clone());
    assert!(matches!(expected, Outcome::Applied(_)));
    assert_eq!(restored.dispatch(draw.clone()), expected);
    assert_eq!(rejected.dispatch(draw), expected);
    assert_eq!(restored.snapshot().unwrap(), control.snapshot().unwrap());
}
#[test]
fn assembly_errors() {
    let (p, a, b) = pair();
    let check = |p, a, b, code| {
        let err = Session::create(p, probes(a, b, &Log::default(), false))
            .err()
            .unwrap();
        assert_eq!(err.code, code);
        assert!(!err.module_id.is_empty())
    };
    check(p.clone(), a.clone(), a.clone(), "duplicate");
    check(
        p.clone(),
        a.clone(),
        Manifest {
            requires: vec![("a".into(), "1".into())],
            ..b.clone()
        },
        "cycle",
    );
    check(
        p.clone(),
        a.clone(),
        Manifest {
            version: "2".into(),
            ..b.clone()
        },
        "dependency",
    );
    check(
        p.clone(),
        Manifest {
            requires: vec![("missing".into(), "1".into())],
            ..a.clone()
        },
        b.clone(),
        "dependency",
    );
    check(
        p.clone(),
        Manifest {
            kernel_api: 2,
            ..a.clone()
        },
        b.clone(),
        "manifest",
    );
    check(
        p.clone(),
        Manifest {
            subscribes: vec![("b".into(), "ping".into(), 2)],
            ..a.clone()
        },
        b.clone(),
        "subscription",
    );
    check(
        p.clone(),
        Manifest {
            commands: vec![("x".into(), 1), ("x".into(), 1)],
            ..a.clone()
        },
        b.clone(),
        "declaration",
    );
    for ids in [vec!["a"], vec!["a", "a"], vec!["a", "b", "z"]] {
        check(
            Profile {
                update_order: ids.into_iter().map(String::from).collect(),
                ..p.clone()
            },
            a.clone(),
            b.clone(),
            "update_order",
        )
    }
}

fn inventory() -> (Profile, Manifest, Manifest, Manifest) {
    let (mut p, mut c, mut a) = pair();
    p.update_order.clear();
    a.updates = false;
    a.id = "stock.a".into();
    a.subscribes.clear();
    a.services.provides.insert("inventory".into(), 1);
    let b = Manifest {
        id: "stock.b".into(),
        version: "2".into(),
        ..a.clone()
    };
    c.updates = false;
    c.id = "consumer".into();
    c.requires.clear();
    c.subscribes.clear();
    c.services.requires.insert("inventory".into(), 1);
    c.services.optional.insert("stats".into(), 1);
    c.services.subscribes.push(ServiceSubscription {
        service: "inventory".into(),
        name: "ping".into(),
        schema: 1,
    });
    p.config = [&a, &b, &c].map(|m| (m.id.clone(), json!({}))).into();
    (p, a, b, c)
}

#[test]
fn provider_choice_locks_order_and_routes_only_the_selected_source() {
    let (mut p, a, b, c) = inventory();
    let make = |l: &Log| -> Modules {
        [&a, &b, &c]
            .into_iter()
            .map(|m| Box::new(Probe(m.clone(), l.clone(), false)) as Box<dyn Module>)
            .collect()
    };
    for provider in [&a, &b] {
        p.providers.insert("inventory".into(), provider.id.clone());
        let mut session = Session::create(p.clone(), make(&Log::default())).unwrap();
        let snapshot = session.snapshot().unwrap();
        assert_eq!(snapshot.format_version, 2);
        let lock = snapshot.services.as_ref().unwrap();
        assert_eq!(lock.bindings["inventory"].provider, provider.id);
        assert_eq!(lock.unavailable["consumer"]["stats"], 1);
        assert_eq!(lock.init_order[0], provider.id);
        assert_eq!(snapshot.pending_events.len(), 2);
        let log = Log::default();
        let mut reordered = make(&log);
        reordered.reverse();
        let mut restored =
            Session::restore(serde_json::from_value(json!(snapshot)).unwrap(), reordered).unwrap();
        log.lock().unwrap().clear();
        for _ in 0..2 {
            restored.step().unwrap();
            session.step().unwrap();
            assert_eq!(restored.snapshot().unwrap(), session.snapshot().unwrap());
        }
        assert_eq!(
            *log.lock().unwrap(),
            [format!("consumer@1:{}", provider.id)]
        );
        for (path, value) in [
            ("/services/bindings/inventory/version", json!(2)),
            ("/services/unavailable", json!({})),
            ("/services/init_order", json!([])),
            (
                "/profile/providers/inventory",
                json!(if provider.id == a.id { &b.id } else { &a.id }),
            ),
        ] {
            let mut changed = json!(snapshot);
            *changed.pointer_mut(path).unwrap() = value;
            let log = Log::default();
            let error = Session::restore(serde_json::from_value(changed).unwrap(), make(&log))
                .err()
                .unwrap();
            assert_eq!(error.code, "service_lock");
            assert!(log.lock().unwrap().is_empty(), "failed before init");
        }
        let mut stripped = snapshot;
        stripped.services = None;
        stripped.format_version = 1;
        assert!(Session::restore(stripped, make(&Log::default())).is_err());
    }
}

#[test]
fn service_assembly_errors_and_optional_binding() {
    use wgss_kernel::validate_profile;
    let (mut p, mut a, b, mut c) = inventory();
    let check = |p: &Profile, items: Vec<Manifest>, code: &str, detail: &str| {
        let err = validate_profile(items, p).unwrap_err();
        assert_eq!(err.code, code);
        assert!(err.reason.contains(detail), "{err:?}");
    };
    check(
        &p,
        vec![a.clone(), b.clone(), c.clone()],
        "ambiguous_provider",
        "stock.b",
    );
    p.config.remove(&b.id);
    p.providers.insert("inventory".into(), b.id);
    check(&p, vec![a.clone(), c.clone()], "provider", "inventory");
    p.providers.clear();
    let only_consumer = Profile {
        config: [(c.id.clone(), json!({}))].into(),
        ..p.clone()
    };
    check(
        &only_consumer,
        vec![c.clone()],
        "service_dependency",
        "consumer -> inventory",
    );
    a.services.provides.insert("inventory".into(), 2);
    check(
        &p,
        vec![a.clone(), c.clone()],
        "service_dependency",
        "stock.a provides v2",
    );
    a.services.provides.insert("inventory".into(), 1);
    a.services.conflicts.push(c.id.clone());
    check(&p, vec![a.clone(), c.clone()], "conflict", "consumer");
    a.services.conflicts.clear();
    a.requires.push((c.id.clone(), c.version.clone()));
    check(
        &p,
        vec![a.clone(), c.clone()],
        "cycle",
        "consumer -> stock.a -> consumer",
    );
    a.requires.clear();
    a.services.provides.insert("stats".into(), 1);
    let session = Session::create(
        p.clone(),
        probes(a.clone(), c.clone(), &Log::default(), false),
    )
    .unwrap();
    assert!(session.services().unwrap().unavailable.is_empty());
    c.services.subscribes[0].schema = 2;
    check(
        &p,
        vec![a.clone(), c.clone()],
        "subscription",
        "stock.a.ping v2",
    );
    c.services.optional.insert("inventory".into(), 1);
    check(
        &p,
        vec![a, c],
        "service_declaration",
        "both required and optional",
    );
}

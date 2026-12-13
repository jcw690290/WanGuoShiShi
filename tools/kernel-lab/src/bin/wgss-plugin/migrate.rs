//! Explicit offline conversion for the lab fixture, never an implicit package upgrade.
use super::*;
use anyhow::Context;
use wgss_kernel_lab::checkpoint;
use wgss_wasm::Runtime;
const ID: &str = "world.production";

fn snapshot(runtime: &mut Runtime) -> Result<Snapshot> {
    runtime.snapshot().map_err(|d| anyhow::anyhow!("{d:?}"))
}

pub(super) fn run(catalog: &Catalog, input: &Path, output: &Path) -> Result<Value> {
    let mut old = checkpoint::load(catalog, input).context("migration source")?;
    let mut copy = snapshot(&mut old)?;
    let prev = copy.modules.get(ID).context("missing world.production")?;
    ensure!(
        prev.version == "1.0.0" && prev.state_schema == 1,
        "expected world.production@1.0.0 schema 1"
    );
    let queued = prev.state["state"]
        .as_bool()
        .context("expected boolean production state")?;
    // Obtain the complete target identity from the installed package. Leave the
    // old service lock, RNG streams, other modules and pending suffix untouched.
    let mut versions = old.versions().clone();
    versions.insert(ID.into(), "2.0.0".into());
    let mut target = catalog
        .create(copy.profile.clone(), &versions)
        .context("migration target")?;
    let mut module = snapshot(&mut target)?
        .modules
        .remove(ID)
        .context("missing target")?;
    ensure!(module.state_schema == 2, "expected production schema 2");
    module.state["state"] = json!({"queued":queued});
    copy.modules.insert(ID.into(), module);
    let mut candidate = catalog.restore(copy).context("migration validation")?;
    checkpoint::publish_copy(catalog, &mut candidate, output)?;
    Ok(json!({"module":ID,"version":"2.0.0","step":candidate.completed()}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn install(c: &mut Catalog, name: &str) {
        let path = format!(
            "{}/../../sdk/dist/{name}.wgss-plugin",
            env!("CARGO_MANIFEST_DIR")
        );
        c.install(&fs::read(path).unwrap()).unwrap();
    }
    #[test]
    #[ignore = "requires sdk/build.sh"]
    fn recover_and_upgrade() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut c = Catalog::open(&root.join("plugins"), vec![])?;
        let mut log: Value =
            serde_json::from_str(include_str!("../../../../../sdk/world/log.json"))?;
        let mut p: Profile = serde_json::from_value(log["profile"].take())?;
        let v: Versions = serde_json::from_value(log["versions"].take())?;
        for name in [
            "world-production",
            "world-warehouse",
            "world-a",
            "world-b",
            "world-c",
        ] {
            install(&mut c, name);
        }
        let produce = || message(ID, "produce", json!({}));
        let path = root.join("old.json");
        let out = root.join("new.json");
        let mut live = c.create(p.clone(), &v)?;
        applied(live.dispatch(produce()))?;
        live.step().unwrap();
        applied(live.dispatch(produce()))?;
        let before = snapshot(&mut live)?;
        assert!(!before.pending_events.is_empty());
        assert_eq!(
            before.modules["world.warehouse"].state["state"]["view"]["stock"][0],
            10
        );
        fs::write(&path, serde_json::to_vec(&before)?)?;
        let original = fs::read(&path)?;
        let err = run(&c, &path, &out).unwrap_err();
        assert!(format!("{err:#}").contains("missing package world.production@2.0.0"));
        assert!(!out.exists());
        install(&mut c, "production-v2");
        assert!(run(&c, &path, &path).is_err());
        run(&c, &path, &out)?;
        assert_eq!(fs::read(&path)?, original);
        assert!(run(&c, &out, &root.join("again")).is_err());
        let mut upgraded = checkpoint::load(&c, &out)?;
        for round in 0..4 {
            let mut a = snapshot(&mut live)?;
            let mut b = snapshot(&mut upgraded)?;
            let old = a.modules.remove(ID).unwrap();
            let new = b.modules.remove(ID).unwrap();
            assert_eq!(new.state["state"], json!({"queued":old.state["state"]}));
            assert_eq!(a, b);
            for r in [&mut live, &mut upgraded] {
                if round == 0 {
                    assert!(matches!(r.dispatch(produce()), Outcome::Rejected(_)));
                } else {
                    applied(r.dispatch(produce()))?;
                }
                r.step().unwrap();
            }
        }
        // Corruption of a valid integer would pass structural validation.
        let mut damaged: Value = serde_json::from_slice(&fs::read(&out)?)?;
        damaged["snapshot"]["completed_step"] = json!(999);
        fs::write(&out, serde_json::to_vec(&damaged)?)?;
        assert!(
            checkpoint::load(&c, &out)
                .err()
                .unwrap()
                .to_string()
                .contains("checksum")
        );
        for ptr in [
            "/modules/world.production/state/wasm_sha256",
            "/modules/world.production/state/execution_policy",
        ] {
            let mut bad = json!(before);
            *bad.pointer_mut(ptr).unwrap() = json!("wrong");
            assert!(c.restore(serde_json::from_value(bad)?).is_err());
        }
        let mut invalid = before.clone();
        invalid.pending_events[0].seq += 1;
        assert!(c.restore(invalid).is_err());
        // Two individually valid harvests conflict only after the first delivery.
        let mut duplicate = before.clone();
        let mut event = duplicate.pending_events.last().unwrap().clone();
        assert_eq!(event.message.module_id, ID);
        event.seq = duplicate.next_event_seq;
        duplicate.next_event_seq += 1;
        duplicate.pending_events.push(event);
        let mut failed = c.restore(duplicate)?;
        let diagnostic = failed.step().unwrap_err();
        assert_eq!(diagnostic.module_id, "world.warehouse");
        assert!(
            diagnostic
                .operation
                .starts_with("event.world.production.harvest#")
        );
        assert!(checkpoint::save(&mut failed, &path).is_err());
        assert_eq!(snapshot(&mut checkpoint::load(&c, &path)?)?, before);
        // First receiver and producer have run when the last update hits its limit.
        p.max_work = 3;
        let mut broken = c.create(p, &v)?;
        let safe = snapshot(&mut broken)?;
        checkpoint::save(&mut broken, &out)?;
        applied(broken.dispatch(produce()))?;
        let fault = broken.step().unwrap_err();
        assert_eq!(fault.module_id, "world.warehouse");
        assert_eq!(fault.operation, "on_step");
        assert!(checkpoint::save(&mut broken, &out).is_err());
        let mut recovered = checkpoint::load(&c, &out)?;
        assert_eq!(snapshot(&mut recovered)?, safe);
        recovered.step().unwrap();
        Ok(())
    }
}

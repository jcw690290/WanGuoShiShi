//! Offline operation log. No game-specific rules and no changes to the step ABI.
use anyhow::{Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use wgss_kernel_api::{Message, Outcome, Profile, Snapshot};
use wgss_wasm::{Catalog, Runtime, Versions};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    format: u32,
    profile: Profile,
    versions: Versions,
    frames: Vec<Vec<Message>>,
    queries: Vec<Message>,
}

fn hash(value: impl Serialize) -> Result<String> {
    let mut v = serde_json::to_value(value)?;
    v.sort_all_objects();
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(&v)?)))
}

fn fingerprint(s: &Snapshot) -> Result<Value> {
    let mut modules = BTreeMap::new();
    for (id, state) in &s.modules {
        let events: Vec<_> = s
            .pending_events
            .iter()
            .filter(|e| &e.message.module_id == id)
            .collect();
        modules.insert(id, hash((state, s.random.streams[id], events))?);
    }
    Ok(
        json!({"step":s.completed_step,"digest":hash(s)?,"modules":modules,"pending":s.pending_events.len()}),
    )
}

fn snapshot(runtime: &mut Runtime) -> Result<Snapshot> {
    runtime.snapshot().map_err(|d| anyhow!("{d:?}"))
}

fn execute(runtime: &mut Runtime, msg: &Message, query: bool) -> Result<Value> {
    let result = if query {
        runtime.query(msg.clone())
    } else {
        runtime.dispatch(msg.clone())
    };
    if let Outcome::Fault(d) = result {
        bail!("{d:?}")
    }
    Ok(json!(result))
}

fn advance(
    catalog: &Catalog,
    runtime: &mut Runtime,
    frame: &[Message],
    queries: &[Message],
    restore: bool,
) -> Result<Value> {
    let outcomes = frame
        .iter()
        .map(|m| execute(runtime, m, false))
        .collect::<Result<Vec<_>>>()?;
    if restore {
        // Checkpoint after accepting inputs but before draining their events.
        let before = snapshot(runtime)?;
        *runtime = catalog.restore(serde_json::from_slice(&serde_json::to_vec(&before)?)?)?;
        ensure!(
            snapshot(runtime)? == before,
            "checkpoint changed at step {}",
            before.completed_step
        );
    }
    runtime.step().map_err(|d| anyhow!("{d:?}"))?;
    let committed = snapshot(runtime)?;
    let views = queries
        .iter()
        .map(|m| execute(runtime, m, true))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        snapshot(runtime)? == committed,
        "query changed state at step {}",
        committed.completed_step
    );
    let mut report = fingerprint(&committed)?;
    report["outcomes"] = json!(outcomes);
    report["views"] = json!(views);
    Ok(report)
}

pub fn run(catalog: &Catalog, path: &str, chunk: usize, restore: bool) -> Result<Value> {
    let log: Log = serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(
        log.format == 1 && chunk > 0,
        "expected log v1 and positive batch size"
    );
    let mut runtime = catalog.create(log.profile.clone(), &log.versions)?;
    let initial = fingerprint(&snapshot(&mut runtime)?)?;
    let mut trace = Vec::new();
    for (index, batch) in log.frames.chunks(chunk).enumerate() {
        if index != 0 {
            // A new batch starts from the previous committed snapshot. A
            // pre-delivery checkpoint below also includes fresh commands.
            runtime = catalog.restore(snapshot(&mut runtime)?)?;
        }
        for frame in batch {
            trace.push(advance(
                catalog,
                &mut runtime,
                frame,
                &log.queries,
                restore,
            )?);
        }
    }
    Ok(json!({"input":log,"initial":initial,"trace":trace}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgss_kernel_lab::{add, create, profile};

    #[test]
    fn hash_ignores_object_key_order_but_keeps_array_order() {
        assert_eq!(
            hash(json!({"z":{"y":1,"a":2}})).unwrap(),
            hash(json!({"z":{"a":2,"y":1}})).unwrap()
        );
        assert_ne!(hash(json!([1, 2])).unwrap(), hash(json!([2, 1])).unwrap());
    }

    #[test]
    fn trace_tracks_random_streams_and_delivery_order() {
        let mut session = create(profile(true)).unwrap();
        for n in [1, 2] {
            assert!(matches!(session.dispatch(add(n)), Outcome::Applied(_)));
        }
        let mut s = session.snapshot().unwrap();
        let original = fingerprint(&s).unwrap();
        let id = "fixture.counter";
        *s.random.streams.get_mut(id).unwrap() ^= 1;
        let changed = fingerprint(&s).unwrap();
        assert_ne!(original["digest"], changed["digest"]);
        assert_ne!(original["modules"][id], changed["modules"][id]);
        assert_eq!(
            original["modules"]["fixture.observer"],
            changed["modules"]["fixture.observer"]
        );
        s.pending_events.reverse();
        let reversed = fingerprint(&s).unwrap();
        assert_ne!(changed["digest"], reversed["digest"]);
        assert_ne!(changed["modules"][id], reversed["modules"][id]);
    }
}

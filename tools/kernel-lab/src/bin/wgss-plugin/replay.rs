//! Offline operation log. No game-specific rules and no changes to the step ABI.
use anyhow::{Result, anyhow, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use wgss_kernel_api::{Message, Outcome, Profile, Snapshot};
use wgss_kernel_lab::canonical_hash as hash;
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

/// Repeat a workload without collecting full snapshots in the timed loop.
pub fn bench(catalog: &Catalog, path: &str, days: usize) -> Result<Value> {
    use std::time::Instant;
    let log: Log = serde_json::from_slice(&std::fs::read(path)?)?;
    ensure!(
        log.format == 1 && !log.frames.is_empty() && (1..=365000).contains(&days),
        "invalid workload"
    );
    let mut rt = catalog.create(log.profile, &log.versions)?;
    let mut timings = Vec::with_capacity(days);
    let mut checkpoints = Vec::new();
    for day in 0..days {
        let t = Instant::now();
        for m in &log.frames[day % log.frames.len()] {
            if let Outcome::Fault(d) | Outcome::Rejected(d) = rt.dispatch(m.clone()) {
                bail!("day {day}: {d:?}")
            }
        }
        rt.step().map_err(|d| anyhow!("{d:?}"))?;
        timings.push(t.elapsed().as_secs_f64());
        if (day + 1) % 365 == 0 || day + 1 == days {
            checkpoints.push(hash(snapshot(&mut rt)?)?);
        }
    }
    let usage = rt.usage();
    let total: f64 = timings.iter().sum();
    timings.sort_by(f64::total_cmp);
    let t = Instant::now();
    let bytes = serde_json::to_vec(&snapshot(&mut rt)?)?;
    let save_ms = t.elapsed().as_secs_f64() * 1000.;
    let t = Instant::now();
    let mut restored = catalog.restore(serde_json::from_slice(&bytes)?)?;
    let load_ms = t.elapsed().as_secs_f64() * 1000.;
    ensure!(
        snapshot(&mut rt)? == snapshot(&mut restored)?,
        "restore mismatch"
    );
    let views = log
        .queries
        .iter()
        .map(|m| execute(&mut restored, m, true))
        .collect::<Result<Vec<_>>>()?;
    Ok(
        json!({"days":days,"days_per_second":days as f64/total,"p95_ms":timings[(days*95).div_ceil(100)-1]*1000.,
        "save_ms":save_ms,"load_ms":load_ms,"bytes":bytes.len(),"usage":usage,"checkpoints":checkpoints,"views":views}),
    )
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

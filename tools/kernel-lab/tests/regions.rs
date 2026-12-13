//! Pass the exact opening slice through the current ABI, budget and file path.
use anyhow::{Result, anyhow, ensure};
use serde_json::{Value, json};
use std::{path::Path, process::Command, time::Instant};
use wgss_kernel_api::Outcome;
use wgss_kernel_lab::{checkpoint, message, profile};
use wgss_wasm::{Catalog, Versions};

#[test]
#[ignore = "requires Node 24 and the SDK region probes"]
fn opening_regions() -> Result<()> {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"));
    let js = Command::new("node")
        .arg(base.join("regions.mjs"))
        .arg("--emit")
        .output()?;
    ensure!(
        js.status.success(),
        "{}",
        String::from_utf8_lossy(&js.stderr)
    );
    let states: Vec<Value> = serde_json::from_slice(&js.stdout)?;
    assert_eq!(states.len(), 17);
    let dir = tempfile::tempdir()?;
    let mut catalog = Catalog::open(&dir.path().join("plugins"), vec![])?;
    let mut p = profile(false);
    p.config.clear();
    p.update_order.clear();
    p.seed = 1913;
    let mut versions = Versions::new();
    for i in 0..states.len() {
        let id = format!("probe.r{i:02}");
        let package = base.join(format!("../../sdk/dist/{id}.wgss-plugin"));
        catalog.install(&std::fs::read(package)?)?;
        p.config.insert(id.clone(), json!({}));
        versions.insert(id, "1.1.0".into());
    }
    let mut snapshot = catalog
        .create(p, &versions)?
        .snapshot()
        .map_err(|d| anyhow!("{d:?}"))?;
    for (module, data) in snapshot.modules.values_mut().zip(states) {
        module.state["state"] = data;
    }
    let mut runtime = catalog.restore(snapshot.clone())?;
    let path = dir.path().join("opening.json");
    let start = Instant::now();
    checkpoint::save(&mut runtime, &path)?;
    let saved = start.elapsed();
    let start = Instant::now();
    let mut loaded = checkpoint::load(&catalog, &path)?;
    let elapsed = start.elapsed();
    assert_eq!(loaded.snapshot().unwrap(), snapshot);
    let mut total = 0;
    for (id, module) in &snapshot.modules {
        let rows = module.state["state"]["rows"].as_array().unwrap();
        let n: u64 = rows.iter().filter_map(|r| r[1].as_u64()).sum();
        total += rows.len();
        assert_eq!(
            loaded.query(message(id, "count", json!({}))),
            Outcome::Applied(json!([rows.len(), n]))
        );
    }
    assert_eq!(total, 660);
    println!(
        "bytes={} save={saved:?} load={elapsed:?} usage={}",
        path.metadata()?.len(),
        json!(loaded.usage())
    );
    // Compare full post-edit snapshots with a host-side oracle. Every dispatch
    // has its own operation budget; a burst is not one shared-budget callback.
    let edits: Vec<_> = snapshot
        .modules
        .iter()
        .map(|(id, module)| {
            let rows = module.state["state"]["rows"].as_array().unwrap();
            (
                id.clone(),
                rows.iter().position(|row| row[1].is_u64()).unwrap(),
            )
        })
        .collect();
    for width in [1, 17] {
        let mut times = Vec::new();
        for round in 0..17 {
            let start = Instant::now();
            for offset in 0..width {
                let (id, index) = &edits[(round + offset) % edits.len()];
                assert_eq!(
                    loaded.dispatch(message(id, "touch", json!(index))),
                    Outcome::Applied(Value::Null)
                );
                let cell =
                    &mut snapshot.modules.get_mut(id).unwrap().state["state"]["rows"][*index][1];
                *cell = json!(cell.as_u64().unwrap() + 1);
            }
            loaded.step().unwrap();
            snapshot.completed_step += 1;
            times.push(start.elapsed());
        }
        times.sort();
        assert_eq!(loaded.snapshot().unwrap(), snapshot);
        checkpoint::save(&mut loaded, &path)?;
        loaded = checkpoint::load(&catalog, &path)?;
        assert_eq!(loaded.snapshot().unwrap(), snapshot);
        println!("width={width} median={:?} max={:?}", times[8], times[16]);
    }
    Ok(())
}

//! Host file format only. Kernel snapshots and guest ABI stay unchanged.
use crate::canonical_hash;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
use wgss_kernel_api::Snapshot;
use wgss_wasm::{Catalog, Runtime};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    checkpoint: u32,
    sha256: String,
    snapshot: Snapshot,
}

fn encode(runtime: &mut Runtime) -> Result<Vec<u8>> {
    let snapshot = runtime
        .snapshot()
        .map_err(|d| anyhow::anyhow!("snapshot: {d:?}"))?;
    Ok(serde_json::to_vec(&File {
        checkpoint: 1,
        sha256: canonical_hash(&snapshot)?,
        snapshot,
    })?)
}

pub fn load(catalog: &Catalog, path: &Path) -> Result<Runtime> {
    let data = fs::read(path).with_context(|| format!("read {}", path.display()))?;
    // Legacy snapshots deny unknown fields. Never retry an invalid envelope as legacy.
    let snapshot = match serde_json::from_slice::<Snapshot>(&data) {
        Ok(s) => s,
        Err(_) => {
            let file: File = serde_json::from_slice(&data).context("decode checkpoint")?;
            ensure!(file.checkpoint == 1, "unsupported checkpoint version");
            ensure!(
                canonical_hash(&file.snapshot)? == file.sha256,
                "checkpoint checksum mismatch"
            );
            file.snapshot
        }
    };
    catalog.restore(snapshot).context("restore checkpoint")
}

fn commit(
    path: &Path,
    replace: bool,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all()?;
    if replace {
        tmp.persist(path)?;
    } else {
        tmp.persist_noclobber(path)?;
    }
    Ok(())
}

pub fn save(runtime: &mut Runtime, path: &Path) -> Result<()> {
    let bytes = encode(runtime)?;
    commit(path, true, |f| f.write_all(&bytes)).with_context(|| format!("save {}", path.display()))
}

/// A migration must already have passed target assembly. Verify the actual
/// serialized bytes in a fresh runtime before publishing a new file.
pub fn publish_copy(catalog: &Catalog, runtime: &mut Runtime, path: &Path) -> Result<()> {
    let bytes = encode(runtime)?;
    let mut copy = serde_json::from_slice::<File>(&bytes)?;
    let mut restored = catalog
        .restore(copy.snapshot)
        .context("validate migrated state")?;
    copy.snapshot = restored.snapshot().map_err(|d| anyhow::anyhow!("{d:?}"))?;
    ensure!(
        canonical_hash(copy.snapshot)? == copy.sha256,
        "migration roundtrip mismatch"
    );
    commit(path, false, |f| f.write_all(&bytes))
        .with_context(|| format!("publish migration {}", path.display()))
}

#[test]
fn interrupted_migration_and_failed_save_preserve_checkpoint() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let original = dir.path().join("session.json");
    let output = dir.path().join("v2.json");
    let catalog = Catalog::open(&dir.path().join("packages"), crate::builtins())?;
    let mut runtime = catalog.create(
        crate::profile(false),
        &[("fixture.counter".into(), "0.1.0".into())].into(),
    )?;
    save(&mut runtime, &original)?;
    let before = fs::read(&original)?;
    for (path, replace) in [(&original, true), (&output, false)] {
        assert!(
            commit(path, replace, |f| {
                f.write_all(b"partial")?;
                Err(std::io::Error::other("disk full"))
            })
            .is_err()
        );
        assert!(!output.exists());
        assert_eq!(fs::read(&original)?, before);
        load(&catalog, &original)?;
    }
    Ok(())
}

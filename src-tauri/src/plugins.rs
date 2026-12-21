//! Player packages and optional release archives. Selection never comes from
//! this table: imported packages and bundled packages use the same catalog.
use super::{Reply, error};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};
use wgss_kernel_lab::{base_profile, builtins};
use wgss_wasm::{Catalog, Runtime as Session, Versions};

struct Bundled {
    name: &'static str,
    key: &'static str,
    bytes: &'static [u8],
}
const BUNDLED: &[Bundled] = include!(concat!(env!("OUT_DIR"), "/distribution.rs"));

fn open(root: &Path, smoke: bool) -> Result<Catalog, Value> {
    if smoke {
        Catalog::open(&root.join("smoke-plugins"), builtins())
    } else {
        Catalog::open_lenient(&root.join("plugins"), vec![])
    }
    .map_err(error)
}

// A receipt is written only after successful installation. Removing an archive
// leaves its receipt in place. An explicitly requested restore ignores receipts.
fn install_bundles(
    root: &Path,
    catalog: &mut Catalog,
    packages: &[Bundled],
    restore: bool,
) -> Vec<String> {
    let mut failures = vec![];
    let receipts = root.join("bundles");
    for package in packages {
        let receipt = receipts.join(package.key);
        if !restore && receipt.is_file() {
            continue;
        }
        if let Err(e) = catalog.install(package.bytes) {
            failures.push(format!("{}: {e:#}", package.name));
            continue;
        }
        if let Err(e) = fs::create_dir_all(&receipts).and_then(|_| fs::write(&receipt, [])) {
            failures.push(format!("{}: {e}", package.name));
        }
    }
    failures
}

pub(super) struct Installed {
    pub catalog: Catalog,
    pub available: Vec<Value>,
    failures: Vec<String>,
}

impl Installed {
    pub fn load(root: &Path, smoke: bool, restore: bool) -> Result<Self, Value> {
        let mut catalog = open(root, smoke)?;
        let failures = if smoke {
            vec![]
        } else {
            install_bundles(root, &mut catalog, BUNDLED, restore)
        };
        Ok(Self {
            available: catalog.list(),
            catalog,
            failures,
        })
    }

    pub fn bundle_error(&self) -> Option<String> {
        (!self.failures.is_empty()).then(|| self.failures.join("\n"))
    }

    pub fn install(&mut self, bytes: &[u8]) -> Reply {
        let identity = self.catalog.install(bytes).map_err(error)?;
        self.available = self.catalog.list();
        Ok(identity)
    }

    pub fn remove(&mut self, id: &str, version: &str, live: Option<&Session>) -> Reply {
        if live
            .and_then(|s| s.versions().get(id))
            .is_some_and(|v| v == version)
        {
            return Err(error(
                "close the active session before removing a selected package",
            ));
        }
        self.catalog.remove(id, version).map_err(error)?;
        self.available = self.catalog.list();
        Ok(json!("removed"))
    }

    pub fn definition(&self, id: &str, version: &str, path: &str) -> Reply {
        if !self.available.iter().any(|m| {
            m["id"] == id
                && m["version"] == version
                && matches!(
                    m["role"].as_str(),
                    Some("ui" | "presentation" | "collection")
                )
        }) {
            return Err(error("expected a UI, presentation or collection package"));
        }
        let bytes = self
            .catalog
            .display_definition(id, version, path)
            .map_err(error)?;
        serde_json::from_slice(bytes).map_err(error)
    }

    pub fn candidate(
        &self,
        versions: Versions,
        config: BTreeMap<String, Value>,
        update_order: Vec<String>,
        providers: Option<BTreeMap<String, String>>,
        game: Option<bool>,
    ) -> Result<Session, Value> {
        let mut p = base_profile();
        p.config = config;
        p.update_order = update_order;
        p.providers = providers.unwrap_or_default();
        let candidate = self.catalog.create(p, &versions).map_err(error)?;
        // The runtime rejects multiple modes for every caller. The lab and
        // legacy checkpoints can still use simulations without a game mode.
        if game == Some(true) && candidate.mode_id().is_none() {
            return Err(error("select exactly one game mode"));
        }
        Ok(candidate)
    }
}

pub(super) fn summary(s: &Session) -> Value {
    json!({
        "panels":s.panels(), "reports":s.public_reports(), "bindings":s.bindings(), "unavailable":s.unavailable(),
        "versions":s.versions(), "enabled":s.enabled(), "mode":s.mode_id(),
        "completed_step":s.completed().to_string(), "fault":s.fault()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_distribution_can_be_removed_and_restored() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut installed = Installed::load(root, false, false).unwrap();
        assert!(installed.failures.is_empty(), "{:?}", installed.failures);
        assert_eq!(installed.available.len(), BUNDLED.len());
        // A pure build is deliberately empty, with no fallback fixture modules.
        let Some(package) = installed.available.first().cloned() else {
            assert!(
                Installed::load(root, false, true)
                    .unwrap()
                    .available
                    .is_empty()
            );
            return;
        };
        let id = package["id"].as_str().unwrap();
        let version = package["version"].as_str().unwrap();
        installed.remove(id, version, None).unwrap();
        let restarted = Installed::load(root, false, false).unwrap();
        assert_eq!(restarted.available.len(), BUNDLED.len() - 1);
        assert!(!restarted.available.contains(&package));
        let restored = Installed::load(root, false, true).unwrap();
        assert_eq!(restored.available.len(), BUNDLED.len());
        assert!(restored.available.contains(&package));
    }

    #[test]
    fn bad_packages_do_not_block_other_installs_or_reads() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut c = open(root, false).unwrap();
        let invalid = Bundled {
            name: "broken",
            key: "no-receipt",
            bytes: b"invalid",
        };
        let failures = install_bundles(root, &mut c, &[invalid], false);
        assert_eq!(failures.len(), 1);
        assert!(failures[0].contains("broken"));
        assert!(!root.join("bundles/no-receipt").exists());
        fs::write(root.join("plugins/broken.wgss-plugin"), []).unwrap();
        let mut installed = Installed::load(root, false, false).unwrap();
        assert_eq!(installed.catalog.warnings().len(), 1);
        assert!(installed.bundle_error().is_none());
        assert_eq!(installed.available.len(), BUNDLED.len());
        assert!(installed.install(b"invalid").is_err());
        for m in &installed.available {
            let id = m["id"].as_str().unwrap();
            let version = m["version"].as_str().unwrap();
            assert!(m["role"].is_string() && m["exports"].is_object());
            assert!(
                installed
                    .definition(id, version, "data/missing.json")
                    .is_err()
            );
            if let Some(path) = m["display"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .find(|p| p.ends_with(".json"))
            {
                let allowed = matches!(
                    m["role"].as_str(),
                    Some("ui" | "presentation" | "collection")
                );
                assert_eq!(
                    installed.definition(id, version, path).is_ok(),
                    allowed,
                    "{id}"
                );
            }
        }
    }

    #[test]
    fn bundled_collections_open_with_their_declared_versions_and_mode() {
        let root = tempfile::tempdir().unwrap();
        let installed = Installed::load(root.path(), false, false).unwrap();
        for entry in installed
            .available
            .iter()
            .filter(|m| m["role"] == "collection")
        {
            let id = entry["id"].as_str().unwrap();
            let preset = installed
                .definition(
                    id,
                    entry["version"].as_str().unwrap(),
                    "data/collection.json",
                )
                .unwrap();
            let versions: Versions = serde_json::from_value(preset["versions"].clone()).unwrap();
            let mut config: BTreeMap<String, Value> =
                serde_json::from_value(preset["config"].clone()).unwrap();
            for module in versions.keys() {
                config.entry(module.clone()).or_insert_with(|| json!({}));
            }
            let session = installed
                .candidate(
                    versions,
                    config,
                    serde_json::from_value(preset["updateOrder"].clone()).unwrap(),
                    serde_json::from_value(preset["providers"].clone()).unwrap(),
                    Some(true),
                )
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(summary(&session)["mode"].is_string());
            assert_eq!(summary(&session)["versions"], preset["versions"]);
        }
    }

    #[test]
    fn preflight_game_requires_a_mode_but_lab_stays_compatible() {
        let root = tempfile::tempdir().unwrap();
        let mut installed = Installed::load(root.path(), true, false).unwrap();
        assert_eq!(installed.available.len(), 2);
        let p = wgss_kernel_lab::profile(false);
        let id = p.update_order[0].clone();
        let version = installed.available.iter().find(|m| m["id"] == id).unwrap()["version"]
            .as_str()
            .unwrap()
            .to_owned();
        let versions = Versions::from([(id.clone(), version.clone())]);
        let check = |game| {
            installed.candidate(
                versions.clone(),
                p.config.clone(),
                p.update_order.clone(),
                None,
                game,
            )
        };
        assert!(check(Some(true)).is_err());
        let live = check(None).unwrap();
        assert!(summary(&live)["mode"].is_null());
        assert!(
            installed.remove(&id, &version, Some(&live)).unwrap_err()["reason"]
                .as_str()
                .unwrap()
                .contains("active session")
        );
    }
}

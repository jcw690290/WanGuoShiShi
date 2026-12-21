//! ABI 1 host. Only this layer knows how to load a package. The kernel sees
//! ordinary Modules, and the caller never receives unmetered session access.
mod adapter;
mod engine;
mod json;
mod package;
mod panel;
mod ui;
pub use panel::Panel;
mod policy;

use anyhow::{Context, Result, ensure};
use engine::Budget;
pub use engine::Usage;
use package::{MODE, Package, ResourceRead, Role, digest};
use policy::*;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use wgss_kernel::{Session, resolve_profile};
use wgss_kernel_api::*;

pub type Versions = BTreeMap<String, String>;
pub type Builtin = (Manifest, fn() -> Box<dyn Module>);

pub fn read_package(path: &Path) -> Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    ensure!(file.metadata()?.is_file(), "expected regular package file");
    let mut bytes = vec![];
    file.take(ZIP as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= ZIP, "compressed package limit");
    Ok(bytes)
}
pub fn check(bytes: &[u8]) -> Result<Value> {
    let p = Package::parse(bytes)?;
    p.compile()?;
    Ok(
        json!({"manifest":p.meta,"identity":p.identity,"panel":p.panel,
        "role":p.role,"exports":p.exports}),
    )
}
fn filename(meta: &Manifest) -> String {
    format!(
        "{}.wgss-plugin",
        digest(format!("{}@{}", meta.id, meta.version).as_bytes())
    )
}

pub struct Catalog {
    dir: PathBuf,
    builtins: Vec<Builtin>,
    packages: BTreeMap<(String, String), Package>,
    warnings: Vec<String>,
    damaged: BTreeMap<PathBuf, String>,
}
impl Catalog {
    pub fn open(dir: &Path, builtins: Vec<Builtin>) -> Result<Self> {
        Self::scan(dir, builtins, false)
    }
    /// Keep the player catalog usable when an unrelated installed file is damaged.
    /// Selected packages and saved bindings are always required during resolution.
    pub fn open_lenient(dir: &Path, builtins: Vec<Builtin>) -> Result<Self> {
        Self::scan(dir, builtins, true)
    }
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
    fn scan(dir: &Path, builtins: Vec<Builtin>, lenient: bool) -> Result<Self> {
        let mut catalog = Self {
            dir: dir.into(),
            builtins,
            packages: BTreeMap::new(),
            warnings: vec![],
            damaged: BTreeMap::new(),
        };
        fs::create_dir_all(dir)?;
        let mut files = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        files.sort_by_key(|e| e.file_name());
        for e in files {
            if e.path().extension().is_none_or(|x| x != "wgss-plugin") {
                continue;
            }
            if let Err(error) = catalog.load(&e) {
                if !lenient {
                    return Err(error);
                }
                // Only a regular file known to have failed parsing can be repaired.
                // A catalog capacity error or an unreadable file is not corruption.
                if e.file_type()?.is_file()
                    && let Ok(raw) = read_package(&e.path())
                    && Package::parse(&raw).is_err()
                {
                    catalog.damaged.insert(e.path(), digest(&raw));
                }
                catalog
                    .warnings
                    .push(format!("{}: {error:#}", e.file_name().to_string_lossy()));
            }
        }
        Ok(catalog)
    }
    fn load(&mut self, entry: &fs::DirEntry) -> Result<()> {
        ensure!(
            entry.file_type()?.is_file(),
            "non-file in package directory"
        );
        let package = self.parse(&read_package(&entry.path())?)?;
        ensure!(
            entry.file_name() == std::ffi::OsStr::new(&filename(&package.meta)),
            "invalid installed filename"
        );
        self.register(package)
    }
    fn parse(&self, bytes: &[u8]) -> Result<Package> {
        let p = Package::parse(bytes)?;
        ensure!(
            !self.builtins.iter().any(|(m, _)| m.id == p.meta.id),
            "reserved module ID"
        );
        Ok(p)
    }
    fn capacity(&self, p: &Package) -> Result<()> {
        let total = self
            .packages
            .values()
            .chain([p])
            .flat_map(|p| p.resources.values())
            .map(|f| f.bytes.len())
            .sum::<usize>();
        ensure!(total <= CATALOG_BYTES, "catalog resource capacity");
        Ok(())
    }
    fn register(&mut self, p: Package) -> Result<()> {
        self.capacity(&p)?;
        ensure!(self.packages.len() < INSTALLED, "installation count limit");
        self.packages
            .insert((p.meta.id.clone(), p.meta.version.clone()), p);
        Ok(())
    }
    pub fn install(&mut self, bytes: &[u8]) -> Result<Value> {
        let p = self.parse(bytes)?;
        p.compile()?;
        let path = self.dir.join(filename(&p.meta));
        let identity = p.identity.clone();
        if let Some(existing) = self
            .packages
            .get(&(p.meta.id.clone(), p.meta.version.clone()))
        {
            ensure!(existing.identity == identity, "id/version content conflict");
            return Ok(identity);
        }
        ensure!(self.packages.len() < INSTALLED, "installation count limit");
        self.capacity(&p)?;
        let mut file = tempfile::NamedTempFile::new_in(&self.dir)?;
        file.write_all(bytes)?;
        file.as_file().sync_all()?;
        if let Some(expected) = self.damaged.get(&path) {
            ensure!(
                fs::symlink_metadata(&path)?.is_file()
                    && digest(&read_package(&path)?) == *expected,
                "installed file changed since scan, refresh before repairing"
            );
            // Keep the original even if the final no-clobber write fails.
            let backup = tempfile::Builder::new()
                .prefix("damaged-")
                .tempdir_in(&self.dir)?
                .keep();
            fs::rename(&path, backup.join(filename(&p.meta)))?;
            self.damaged.remove(&path);
            self.warnings.push(format!(
                "{}@{}: damaged archive retained in {}",
                p.meta.id,
                p.meta.version,
                backup.display()
            ));
        }
        file.persist_noclobber(path)?;
        self.register(p)?;
        Ok(identity)
    }
    /// Remove exactly one installed version. Built-ins have no package entry.
    pub fn remove(&mut self, id: &str, version: &str) -> Result<()> {
        let key = (id.to_owned(), version.to_owned());
        let p = self.packages.get(&key).context("missing package")?;
        fs::remove_file(self.dir.join(filename(&p.meta)))?;
        self.packages.remove(&key);
        Ok(())
    }
    /// Read a public definition from a data-only package outside a simulation.
    pub fn display_definition(&self, id: &str, version: &str, path: &str) -> Result<&[u8]> {
        let p = self
            .packages
            .get(&(id.to_owned(), version.to_owned()))
            .context("missing package")?;
        ensure!(
            p.identity["kind"] == "data"
                && p.meta.requires.is_empty()
                && p.meta.services == Services::default(),
            "expected standalone data"
        );
        let file = p.resources.get(path).context("missing definition")?;
        ensure!(
            file.access == package::Access::Display,
            "expected public definition"
        );
        Ok(&file.bytes)
    }

    pub fn list(&self) -> Vec<Value> {
        let mut result: Vec<_> = self
            .builtins
            .iter()
            .map(|(m, _)| {
                let mut item = json!(m);
                item["role"] = json!(Role::Simulation);
                item["exports"] = json!({});
                item
            })
            .collect();
        for p in self.packages.values() {
            let mut item = json!(p.meta);
            item["name"] = json!(p.name);
            item["tag"] = json!(p.tag);
            item["role"] = json!(p.role);
            item["exports"] = json!(p.exports);
            item["panel"] = json!(p.panel);
            item["identity"] = p.identity.clone();
            item["display"] = json!(
                p.resources
                    .iter()
                    .filter(|(_, f)| f.access == package::Access::Display)
                    .map(|(path, _)| path)
                    .collect::<Vec<_>>()
            );
            item["missing"] = json!(
                p.meta
                    .requires
                    .iter()
                    .filter(|(id, v)| !self
                        .builtins
                        .iter()
                        .any(|(m, _)| m.id == *id && m.version == *v)
                        && !self.packages.contains_key(&(id.clone(), v.clone())))
                    .collect::<Vec<_>>()
            );
            result.push(item);
        }
        result
    }
    fn bind_resources(
        &self,
        p: &Package,
        versions: &Versions,
        lock: Option<&ServiceLock>,
    ) -> Result<BTreeMap<String, Value>> {
        let mut bound = BTreeMap::new();
        let mut bytes = 0;
        let selected = |id: &String| -> Result<&Package> {
            let version = versions.get(id).context("missing resource provider")?;
            self.packages
                .get(&(id.clone(), version.clone()))
                .with_context(|| format!("missing resource provider {id}@{version}"))
        };
        for (alias, r) in &p.reads {
            let (source, path) = match r {
                ResourceRead::Path { package, path, .. } => (selected(package)?, path),
                ResourceRead::Service { service, .. } => {
                    let binding = lock
                        .and_then(|l| l.bindings.get(service))
                        .with_context(|| format!("missing resource service {service}"))?;
                    let source = selected(&binding.provider)?;
                    let path = source
                        .exports
                        .get(service)
                        .with_context(|| format!("no resource export for {service}"))?;
                    (source, path)
                }
            };
            let f = source
                .resources
                .get(path)
                .with_context(|| format!("missing resource {}/{path}", source.meta.id))?;
            ensure!(
                f.access == package::Access::Simulation
                    || (source.meta.id == p.meta.id && f.access == package::Access::Private),
                "resource access denied"
            );
            bytes += f.bytes.len() * r.on().len();
            ensure!(bytes <= RESOURCE_BINDINGS, "resource binding limit");
            let value = json::parse(&f.bytes)?;
            for op in r.on() {
                bound.entry(op.clone()).or_insert_with(|| json!({}))[alias] = value.clone();
            }
        }
        for (op, v) in &bound {
            let mut combined = v.clone();
            if op.starts_with("query:")
                && let Some(common) = bound.get("query")
            {
                combined
                    .as_object_mut()
                    .unwrap()
                    .extend(common.as_object().unwrap().clone());
            }
            json::encode(&combined, RESOURCE_INPUT)?;
        }
        Ok(bound)
    }
    pub fn create(&self, profile: Profile, versions: &Versions) -> Result<Runtime> {
        self.resolve(profile, versions, None)
    }
    pub fn restore(&self, s: Snapshot) -> Result<Runtime> {
        ensure!(
            matches!((s.format_version, &s.services), (1, None) | (2, Some(_)))
                && s.kernel_api == API,
            "snapshot format or API"
        );
        let versions = s
            .modules
            .iter()
            .map(|(k, v)| (k.clone(), v.version.clone()))
            .collect();
        self.resolve(s.profile.clone(), &versions, Some(s))
    }
    fn resolve(
        &self,
        profile: Profile,
        versions: &Versions,
        snapshot: Option<Snapshot>,
    ) -> Result<Runtime> {
        ensure!(profile.config.len() <= MODULES, "module limit");
        for id in profile
            .config
            .keys()
            .filter(|id| !versions.contains_key(*id))
        {
            ensure!(
                self.packages.keys().filter(|(k, _)| k == id).count() < 2,
                "ambiguous version for {id}"
            );
        }
        ensure!(
            versions.keys().eq(profile.config.keys()),
            "explicit version required for every selected ID"
        );
        enum Source<'a> {
            Native(&'a Builtin),
            External(&'a Package),
        }
        let mut panels = BTreeMap::new();
        let mut reports = BTreeSet::new();
        let mut mode = None;
        let mut sources = vec![];
        let mut manifests = vec![];
        for (id, v) in versions {
            let (source, meta) = if let Some(b) = self.builtins.iter().find(|(m, _)| m.id == *id) {
                ensure!(b.0.version == *v, "{id}: incompatible builtin version");
                (Source::Native(b), &b.0)
            } else {
                let p = self
                    .packages
                    .get(&(id.clone(), v.clone()))
                    .with_context(|| format!("missing package {id}@{v}"))?;
                ensure!(
                    !p.role.standalone(),
                    "{id}: standalone package cannot join a simulation"
                );
                if p.role == Role::Mode {
                    ensure!(mode.is_none(), "select exactly one mode");
                    mode = Some(id.clone());
                }
                if p.ui_report {
                    reports.insert(id.clone());
                }
                if let Some(panel) = &p.panel {
                    panels.insert(id.clone(), panel.clone());
                }
                json::encode(&profile.config[id], CONFIG)?;
                if let Some(s) = &snapshot {
                    let state = adapter::unpack(&p.identity, &s.modules[id].state)
                        .with_context(|| format!("{id} incompatible content or policy"))?;
                    json::encode(state, STATE)?;
                }
                (Source::External(p), &p.meta)
            };
            if let Some(s) = &snapshot {
                ensure!(
                    s.modules[id].state_schema == meta.state_schema,
                    "{id}: state schema mismatch"
                )
            }
            sources.push(source);
            manifests.push(meta.clone())
        }
        let policy = mode
            .as_ref()
            .and_then(|id| manifests.iter().find(|m| &m.id == id))
            .cloned();
        let mut routes = CommandRoutes::new();
        let (_, services) =
            resolve_profile(manifests, &profile).map_err(|e| anyhow::anyhow!("{e:?}"))?;
        if let Some(id) = &mode {
            ensure!(
                services
                    .as_ref()
                    .and_then(|s| s.bindings.get(MODE))
                    .is_some_and(|b| b.provider == *id && b.version == 1),
                "mode must be the selected provider of game.mode v1"
            );
        }
        let budget = Budget::default();
        let mut modules = Modules::new();
        let mut display = BTreeMap::new();
        let mut display_exports = BTreeMap::new();
        for source in sources {
            modules.push(match source {
                Source::Native((meta, make)) => {
                    if let (Some(policy), Some(lock)) = (&policy, &services) {
                        add_routes(&mut routes, policy, lock, meta, &BTreeMap::new())?;
                    }
                    make()
                }
                Source::External(p) => {
                    if let (Some(policy), Some(lock)) = (&policy, &services) {
                        add_routes(&mut routes, policy, lock, &p.meta, &p.command_services)?;
                    }
                    for (service, path) in &p.exports {
                        if services
                            .as_ref()
                            .and_then(|s| s.bindings.get(service))
                            .is_some_and(|binding| binding.provider == p.meta.id)
                            && p.resources[path].access == package::Access::Display
                        {
                            display_exports
                                .insert(service.clone(), p.resources[path].bytes.clone());
                        }
                    }
                    for (path, file) in &p.resources {
                        if file.access == package::Access::Display {
                            display.insert((p.meta.id.clone(), path.clone()), file.bytes.clone());
                        }
                    }
                    if let Some(code) = p.compile()? {
                        Box::new(adapter::Guest {
                            resources: self.bind_resources(p, versions, services.as_ref())?,

                            meta: p.meta.clone(),
                            code,
                            budget: budget.clone(),
                            identity: p.identity.clone(),
                            config: Value::Null,
                            state: Value::Null,
                        })
                    } else {
                        Box::new(adapter::Data {
                            meta: p.meta.clone(),
                            identity: p.identity.clone(),
                        })
                    }
                }
            })
        }
        let session = budget
            .run(|| match snapshot {
                Some(s) => Session::restore(s, modules),
                None => Session::create(profile, modules),
            })
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        Ok(Runtime {
            mode,
            routes,
            reports,
            display,
            display_exports,
            panels,
            session,
            budget,
            versions: versions.clone(),
        })
    }
}

type CommandRoutes = BTreeMap<String, BTreeMap<String, (String, u32)>>;

// Freeze the command's service identity at assembly. IPC callers never choose it.
fn add_routes(
    routes: &mut CommandRoutes,
    mode: &Manifest,
    lock: &ServiceLock,
    target: &Manifest,
    explicit: &BTreeMap<String, String>,
) -> Result<()> {
    if target.commands.is_empty() {
        return Ok(());
    }
    let available: Vec<_> = lock
        .bindings
        .iter()
        .filter(|(name, b)| {
            b.provider == target.id
                && !lock
                    .unavailable
                    .get(&mode.id)
                    .is_some_and(|u| u.contains_key(*name))
        })
        .collect();
    let known: Vec<_> = available
        .iter()
        .copied()
        .filter(|(k, _)| {
            mode.services.requires.contains_key(*k)
                || mode.services.optional.contains_key(*k)
                || (mode.id == target.id && k.as_str() == MODE)
        })
        .collect();
    let candidates = if known.is_empty() { &available } else { &known };
    for (command, _) in &target.commands {
        let selected = if let Some(name) = explicit.get(command) {
            Some(
                available
                    .iter()
                    .copied()
                    .find(|(k, _)| *k == name)
                    .with_context(|| {
                        format!("{}: {command} requires active service {name}", target.id)
                    })?,
            )
        } else {
            ensure!(
                candidates.len() <= 1,
                "{}: ambiguous service for {command}, declare command_services",
                target.id
            );
            candidates.first().copied()
        };
        if let Some((service, binding)) = selected {
            routes
                .entry(target.id.clone())
                .or_default()
                .insert(command.clone(), (service.clone(), binding.version));
        }
    }
    Ok(())
}

pub struct Runtime {
    mode: Option<String>,
    routes: CommandRoutes,
    reports: BTreeSet<String>,
    display: BTreeMap<(String, String), std::sync::Arc<[u8]>>,
    display_exports: BTreeMap<String, std::sync::Arc<[u8]>>,
    panels: BTreeMap<String, Panel>,
    session: Session,
    budget: Budget,
    versions: Versions,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Authorization {
    allow: bool,
    #[serde(default)]
    reason: String,
}

impl Runtime {
    pub fn mode_id(&self) -> Option<&str> {
        self.mode.as_deref()
    }
    pub fn display_export(&self, service: &str) -> Result<&[u8]> {
        self.display_exports
            .get(service)
            .map(AsRef::as_ref)
            .context("inactive or unauthorized display export")
    }
    pub fn display_resource(&self, package: &str, path: &str) -> Result<&[u8]> {
        self.display
            .get(&(package.to_owned(), path.to_owned()))
            .map(AsRef::as_ref)
            .context("inactive or unauthorized display resource")
    }
    pub fn public_reports(&self) -> &BTreeSet<String> {
        &self.reports
    }
    pub fn ui_report(&mut self, id: &str) -> Result<Outcome> {
        ensure!(self.reports.contains(id), "inactive or private report");
        Ok(self.query(Message {
            module_id: id.into(),
            name: "report".into(),
            schema: 1,
            payload: json!({}),
        }))
    }
    pub fn panels(&self) -> &BTreeMap<String, Panel> {
        &self.panels
    }
    // Callers cannot choose another target, operation, schema or payload shape.
    pub fn panel_call(&mut self, id: &str, amount: Option<u32>) -> Result<Outcome> {
        let panel = self
            .panels
            .get(id)
            .context("inactive or unauthorized panel")?;
        let (name, payload) = match amount {
            None => (panel.query.clone(), json!({})),
            Some(value) => (
                panel
                    .action
                    .as_ref()
                    .context("read-only panel")?
                    .command
                    .clone(),
                json!({"amount":value}),
            ),
        };
        let msg = Message {
            module_id: id.into(),
            name,
            schema: 1,
            payload,
        };
        Ok(if amount.is_some() {
            self.dispatch(msg)
        } else {
            self.query(msg)
        })
    }

    pub fn usage(&self) -> Usage {
        self.budget.usage()
    }
    pub fn bindings(&self) -> &BTreeMap<String, ServiceBinding> {
        static EMPTY: BTreeMap<String, ServiceBinding> = BTreeMap::new();
        self.session.services().map_or(&EMPTY, |s| &s.bindings)
    }
    pub fn unavailable(&self) -> &BTreeMap<String, BTreeMap<String, u32>> {
        static EMPTY: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        self.session.services().map_or(&EMPTY, |s| &s.unavailable)
    }
    pub fn versions(&self) -> &Versions {
        &self.versions
    }
    pub fn dispatch(&mut self, msg: Message) -> Outcome {
        self.dispatch_as("player", msg)
    }
    /// Trusted host entry only. Never select this route from an IPC message.
    pub fn dispatch_ai(&mut self, msg: Message) -> Outcome {
        self.dispatch_as("ai", msg)
    }
    fn dispatch_as(&mut self, actor: &str, msg: Message) -> Outcome {
        let authorization = self.mode_id().map(|mode| {
            let (service, version) = self
                .routes
                .get(&msg.module_id)
                .and_then(|commands| commands.get(&msg.name))
                .map_or(("", 0), |(name, version)| (name.as_str(), *version));
            Message {
                module_id: mode.into(),
                name: "authorize".into(),
                schema: 1,
                payload: json!({
                    "actor": actor, "service": service, "service_version": version,
                    "module_id": msg.module_id, "name": msg.name,
                    "schema": msg.schema, "payload": msg.payload,
                }),
            }
        });
        // The read-only authorization and actual command share one operation.
        self.budget.run(|| {
            if let Some(request) = authorization {
                let result = match self.session.query(request) {
                    Outcome::Applied(result) => result,
                    other => return other,
                };
                let reason = match serde_json::from_value::<Authorization>(result) {
                    Ok(a) if a.allow && a.reason.len() <= REASON => {
                        return self.session.dispatch(msg);
                    }
                    Ok(a) if (1..=REASON).contains(&a.reason.len()) => a.reason,
                    _ => "mode_denied".into(),
                };
                let step = self.session.completed().to_string().into_boxed_str();
                return Outcome::Rejected(Diagnostic {
                    code: "Rejected",
                    module_id: msg.module_id,
                    operation: format!("dispatch.{}", msg.name),
                    attempted_step: step.clone(),
                    completed_step: step,
                    reason,
                });
            }
            self.session.dispatch(msg)
        })
    }
    pub fn query(&mut self, msg: Message) -> Outcome {
        self.budget.run(|| self.session.query(msg))
    }
    pub fn step(&mut self) -> Result<u64, Diagnostic> {
        self.budget.run(|| self.session.step())
    }
    pub fn snapshot(&mut self) -> Result<Snapshot, Diagnostic> {
        self.session.snapshot()
    }
    pub fn completed(&self) -> u64 {
        self.session.completed()
    }
    pub fn notes(&self) -> &[String] {
        self.session.notes()
    }
    pub fn fault(&self) -> Option<&Diagnostic> {
        self.session.fault()
    }
    pub fn enabled(&self) -> Vec<&str> {
        self.session.enabled()
    }
}

#[cfg(test)]
mod tests;

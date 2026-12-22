use crate::{engine, json, policy::*};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};
use wgss_kernel_api::{API, Manifest, Services};

// ZIP32, contiguous regular files. No extraction to attacker-named paths.
// Cross-check the central directory against local headers before use.
fn u16_at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize
}
fn u32_at(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn resource_path(name: &str) -> bool {
    name.len() <= 192
        && matches!(name.split('/').next(), Some("assets" | "data" | "locales"))
        && name.contains('/')
        && name.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        })
}
fn entries(b: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    ensure!((22..=ZIP).contains(&b.len()), "ZIP size");
    let (body, end) = b.split_at(b.len() - 22);
    let count = u16_at(end, 10);
    ensure!(
        &end[..4] == b"PK\x05\x06"
            && u32_at(end, 4) == 0
            && u16_at(end, 8) == count
            && (2..=66).contains(&count)
            && u16_at(end, 20) == 0,
        "invalid ZIP32 directory"
    );
    let offset = u32_at(end, 16);
    ensure!(
        body.len().checked_sub(offset) == Some(u32_at(end, 12)),
        "central directory"
    );
    let (files, mut dir) = body.split_at(offset);
    let mut out = BTreeMap::new();
    let mut ranges = vec![];
    let mut total = 0usize;
    for _ in 0..count {
        ensure!(
            dir.len() >= 46 && &dir[..4] == b"PK\x01\x02",
            "directory header"
        );
        let flags = u16_at(dir, 8);
        let method = u16_at(dir, 10);
        let attrs = u32_at(dir, 38);
        ensure!(
            flags & !0x806 == 0 && matches!(method, 0 | 8) && u16_at(dir, 34) == 0,
            "unsupported flags, encryption or compression"
        );
        ensure!(
            matches!((attrs >> 16) & 0xf000, 0 | 0x8000) && attrs & 0x10 == 0,
            "not regular file"
        );
        let name = dir.get(46..46 + u16_at(dir, 28)).context("entry name")?;
        let key = std::str::from_utf8(name)?;
        let limit = match name {
            b"manifest.json" => MANIFEST,
            b"plugin.wasm" => CODE,
            _ if resource_path(key) => RESOURCE_BYTES,
            _ => bail!("unexpected ZIP path"),
        };
        let size = u32_at(dir, 24);
        ensure!(
            size <= limit && !out.contains_key(key),
            "duplicate or oversized entry"
        );
        total += size;
        ensure!(
            total <= RESOURCE_BYTES + CODE + MANIFEST,
            "expanded package limit"
        );
        let start = u32_at(dir, 42);
        let local = files.get(start..).context("local offset")?;
        ensure!(
            local.len() >= 30
                && &local[..4] == b"PK\x03\x04"
                && local[6..28] == dir[8..30]
                && local.get(30..30 + name.len()) == Some(name),
            "local header mismatch"
        );
        let skip = 30 + name.len() + u16_at(local, 28);
        let data = local
            .get(skip..)
            .and_then(|v| v.get(..u32_at(dir, 20)))
            .context("compressed range")?;
        ranges.push((start, start + skip + data.len()));
        let mut bytes = Vec::new();
        if method == 0 {
            ensure!(data.len() == size, "stored size");
            bytes.extend_from_slice(data)
        } else {
            let mut decoder = flate2::read::DeflateDecoder::new(data);
            decoder
                .by_ref()
                .take(size as u64 + 1)
                .read_to_end(&mut bytes)?;
            ensure!(
                decoder.total_in() == data.len() as u64,
                "trailing compressed data"
            );
        }
        ensure!(
            bytes.len() == size && crc32fast::hash(&bytes) as usize == u32_at(dir, 16),
            "invalid size or CRC"
        );
        out.insert(key.to_owned(), bytes);
        dir = dir
            .get(46 + name.len() + u16_at(dir, 30) + u16_at(dir, 32)..)
            .context("directory length")?;
    }
    ranges.sort();
    ensure!(
        dir.is_empty()
            && ranges[0].0 == 0
            && ranges.windows(2).all(|pair| pair[0].1 == pair[1].0)
            && ranges[count - 1].1 == offset,
        "overlap or hidden entries"
    );
    Ok(out)
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Display,
    Simulation,
    Private,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclarationFile {
    access: Access,
    sha256: String,
}
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum ResourceRead {
    Path {
        package: String,
        path: String,
        on: Vec<String>,
    },
    Service {
        service: String,
        on: Vec<String>,
    },
}
impl ResourceRead {
    pub fn on(&self) -> &[String] {
        match self {
            Self::Path { on, .. } | Self::Service { on, .. } => on,
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Simulation,
    Data,
    Mode,
    Ui,
    Presentation,
    Collection,
}
impl Role {
    pub fn standalone(self) -> bool {
        matches!(self, Self::Ui | Self::Presentation | Self::Collection)
    }
}
pub const MODE: &str = "game.mode";
pub struct Resource {
    pub access: Access,
    pub bytes: std::sync::Arc<[u8]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    panel: Option<crate::Panel>,
    package_format: u32,
    role: Option<Role>,
    #[serde(default)]
    exports: BTreeMap<String, String>,
    #[serde(default)]
    command_services: BTreeMap<String, String>,
    id: String,
    name: String,
    #[serde(default = "legacy_tag")]
    tag: String,
    version: String,
    kernel_api: u32,
    wasm_abi: u32,
    profile: String,
    state_schema: u32,
    entry: Option<String>,
    #[serde(default)]
    resources: BTreeMap<String, DeclarationFile>,
    #[serde(default)]
    reads: BTreeMap<String, ResourceRead>,
    requires: Vec<Dependency>,
    commands: Vec<Declaration>,
    queries: Vec<Declaration>,
    publishes: Vec<Declaration>,
    subscribes: Vec<Subscription>,
    updates: bool,
    capabilities: Vec<String>,
    #[serde(default)]
    services: Services,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Dependency {
    id: String,
    version: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    name: String,
    schema: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Subscription {
    module_id: String,
    name: String,
    schema: u32,
}
fn id(s: &str) -> bool {
    s.len() <= NAME
        && s.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && s.split('.').all(|p| !p.is_empty())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c))
}
fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= NAME && !s.chars().any(char::is_control)
}
fn declarations(list: Vec<Declaration>) -> Result<Vec<(String, u32)>> {
    let mut seen = BTreeSet::new();
    list.into_iter()
        .map(|d| {
            ensure!(
                valid(&d.name) && d.schema > 0 && seen.insert(d.name.clone()),
                "invalid or duplicate declaration"
            );
            Ok((d.name, d.schema))
        })
        .collect()
}
fn legacy_tag() -> String {
    "其他".into()
}

impl Header {
    fn validate_role(&self) -> Result<Role> {
        let code = self.entry.is_some();
        let role = if self.package_format == 3 {
            self.role.context("format 3 requires a role")?
        } else if code {
            Role::Simulation
        } else {
            Role::Data
        };
        ensure!(
            code == matches!(role, Role::Simulation | Role::Mode),
            "entry does not match package role"
        );
        if role == Role::Mode {
            ensure!(
                self.services.provides.get(MODE) == Some(&1)
                    && ["authorize", "report"].iter().all(|name| self
                        .queries
                        .iter()
                        .any(|q| q.name == *name && q.schema == 1)),
                "mode requires game.mode v1 and authorize/report v1 queries"
            );
        } else if self.package_format == 3 {
            ensure!(
                !self.services.provides.contains_key(MODE),
                "game.mode is reserved for mode packages"
            );
        }
        if role.standalone() {
            ensure!(
                self.requires.is_empty()
                    && self.services == Services::default()
                    && self.resources.values().all(|r| r.access == Access::Display),
                "standalone packages require display resources only and no dependencies"
            );
        }
        if role == Role::Data && self.package_format == 3 {
            ensure!(
                self.exports.keys().eq(self.services.provides.keys())
                    && self.exports.values().all(|path| self
                        .resources
                        .get(path)
                        .is_some_and(|r| r.access != Access::Private)),
                "data services must export a non-private resource for each provided service"
            );
        } else {
            ensure!(
                self.exports.is_empty(),
                "only format 3 data may export resources"
            );
        }
        Ok(role)
    }

    fn manifest(self) -> Result<Manifest> {
        ensure!(
            matches!(self.package_format, 1..=3)
                && self.kernel_api == API
                && self.wasm_abi == 1
                && self.profile == PROFILE
                && (self.entry.as_deref() == Some("plugin.wasm")
                    || (self.package_format >= 2 && self.entry.is_none())),
            "unsupported package, API, ABI, profile or entry"
        );
        ensure!(
            id(&self.id) && valid(&self.name) && valid(&self.version) && self.state_schema > 0,
            "invalid manifest identity"
        );
        ensure!(
            (1..=16).contains(&self.tag.chars().count())
                && self.tag.chars().any(char::is_alphanumeric)
                && self
                    .tag
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_')),
            "invalid plugin tag"
        );
        semver::Version::parse(&self.version)?;
        ensure!(
            self.capabilities
                .iter()
                .all(|c| matches!(c.as_str(), "random" | "panel")
                    || (c == "ui_report" && self.package_format == 3))
                && self.capabilities.iter().collect::<BTreeSet<_>>().len()
                    == self.capabilities.len()
                && self.panel.is_some() == self.capabilities.iter().any(|c| c == "panel"),
            "invalid capabilities"
        );
        ensure!(
            self.requires.len()
                + self.commands.len()
                + self.queries.len()
                + self.publishes.len()
                + self.subscribes.len()
                + self.services.provides.len()
                + self.services.requires.len()
                + self.services.optional.len()
                + self.services.subscribes.len()
                + self.services.conflicts.len()
                <= DECLARATIONS,
            "declaration limit"
        );
        let services = self.services;
        ensure!(
            services
                .provides
                .keys()
                .chain(services.requires.keys())
                .chain(services.optional.keys())
                .chain(services.conflicts.iter())
                .all(|key| id(key))
                && services.subscribes.iter().all(|sub| valid(&sub.name)),
            "invalid service ID, conflict or event name"
        );
        wgss_kernel::validate_services(&self.id, &services)
            .map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let mut deps = BTreeMap::new();
        for d in self.requires {
            semver::Version::parse(&d.version)?;
            ensure!(
                id(&d.id) && valid(&d.version) && deps.insert(d.id, d.version).is_none(),
                "invalid or duplicate dependency"
            )
        }
        let mut subs = BTreeMap::new();
        for s in self.subscribes {
            ensure!(
                id(&s.module_id)
                    && valid(&s.name)
                    && s.schema > 0
                    && subs.insert((s.module_id, s.name), s.schema).is_none(),
                "invalid or duplicate subscription"
            )
        }
        Ok(Manifest {
            services,
            id: self.id,
            version: self.version,
            kernel_api: API,
            state_schema: self.state_schema,
            updates: self.updates,
            requires: deps.into_iter().collect(),
            commands: declarations(self.commands)?,
            queries: declarations(self.queries)?,
            publishes: declarations(self.publishes)?,
            subscribes: subs.into_iter().map(|((s, n), v)| (s, n, v)).collect(),
        })
    }
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub struct Package {
    pub role: Role,
    pub command_services: BTreeMap<String, String>,
    pub ui_report: bool,
    pub exports: BTreeMap<String, String>,
    pub panel: Option<crate::Panel>,
    pub meta: Manifest,
    pub name: String,
    pub tag: String,
    pub identity: Value,
    code: Option<Vec<u8>>,
    pub resources: BTreeMap<String, Resource>,
    pub reads: BTreeMap<String, ResourceRead>,
    rng: bool,
}
impl Package {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        Self::from_files(entries(bytes)?)
    }
    fn from_files(mut files: BTreeMap<String, Vec<u8>>) -> Result<Self> {
        let raw = files.remove("manifest.json").context("missing manifest")?;
        let code = files.remove("plugin.wasm");
        let v = json::parse(&raw)?;
        ensure!(v.is_object(), "expected manifest object");
        for key in ["requires", "commands", "queries", "publishes", "subscribes"] {
            ensure!(
                v[key]
                    .as_array()
                    .is_some_and(|a| a.iter().all(Value::is_object)),
                "expected declaration objects"
            )
        }
        if let Some(services) = v.get("services") {
            ensure!(services.is_object(), "expected services object");
            if let Some(subs) = services.get("subscribes") {
                ensure!(
                    subs.as_array()
                        .is_some_and(|a| a.iter().all(Value::is_object)),
                    "expected service subscription objects"
                );
            }
        }
        if v["package_format"] == 1 {
            ensure!(
                v.get("resources").is_none() && v.get("reads").is_none(),
                "format 1 does not support resources"
            )
        }
        if v["package_format"] != 3 {
            ensure!(
                v.get("role").is_none()
                    && v.get("exports").is_none()
                    && v.get("command_services").is_none(),
                "roles and exports require format 3"
            );
        }
        let mut h: Header = serde_json::from_value(v)?;
        ensure!(code.is_some() == h.entry.is_some(), "entry mismatch");
        let role = h.validate_role()?;
        ensure!(
            files.len() == h.resources.len() && files.len() <= 64 && h.reads.len() <= 64,
            "resource declaration mismatch"
        );
        ensure!(
            files.values().map(Vec::len).sum::<usize>() <= RESOURCE_BYTES,
            "resource capacity"
        );
        if code.is_none() {
            ensure!(
                !files.is_empty()
                    && !h.updates
                    && h.commands.is_empty()
                    && h.queries.is_empty()
                    && h.publishes.is_empty()
                    && h.subscribes.is_empty()
                    && h.capabilities.is_empty()
                    && h.services.subscribes.is_empty()
                    && (h.package_format == 3 || h.services == Services::default())
                    && h.reads.is_empty(),
                "data packages cannot execute code"
            )
        }
        let mut resources = BTreeMap::new();
        for (path, bytes) in files {
            let decl = h.resources.get(&path).context("undeclared resource")?;
            ensure!(
                digest(&bytes) == decl.sha256,
                "resource digest mismatch: {path}"
            );
            if decl.access != Access::Display {
                json::parse(&bytes)?;
            }
            resources.insert(
                path,
                Resource {
                    access: decl.access,
                    bytes: bytes.into(),
                },
            );
        }
        let reads = std::mem::take(&mut h.reads);
        for (alias, r) in &reads {
            let on = r.on();
            ensure!(
                id(alias)
                    && !on.is_empty()
                    && on.len() <= 7
                    && on.iter().collect::<BTreeSet<_>>().len() == on.len()
                    && on.iter().all(|op| op
                        .strip_prefix("query:")
                        .is_some_and(|name| h.queries.iter().any(|q| q.name == name))
                        || matches!(
                            op.as_str(),
                            "init"
                                | "query"
                                | "command"
                                | "on_step"
                                | "on_event"
                                | "validate_state"
                                | "validate_event"
                        )),
                "invalid resource binding"
            );
            match r {
                ResourceRead::Service { service, .. } => ensure!(
                    h.package_format == 3 && h.services.requires.contains_key(service),
                    "resource service must be a required format 3 dependency"
                ),
                ResourceRead::Path { package, path, .. } => {
                    ensure!(resource_path(path), "invalid resource path");
                    if *package == h.id {
                        ensure!(
                            resources
                                .get(path)
                                .is_some_and(|f| f.access != Access::Display),
                            "missing local simulation resource"
                        )
                    } else {
                        ensure!(
                            h.requires.iter().any(|d| d.id == *package),
                            "resource provider must be a pinned dependency"
                        )
                    }
                }
            }
        }
        let command_services = std::mem::take(&mut h.command_services);
        ensure!(
            command_services.iter().all(|(name, service)| h
                .services
                .provides
                .contains_key(service)
                && h.commands.iter().any(|c| &c.name == name)),
            "command_services must map declared commands to provided services"
        );
        let ui_report = role == Role::Mode || h.capabilities.iter().any(|c| c == "ui_report");
        ensure!(
            !ui_report
                || h.queries
                    .iter()
                    .any(|q| q.name == "report" && q.schema == 1),
            "ui_report requires report v1"
        );
        let exports = std::mem::take(&mut h.exports);
        let format = h.package_format;
        let rng = h.capabilities.iter().any(|c| c == "random");
        let panel = h.panel.clone();
        let name = h.name.clone();
        let tag = h.tag.clone();
        let meta = h.manifest()?;
        if let Some(ui) = &panel {
            ui.validate(&meta)?;
        }
        let mut identity = json!({"adapter":"wgss.wasm","adapter_api":1,"wasm_abi":1,"profile":PROFILE,"execution_policy":POLICY,"manifest_sha256":digest(&raw),"wasm_sha256":code.as_deref().map(digest)});
        if format >= 2 {
            identity["package_format"] = serde_json::json!(format);
            identity["kind"] = serde_json::json!(match (code.is_some(), resources.is_empty()) {
                (false, _) => "data",
                (true, true) => "code",
                _ => "mixed",
            });
        }
        Ok(Self {
            role,
            command_services,
            ui_report,
            exports,
            meta,
            panel,
            name,
            tag,
            identity,
            code,
            resources,
            reads,
            rng,
        })
    }
    pub fn compile(&self) -> Result<Option<wasmi::Module>> {
        self.code
            .as_deref()
            .map(|c| engine::compile(c, self.rng))
            .transpose()
    }
}

#[cfg(test)]
mod composition;

#[test]
fn service_declarations_checked_at_package_boundary() {
    use serde_json::json;
    let mut raw: Value = serde_json::from_str(include_str!("../../../sdk/counter.json")).unwrap();
    let parse =
        |v: &Value| -> Result<Manifest> { serde_json::from_value::<Header>(v.clone())?.manifest() };
    assert_eq!(parse(&raw).unwrap().services, Services::default());
    let many: BTreeMap<_, _> = (0..=DECLARATIONS)
        .map(|i| (format!("stock{i}"), 1))
        .collect();
    for services in [
        json!({"provides":{"stock":0}}),
        json!({"optional":{"Invalid":1}}),
        json!({"provides":many}),
        json!({"conflicts":["example.counter"]}),
        json!({"conflicts":["a","a"]}),
        json!({"subscribes":[{"service":"inventory","name":"changed","schema":1}]}),
        json!({"unknown":{}}),
    ] {
        raw["services"] = services;
        assert!(parse(&raw).is_err(), "{}", raw["services"]);
    }
}

#[test]
fn panel_requires_explicit_capability_and_local_schema_one_operations() {
    let raw: Value =
        serde_json::from_str(include_str!("../../../sdk/education/education.json")).unwrap();
    for (path, bad) in [
        ("/capabilities", serde_json::json!([])),
        ("/panel/slot", "other".into()),
        ("/panel/query", "foreign".into()),
        ("/panel/action/command", "foreign".into()),
        ("/queries/0/schema", 2.into()),
    ] {
        let mut edited = raw.clone();
        *edited.pointer_mut(path).unwrap() = bad;
        let header: Header = serde_json::from_value(edited).unwrap();
        let panel = header.panel.clone().unwrap();
        assert!(header.manifest().and_then(|m| panel.validate(&m)).is_err());
    }
}

#[test]
fn district_panels_only_describe_local_operations() {
    let mut raw: Value =
        serde_json::from_str(include_str!("../../../sdk/education/education.json")).unwrap();
    let label = serde_json::json!({"zh":"拨款","en":"Fund"});
    raw["panel"]["district"] = serde_json::json!({
        "title":label, "query":"report",
        "metrics":[{"field":"seats","label":label,"index":0}],
        "action":{"scope":"region","target":"district","input":"units","value":"funds",
            "command":"fund","field":label,"label":label,"success":label,"min":0,"max":20}
    });
    let valid = |data: Value| -> Result<()> {
        let h = serde_json::from_value::<Header>(data)?;
        let panel = h.panel.clone().unwrap();
        panel.validate(&h.manifest()?)
    };
    valid(raw.clone()).unwrap();
    for (path, value) in [
        ("/query", "foreign".into()),
        ("/action/command", "foreign".into()),
        ("/action/scope", "other".into()),
        ("/action/input", "district".into()),
        ("/action/min", 21.into()),
        ("/metrics/0/index", 64.into()),
        ("/metrics/0/field", "some.path".into()),
    ] {
        let mut bad = raw.clone();
        *bad["panel"]["district"].pointer_mut(path).unwrap() = value;
        assert!(valid(bad).is_err(), "{path}");
    }
    raw["panel"]["district"]["action"]["module_id"] = "other".into();
    assert!(valid(raw).is_err());
}

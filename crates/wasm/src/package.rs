use crate::{engine, json, policy::*};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
};
use wgss_kernel_api::{API, Manifest};

// ZIP32, two contiguous root files. No extraction to attacker-named paths.
// Cross-check the central directory against both local headers before use.
fn u16_at(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize
}
fn u32_at(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn entries(b: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
    ensure!((22..=ZIP).contains(&b.len()), "ZIP size");
    let (body, end) = b.split_at(b.len() - 22);
    ensure!(
        &end[..4] == b"PK\x05\x06"
            && u32_at(end, 4) == 0
            && u16_at(end, 8) == 2
            && u16_at(end, 10) == 2
            && u16_at(end, 20) == 0,
        "expected two ZIP32 entries"
    );
    let offset = u32_at(end, 16);
    ensure!(
        body.len().checked_sub(offset) == Some(u32_at(end, 12)),
        "central directory"
    );
    let (files, mut dir) = body.split_at(offset);
    let mut out = BTreeMap::new();
    let mut ranges = vec![];
    for _ in 0..2 {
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
        let limit = match name {
            b"manifest.json" => MANIFEST,
            b"plugin.wasm" => CODE,
            _ => bail!("unexpected ZIP path"),
        };
        let size = u32_at(dir, 24);
        ensure!(
            size <= limit && !out.contains_key(name),
            "duplicate or oversized entry"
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
        out.insert(name, bytes);
        dir = dir
            .get(46 + name.len() + u16_at(dir, 30) + u16_at(dir, 32)..)
            .context("directory length")?;
    }
    ranges.sort();
    ensure!(
        dir.is_empty() && ranges[0].0 == 0 && ranges[0].1 == ranges[1].0 && ranges[1].1 == offset,
        "overlap or hidden entries"
    );
    Ok((
        out.remove(b"manifest.json".as_slice()).unwrap(),
        out.remove(b"plugin.wasm".as_slice()).unwrap(),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    package_format: u32,
    id: String,
    name: String,
    version: String,
    kernel_api: u32,
    wasm_abi: u32,
    profile: String,
    state_schema: u32,
    entry: String,
    requires: Vec<Dependency>,
    commands: Vec<Declaration>,
    queries: Vec<Declaration>,
    publishes: Vec<Declaration>,
    subscribes: Vec<Subscription>,
    updates: bool,
    capabilities: Vec<String>,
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
impl Header {
    fn manifest(self) -> Result<Manifest> {
        ensure!(
            self.package_format == 1
                && self.kernel_api == API
                && self.wasm_abi == 1
                && self.profile == PROFILE
                && self.entry == "plugin.wasm",
            "unsupported package, API, ABI, profile or entry"
        );
        ensure!(
            id(&self.id) && valid(&self.name) && valid(&self.version) && self.state_schema > 0,
            "invalid manifest identity"
        );
        semver::Version::parse(&self.version)?;
        ensure!(
            self.capabilities.is_empty() || self.capabilities == ["random"],
            "invalid capabilities"
        );
        ensure!(
            self.requires.len()
                + self.commands.len()
                + self.queries.len()
                + self.publishes.len()
                + self.subscribes.len()
                <= DECLARATIONS,
            "declaration limit"
        );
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
    pub meta: Manifest,
    pub name: String,
    pub identity: Value,
    code: Vec<u8>,
    rng: bool,
}
impl Package {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let (raw, code) = entries(bytes)?;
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
        let h: Header = serde_json::from_value(v)?;
        let rng = !h.capabilities.is_empty();
        let name = h.name.clone();
        let meta = h.manifest()?;
        let identity = json!({"adapter":"wgss.wasm","adapter_api":1,"wasm_abi":1,"profile":PROFILE,"execution_policy":POLICY,"manifest_sha256":digest(&raw),"wasm_sha256":digest(&code)});
        Ok(Self {
            meta,
            name,
            identity,
            code,
            rng,
        })
    }
    pub fn compile(&self) -> Result<wasmi::Module> {
        engine::compile(&self.code, self.rng)
    }
}

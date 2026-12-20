//! Data-only contributions. No guest-provided markup, targets, scripts or URLs.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use wgss_kernel_api::Manifest;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    zh: String,
    en: String,
}
impl Label {
    fn valid(&self) -> bool {
        [&self.zh, &self.en]
            .into_iter()
            .all(|s| !s.trim().is_empty() && s.len() <= 120 && !s.chars().any(char::is_control))
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub command: String,
    label: Label,
    field: Label,
    success: Label,
    #[serde(default)]
    errors: std::collections::BTreeMap<String, Label>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DistrictMetric {
    field: String,
    index: Option<u8>,
    #[serde(default)]
    owner_only: bool,
    label: Label,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Scope {
    Region,
    Owner,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DistrictAction {
    command: String,
    scope: Scope,
    target: String,
    input: String,
    value: String,
    min: u32,
    max: u32,
    label: Label,
    field: Label,
    success: Label,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct District {
    query: String,
    title: Label,
    metrics: Vec<DistrictMetric>,
    action: Option<DistrictAction>,
}

fn field_name(key: &str) -> bool {
    (1..=40).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b == b'_' || b.is_ascii_digit())
}

impl District {
    fn validate(&self, m: &Manifest) -> Result<()> {
        ensure!(
            self.title.valid() && m.queries.contains(&(self.query.clone(), 1)),
            "invalid district query or title"
        );
        ensure!(
            (1..=16).contains(&self.metrics.len())
                && self.metrics.iter().all(|v| field_name(&v.field)
                    && v.index.is_none_or(|i| i < 64)
                    && v.label.valid()),
            "invalid district metrics"
        );
        if let Some(a) = &self.action {
            ensure!(
                m.commands.contains(&(a.command.clone(), 1))
                    && field_name(&a.target)
                    && field_name(&a.input)
                    && field_name(&a.value)
                    && a.input != a.target
                    && a.min <= a.max
                    && a.label.valid()
                    && a.field.valid()
                    && a.success.valid(),
                "invalid district action"
            );
        }
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    slot: String,
    title: Label,
    pub query: String,
    metrics: std::collections::BTreeMap<String, Label>,
    pub action: Option<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    district: Option<District>,
}
impl Panel {
    pub fn validate(&self, m: &Manifest) -> Result<()> {
        ensure!(
            self.slot == "decision"
                && self.title.valid()
                && m.queries.contains(&(self.query.clone(), 1)),
            "invalid panel slot, title or query"
        );
        ensure!(
            (1..=8).contains(&self.metrics.len())
                && self.metrics.iter().all(|(k, v)| (1..=40).contains(&k.len())
                    && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                    && v.valid()),
            "invalid panel metrics"
        );
        if let Some(a) = &self.action {
            ensure!(
                m.commands.contains(&(a.command.clone(), 1))
                    && a.label.valid()
                    && a.field.valid()
                    && a.success.valid()
                    && a.errors.len() <= 8
                    && a.errors.values().all(Label::valid),
                "invalid panel action"
            );
        }
        if let Some(district) = &self.district {
            district.validate(m)?;
        }
        Ok(())
    }
}

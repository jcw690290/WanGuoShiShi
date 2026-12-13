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
pub struct Panel {
    slot: String,
    title: Label,
    pub query: String,
    metrics: std::collections::BTreeMap<String, Label>,
    pub action: Option<Action>,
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
        Ok(())
    }
}

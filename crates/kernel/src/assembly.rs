use super::*;
use std::collections::BTreeSet;

fn visit<'a>(
    id: &'a str,
    all: &'a BTreeMap<String, Manifest>,
    path: &mut Vec<&'a str>,
    order: &mut Vec<String>,
) -> Result<()> {
    if order.iter().any(|x| x == id) {
        return Ok(());
    }
    let cycle = path.contains(&id);
    path.push(id);
    if cycle {
        return Err(invalid(id, "cycle", path.join(" -> ")));
    }
    for (dep, version) in &all[id].requires {
        if all.get(dep).is_none_or(|entry| &entry.version != version) {
            return Err(invalid(
                id,
                "dependency",
                format!("{} -> {dep} requires ={version}", path.join(" -> ")),
            ));
        }
        visit(dep, all, path, order)?;
    }
    path.pop();
    order.push(id.into());
    Ok(())
}
struct Plan {
    pub manifests: BTreeMap<String, Manifest>,
    pub order: Vec<String>,
    pub services: Option<ServiceLock>,
}

pub fn assemble(
    modules: Modules,
    p: &Profile,
) -> Result<(Registry, Vec<String>, Option<ServiceLock>)> {
    let entries: Vec<_> = modules.into_iter().map(|m| (m.manifest(), m)).collect();
    let mut plan = plan(entries.iter().map(|(meta, _)| meta.clone()), p)?;
    let all = entries
        .into_iter()
        .map(|(meta, module)| {
            let resolved = plan.manifests.remove(&meta.id).unwrap();
            (
                meta.id,
                Entry {
                    meta: resolved,
                    module,
                },
            )
        })
        .collect();
    Ok((all, plan.order, plan.services))
}

/// Validate metadata and return dependency order without constructing modules.
pub fn validate_profile(
    manifests: impl IntoIterator<Item = Manifest>,
    p: &Profile,
) -> Result<Vec<String>> {
    Ok(resolve_profile(manifests, p)?.0)
}

/// Resolve dependencies before the host injects resources into new modules.
/// Uses exactly the same service selection as session creation and restoration.
pub fn resolve_profile(
    manifests: impl IntoIterator<Item = Manifest>,
    p: &Profile,
) -> Result<(Vec<String>, Option<ServiceLock>)> {
    let plan = plan(manifests, p)?;
    Ok((plan.order, plan.services))
}

fn plan(manifests: impl IntoIterator<Item = Manifest>, p: &Profile) -> Result<Plan> {
    let mut all = BTreeMap::new();
    for meta in manifests {
        let id = meta.id.clone();
        if meta.kernel_api != API
            || meta.version.is_empty()
            || meta.state_schema == 0
            || id.split('.').any(str::is_empty)
        {
            return Err(invalid(
                &id,
                "manifest",
                "invalid identity or API/schema version",
            ));
        }
        if all.insert(id.clone(), meta).is_some() {
            return Err(invalid(&id, "duplicate", &id));
        }
    }
    if let Some(id) = all
        .keys()
        .find(|id| !p.config.contains_key(*id))
        .or_else(|| p.config.keys().find(|id| !all.contains_key(*id)))
    {
        return Err(invalid(
            id,
            "profile",
            "configured and supplied modules differ",
        ));
    }
    let mut services = services::bind(&mut all, p)?;
    let mut order = vec![];
    for (id, e) in &all {
        visit(id, &all, &mut vec![], &mut order)?;
        let m = e;
        for messages in [&m.commands, &m.queries, &m.publishes] {
            let mut unique = BTreeSet::new();
            for (name, v) in messages {
                if name.is_empty() || *v == 0 || !unique.insert(name) {
                    return Err(invalid(id, "declaration", name));
                }
            }
        }
        let mut unique = BTreeSet::new();
        for (src, name, v) in &m.subscribes {
            if !unique.insert((src, name))
                || !all
                    .get(src)
                    .is_some_and(|e| e.publishes.contains(&(name.clone(), *v)))
            {
                return Err(invalid(id, "subscription", format!("{src}.{name} v{v}")));
            }
        }
    }
    let mut remaining: BTreeSet<_> = all
        .iter()
        .filter(|(_, e)| e.updates)
        .map(|(id, _)| id)
        .collect();
    for id in &p.update_order {
        if !remaining.remove(id) {
            return Err(invalid(id, "update_order", "duplicate or unexpected"));
        }
    }
    if let Some(id) = remaining.first() {
        return Err(invalid(id, "update_order", "missing"));
    }
    if let Some(lock) = &mut services {
        lock.init_order = order.clone();
    }
    Ok(Plan {
        manifests: all,
        order,
        services,
    })
}

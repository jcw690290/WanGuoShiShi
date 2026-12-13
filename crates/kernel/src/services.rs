use super::*;
use std::collections::BTreeSet;

pub fn validate_services(id: &str, s: &Services) -> Result<()> {
    let invalid_decl = |reason: String| invalid(id, "service_declaration", reason);
    for (name, version) in s.provides.iter().chain(&s.requires).chain(&s.optional) {
        if name.split('.').any(str::is_empty) || *version == 0 {
            return Err(invalid_decl(format!("invalid service {name} v{version}")));
        }
    }
    if let Some(name) = s.requires.keys().find(|n| s.optional.contains_key(*n)) {
        return Err(invalid_decl(format!(
            "{name} is both required and optional"
        )));
    }
    let mut conflicts = BTreeSet::new();
    for target in &s.conflicts {
        if target == id || target.is_empty() || !conflicts.insert(target) {
            return Err(invalid_decl(format!(
                "invalid or duplicate conflict {target}"
            )));
        }
    }
    let mut subscriptions = BTreeSet::new();
    for sub in &s.subscribes {
        if (!s.requires.contains_key(&sub.service) && !s.optional.contains_key(&sub.service))
            || sub.name.is_empty()
            || sub.schema == 0
            || !subscriptions.insert((&sub.service, &sub.name))
        {
            return Err(invalid_decl(format!(
                "invalid or duplicate subscription {}.{}",
                sub.service, sub.name
            )));
        }
    }
    Ok(())
}

/// Resolve once per session, before init. Materialize service edges into the
/// same exact dependencies and source-specific subscriptions as ordinary edges.
pub fn bind(all: &mut BTreeMap<String, Manifest>, p: &Profile) -> Result<Option<ServiceLock>> {
    let mut candidates: BTreeMap<String, Vec<ServiceBinding>> = BTreeMap::new();
    let mut active = false;
    for (id, m) in all.iter() {
        let s = &m.services;
        if s == &Services::default() {
            continue;
        }
        active = true;
        validate_services(id, s)?;
        if let Some(target) = s.conflicts.iter().find(|target| all.contains_key(*target)) {
            return Err(invalid(
                id,
                "conflict",
                format!("{id} conflicts with {target}"),
            ));
        }
        for (name, &version) in &s.provides {
            candidates
                .entry(name.clone())
                .or_default()
                .push(ServiceBinding {
                    provider: id.clone(),
                    version,
                });
        }
    }
    if let Some((name, id)) = p
        .providers
        .iter()
        .find(|(name, _)| !candidates.contains_key(*name))
    {
        return Err(invalid(id, "provider", format!("no provider for {name}")));
    }
    if !active {
        return Ok(None);
    }
    let mut lock = ServiceLock::default();
    for (name, options) in candidates {
        let choice = match p.providers.get(&name) {
            Some(id) => options
                .iter()
                .find(|item| item.provider == *id)
                .ok_or_else(|| invalid(id, "provider", format!("{id} does not provide {name}")))?,
            None if options.len() == 1 => &options[0],
            None => {
                return Err(invalid(
                    "kernel",
                    "ambiguous_provider",
                    format!("select provider for {name}: {options:?}"),
                ));
            }
        };
        lock.bindings.insert(name, choice.clone());
    }
    let versions: BTreeMap<_, _> = all
        .iter()
        .map(|(id, m)| (id.clone(), m.version.clone()))
        .collect();
    for (id, m) in all.iter_mut() {
        let s = &m.services;
        for (name, &version) in s.requires.iter().chain(&s.optional) {
            let selected = lock.bindings.get(name);
            let Some(binding) = selected.filter(|b| b.version == version) else {
                if s.optional.contains_key(name) {
                    lock.unavailable
                        .entry(id.clone())
                        .or_default()
                        .insert(name.clone(), version);
                    continue;
                }
                let reason = match selected {
                    Some(b) => format!("{} provides v{}", b.provider, b.version),
                    None => "no provider".into(),
                };
                return Err(invalid(
                    id,
                    "service_dependency",
                    format!("{id} -> {name} v{version}: {reason}"),
                ));
            };
            let provider = &binding.provider;
            if !m.requires.iter().any(|(dep, _)| dep == provider) {
                m.requires
                    .push((provider.clone(), versions[provider].clone()));
            }
            for sub in s.subscribes.iter().filter(|sub| sub.service == *name) {
                m.subscribes
                    .push((provider.clone(), sub.name.clone(), sub.schema));
            }
        }
    }
    Ok(Some(lock))
}

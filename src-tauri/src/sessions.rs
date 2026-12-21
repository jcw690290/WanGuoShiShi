//! The experiment and the game share the installed catalog, never mutable state.
use wgss_wasm::Runtime;

#[derive(Default)]
pub(super) struct Sessions {
    pub active: Option<Runtime>,
    suspended: Option<Runtime>,
    pub lab: bool,
}

impl Sessions {
    pub fn switch(&mut self, lab: bool) {
        if lab != self.lab {
            std::mem::swap(&mut self.active, &mut self.suspended);
            self.lab = lab;
        }
    }

    pub fn using(&self, id: &str, version: &str) -> Option<&Runtime> {
        self.active
            .iter()
            .chain(&self.suspended)
            .find(|s| s.versions().get(id).is_some_and(|v| v == version))
    }

    // Old game slots stay in place. An explicit lab import reads a copy of
    // slot 1. A subsequent lab save always targets the lab's own file.
    pub fn filename(&self, smoke: bool, index: usize, import: bool) -> Option<String> {
        if import && (!self.lab || index != 1) {
            return None;
        }
        let prefix = match (smoke, self.lab && !import) {
            (false, false) => "session",
            (false, true) => "lab",
            (true, false) => "smoke",
            (true, true) => "smoke-lab",
        };
        match index {
            1 => Some(format!("{prefix}.json")),
            2..=3 => Some(format!("{prefix}-{index}.json")),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_preserves_the_inactive_game_and_its_packages() {
        let tmp = tempfile::tempdir().unwrap();
        let catalog = wgss_wasm::Catalog::open(tmp.path(), wgss_kernel_lab::builtins()).unwrap();
        let profile = wgss_kernel_lab::profile(false);
        let id = profile.update_order[0].clone();
        let versions = [(id.clone(), "0.1.0".to_owned())].into();
        let mut sessions = Sessions::default();
        let mut game = catalog.create(profile.clone(), &versions).unwrap();
        game.step().unwrap();
        sessions.active = Some(game);
        sessions.switch(true);
        assert!(sessions.active.is_none());
        assert!(sessions.using(&id, "0.1.0").is_some());
        sessions.active = Some(catalog.create(profile, &versions).unwrap());
        sessions.switch(true);
        assert_eq!(sessions.active.as_ref().unwrap().completed(), 0);
        sessions.switch(false);
        assert_eq!(sessions.active.as_ref().unwrap().completed(), 1);
        sessions.active = None;
        sessions.switch(true);
        assert_eq!(sessions.active.as_ref().unwrap().completed(), 0);
    }

    #[test]
    fn checkpoint_names_are_disjoint_and_keep_legacy_slots() {
        let mut sessions = Sessions::default();
        assert_eq!(sessions.filename(false, 1, false).unwrap(), "session.json");
        assert_eq!(
            sessions.filename(false, 3, false).unwrap(),
            "session-3.json"
        );
        assert!(sessions.filename(false, 1, true).is_none());
        sessions.switch(true);
        assert_eq!(sessions.filename(false, 1, false).unwrap(), "lab.json");
        assert_eq!(sessions.filename(false, 1, true).unwrap(), "session.json");
        assert_eq!(sessions.filename(true, 1, false).unwrap(), "smoke-lab.json");
        assert!(sessions.filename(false, 0, false).is_none());
        assert!(sessions.filename(false, 4, false).is_none());
        assert!(sessions.filename(false, 2, true).is_none());
    }
}

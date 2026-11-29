use std::collections::HashMap;

use crate::config::ShortcutConfig;
use crate::json::{arr, obj, s, Value};

/// Actions sûres exécutables par injection clavier.
/// Seules ces actions peuvent apparaître dans la liste blanche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    MediaPlayPause,
    MediaNext,
    MediaPrev,
    VolumeUp,
    VolumeDown,
    Mute,
    Copy,
    Paste,
    Undo,
    Find,
    NewTab,
    CloseTab,
    NextSlide,
    PrevSlide,
    StartSlideshow,
    EndSlideshow,
    LaserPointer,
    LockSession,
    ScreenOff,
}

impl Action {
    pub fn from_name(name: &str) -> Option<Action> {
        Some(match name {
            "media_play_pause" => Action::MediaPlayPause,
            "media_next" => Action::MediaNext,
            "media_prev" => Action::MediaPrev,
            "volume_up" => Action::VolumeUp,
            "volume_down" => Action::VolumeDown,
            "mute" => Action::Mute,
            "copy" => Action::Copy,
            "paste" => Action::Paste,
            "undo" => Action::Undo,
            "find" => Action::Find,
            "new_tab" => Action::NewTab,
            "close_tab" => Action::CloseTab,
            "next_slide" => Action::NextSlide,
            "prev_slide" => Action::PrevSlide,
            "start_slideshow" => Action::StartSlideshow,
            "end_slideshow" => Action::EndSlideshow,
            "laser_pointer" => Action::LaserPointer,
            "lock_session" => Action::LockSession,
            "screen_off" => Action::ScreenOff,
            _ => return None,
        })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Action::MediaPlayPause => "media_play_pause",
            Action::MediaNext => "media_next",
            Action::MediaPrev => "media_prev",
            Action::VolumeUp => "volume_up",
            Action::VolumeDown => "volume_down",
            Action::Mute => "mute",
            Action::Copy => "copy",
            Action::Paste => "paste",
            Action::Undo => "undo",
            Action::Find => "find",
            Action::NewTab => "new_tab",
            Action::CloseTab => "close_tab",
            Action::NextSlide => "next_slide",
            Action::PrevSlide => "prev_slide",
            Action::StartSlideshow => "start_slideshow",
            Action::EndSlideshow => "end_slideshow",
            Action::LaserPointer => "laser_pointer",
            Action::LockSession => "lock_session",
            Action::ScreenOff => "screen_off",
        }
    }

    pub fn all() -> &'static [Action] {
        &[
            Action::MediaPlayPause,
            Action::MediaNext,
            Action::MediaPrev,
            Action::VolumeUp,
            Action::VolumeDown,
            Action::Mute,
            Action::Copy,
            Action::Paste,
            Action::Undo,
            Action::Find,
            Action::NewTab,
            Action::CloseTab,
            Action::NextSlide,
            Action::PrevSlide,
            Action::StartSlideshow,
            Action::EndSlideshow,
            Action::LaserPointer,
            Action::LockSession,
            Action::ScreenOff,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct Shortcut {
    pub id: String,
    pub profile: String,
    pub action: Action,
}

impl Shortcut {
    pub fn to_json(&self) -> Value {
        obj(vec![
            ("id", s(&self.id)),
            ("profile", s(&self.profile)),
            ("action", s(self.action.name())),
        ])
    }
}

/// Liste blanche des raccourcis : le client ne peut envoyer qu'une clé déclarée ici.
#[derive(Debug, Clone, Default)]
pub struct Whitelist {
    shortcuts: HashMap<String, Shortcut>,
}

impl Whitelist {
    pub fn from_config(configs: &[ShortcutConfig]) -> Whitelist {
        let mut shortcuts = HashMap::new();
        for sc in configs {
            if let Some(action) = Action::from_name(&sc.action) {
                shortcuts.insert(
                    sc.id.clone(),
                    Shortcut {
                        id: sc.id.clone(),
                        profile: sc.profile.clone(),
                        action,
                    },
                );
            }
        }
        Whitelist { shortcuts }
    }

    pub fn get(&self, id: &str) -> Option<&Shortcut> {
        self.shortcuts.get(id)
    }

    pub fn all(&self) -> Vec<&Shortcut> {
        let mut list: Vec<&Shortcut> = self.shortcuts.values().collect();
        list.sort_by(|a, b| a.profile.cmp(&b.profile).then(a.id.cmp(&b.id)));
        list
    }

    pub fn to_json(&self) -> Value {
        obj(vec![(
            "shortcuts",
            arr(self.all().into_iter().map(|s| s.to_json()).collect()),
        )])
    }

    pub fn len(&self) -> usize {
        self.shortcuts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shortcuts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn base_shortcut(id: &str, action: &str) -> ShortcutConfig {
        ShortcutConfig {
            id: id.to_string(),
            profile: "media".to_string(),
            action: action.to_string(),
        }
    }

    #[test]
    fn action_from_name_couvre_toutes_les_actions() {
        for action in Action::all() {
            assert_eq!(Action::from_name(action.name()), Some(*action));
        }
        assert_eq!(Action::from_name("shutdown"), None);
        assert_eq!(Action::from_name(""), None);
    }

    // Un test unitaire par entrée de la liste blanche (règle AGENTS.md) :
    // toute entrée ajoutée à config/default.toml doit avoir son test ici.
    macro_rules! test_entree_whitelist {
        ($nom:ident, $id:expr, $action:expr) => {
            #[test]
            fn $nom() {
                let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config/default.toml");
                let config =
                    crate::config::Config::load(Path::new(path)).expect("default.toml valide");
                let wl = Whitelist::from_config(&config.input.shortcuts);
                let s = wl
                    .get($id)
                    .unwrap_or_else(|| panic!("entrée absente de la liste blanche: {}", $id));
                assert_eq!(s.action, $action, "action de {}", $id);
                assert!(!s.profile.trim().is_empty(), "profil de {}", $id);
            }
        };
    }

    // Profil média
    test_entree_whitelist!(
        entree_media_play_pause,
        "media.play_pause",
        Action::MediaPlayPause
    );
    test_entree_whitelist!(entree_media_next, "media.next", Action::MediaNext);
    test_entree_whitelist!(entree_media_prev, "media.prev", Action::MediaPrev);
    test_entree_whitelist!(entree_media_volume_up, "media.volume_up", Action::VolumeUp);
    test_entree_whitelist!(
        entree_media_volume_down,
        "media.volume_down",
        Action::VolumeDown
    );
    test_entree_whitelist!(entree_media_mute, "media.mute", Action::Mute);
    // Profil présentation
    test_entree_whitelist!(
        entree_presentation_next_slide,
        "presentation.next_slide",
        Action::NextSlide
    );
    test_entree_whitelist!(
        entree_presentation_prev_slide,
        "presentation.prev_slide",
        Action::PrevSlide
    );
    test_entree_whitelist!(
        entree_presentation_start_slideshow,
        "presentation.start_slideshow",
        Action::StartSlideshow
    );
    test_entree_whitelist!(
        entree_presentation_end_slideshow,
        "presentation.end_slideshow",
        Action::EndSlideshow
    );
    test_entree_whitelist!(
        entree_presentation_laser_pointer,
        "presentation.laser_pointer",
        Action::LaserPointer
    );
    // Profil productivité
    test_entree_whitelist!(entree_productivity_copy, "productivity.copy", Action::Copy);
    test_entree_whitelist!(
        entree_productivity_paste,
        "productivity.paste",
        Action::Paste
    );
    test_entree_whitelist!(entree_productivity_undo, "productivity.undo", Action::Undo);
    test_entree_whitelist!(entree_productivity_find, "productivity.find", Action::Find);
    test_entree_whitelist!(
        entree_productivity_new_tab,
        "productivity.new_tab",
        Action::NewTab
    );
    test_entree_whitelist!(
        entree_productivity_close_tab,
        "productivity.close_tab",
        Action::CloseTab
    );
    // Profil système (sûrs uniquement)
    test_entree_whitelist!(
        entree_system_lock_session,
        "system.lock_session",
        Action::LockSession
    );
    test_entree_whitelist!(
        entree_system_screen_off,
        "system.screen_off",
        Action::ScreenOff
    );

    #[test]
    fn profil_system_limite_aux_actions_sures() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config/default.toml");
        let config = crate::config::Config::load(Path::new(path)).expect("default.toml valide");
        let wl = Whitelist::from_config(&config.input.shortcuts);
        let system_actions: Vec<Action> = wl
            .all()
            .into_iter()
            .filter(|s| s.profile == "system")
            .map(|s| s.action)
            .collect();
        assert_eq!(system_actions, vec![Action::LockSession, Action::ScreenOff]);
    }

    #[test]
    fn whitelist_rejette_les_ids_inconnus() {
        let wl = Whitelist::from_config(&[base_shortcut("media.play_pause", "media_play_pause")]);
        assert!(wl.get("system.shutdown").is_none());
        assert!(wl.get("").is_none());
        assert!(wl.get("MEDIA.PLAY_PAUSE").is_none());
    }

    #[test]
    fn chaque_entree_du_default_toml_est_dans_la_whitelist() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/config/default.toml");
        let config = crate::config::Config::load(Path::new(path)).expect("default.toml valide");
        let wl = Whitelist::from_config(&config.input.shortcuts);
        for sc in &config.input.shortcuts {
            let found = wl
                .get(&sc.id)
                .expect("chaque entrée du TOML doit être résoluble");
            assert_eq!(found.profile, sc.profile);
            assert_eq!(found.action.name(), sc.action);
        }
    }
}

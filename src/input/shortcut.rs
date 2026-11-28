use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::config::ShortcutConfig;

/// Actions sûres exécutables par injection clavier.
/// Seules ces actions peuvent apparaître dans la liste blanche.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shortcut {
    pub id: String,
    pub profile: String,
    pub action: Action,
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

    #[test]
    fn whitelist_resout_chaque_raccourci_de_base() {
        let configs = vec![
            base_shortcut("media.play_pause", "media_play_pause"),
            base_shortcut("media.next", "media_next"),
            base_shortcut("media.prev", "media_prev"),
            base_shortcut("volume.up", "volume_up"),
            base_shortcut("volume.down", "volume_down"),
        ];
        let wl = Whitelist::from_config(&configs);
        assert_eq!(wl.len(), 5);
        assert_eq!(
            wl.get("media.play_pause").map(|s| s.action),
            Some(Action::MediaPlayPause)
        );
        assert_eq!(
            wl.get("media.next").map(|s| s.action),
            Some(Action::MediaNext)
        );
        assert_eq!(
            wl.get("media.prev").map(|s| s.action),
            Some(Action::MediaPrev)
        );
        assert_eq!(
            wl.get("volume.up").map(|s| s.action),
            Some(Action::VolumeUp)
        );
        assert_eq!(
            wl.get("volume.down").map(|s| s.action),
            Some(Action::VolumeDown)
        );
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

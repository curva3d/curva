//! The keys for Curva's commands, which the active profile sets (#489, step 2). Curva's own
//! profile has the keys the code took before profiles existed, so nothing changes until a profile
//! says otherwise. The keys that are not commands (the command line's, the gumball's, the
//! selection menu's and the interface size's) are still in code.

use eframe::egui;
use serde::{Deserialize, Serialize};

/// What a key does, for the keys a profile can set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Undo,
    Redo,
    /// Back to the view before, as Alt+Z, or Home.
    ViewBack,
    /// On to the view after, as Alt+Shift+Z, or End.
    ViewAhead,
    Save,
    SaveAs,
    Open,
    New,
    /// Opens Settings.
    Settings,
    Copy,
    Cut,
    Paste,
    SelectAll,
}

/// Every action, in the order the settings file lists them.
pub const ACTIONS: [Action; 13] = [
    Action::Undo,
    Action::Redo,
    Action::ViewBack,
    Action::ViewAhead,
    Action::Save,
    Action::SaveAs,
    Action::Open,
    Action::New,
    Action::Settings,
    Action::Copy,
    Action::Cut,
    Action::Paste,
    Action::SelectAll,
];

/// One key with its modifiers, named as egui names it: `"Z"`, `"Comma"`, `"Home"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    /// Ctrl on Windows and Linux, Cmd on macOS.
    #[serde(default)]
    pub command: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    pub key: String,
}

/// The shortcuts one action takes: several are allowed, and an empty list takes no key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRule {
    pub action: Action,
    pub shortcuts: Vec<Shortcut>,
}

impl Shortcut {
    /// The shortcut as egui takes it, or `None` when egui does not know the key's name.
    fn to_egui(&self) -> Option<egui::KeyboardShortcut> {
        let modifiers = egui::Modifiers {
            alt: self.alt,
            shift: self.shift,
            command: self.command,
            ..egui::Modifiers::NONE
        };
        Some(egui::KeyboardShortcut::new(
            modifiers,
            egui::Key::from_name(&self.key)?,
        ))
    }
}

/// Curva's own keys: the ones the code took before profiles.
pub fn curva_keys() -> Vec<KeyRule> {
    ACTIONS
        .iter()
        .map(|&action| KeyRule {
            action,
            shortcuts: curva_shortcuts(action),
        })
        .collect()
}

/// The keys Curva takes for `action` in its own profile, in the order the code takes them.
fn curva_shortcuts(action: Action) -> Vec<Shortcut> {
    // Each as (key, command, shift, alt).
    let list: &[(&str, bool, bool, bool)] = match action {
        Action::Undo => &[("Z", true, false, false)],
        Action::Redo => &[("Z", true, true, false), ("Y", true, false, false)],
        // Rhino's own keys for them too, Home and End.
        Action::ViewBack => &[("Z", false, false, true), ("Home", false, false, false)],
        Action::ViewAhead => &[("Z", false, true, true), ("End", false, false, false)],
        Action::Save => &[("S", true, false, false)],
        Action::SaveAs => &[("S", true, true, false)],
        Action::Open => &[("O", true, false, false)],
        Action::New => &[("N", true, false, false)],
        Action::Settings => &[("Comma", true, false, false)],
        Action::Copy => &[("C", true, false, false)],
        Action::Cut => &[("X", true, false, false)],
        Action::Paste => &[("V", true, false, false)],
        Action::SelectAll => &[("A", true, false, false)],
    };
    list.iter()
        .map(|&(key, command, shift, alt)| Shortcut {
            command,
            shift,
            alt,
            key: key.to_owned(),
        })
        .collect()
}

/// The egui shortcuts `action` takes under `rules`: the profile's, or Curva's when the profile does
/// not list the action. A key name egui does not know is left out.
pub fn shortcuts_for(rules: &[KeyRule], action: Action) -> Vec<egui::KeyboardShortcut> {
    match rules.iter().find(|rule| rule.action == action) {
        Some(rule) => rule
            .shortcuts
            .iter()
            .filter_map(Shortcut::to_egui)
            .collect(),
        None => curva_shortcuts(action)
            .iter()
            .filter_map(Shortcut::to_egui)
            .collect(),
    }
}

/// Takes the first of `shortcuts` that was pressed this frame, and says whether one was. The rest
/// are not looked at, as with `||`.
pub fn consume(input: &mut egui::InputState, shortcuts: &[egui::KeyboardShortcut]) -> bool {
    shortcuts
        .iter()
        .any(|shortcut| input.consume_shortcut(shortcut))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Key, KeyboardShortcut, Modifiers};

    /// The shortcuts the code took before profiles, as egui takes them.
    fn before(action: Action) -> Vec<KeyboardShortcut> {
        let command = Modifiers::COMMAND;
        match action {
            Action::Undo => vec![KeyboardShortcut::new(command, Key::Z)],
            Action::Redo => vec![
                KeyboardShortcut::new(command | Modifiers::SHIFT, Key::Z),
                KeyboardShortcut::new(command, Key::Y),
            ],
            Action::ViewBack => vec![
                KeyboardShortcut::new(Modifiers::ALT, Key::Z),
                KeyboardShortcut::new(Modifiers::NONE, Key::Home),
            ],
            Action::ViewAhead => vec![
                KeyboardShortcut::new(Modifiers::ALT | Modifiers::SHIFT, Key::Z),
                KeyboardShortcut::new(Modifiers::NONE, Key::End),
            ],
            Action::Save => vec![KeyboardShortcut::new(command, Key::S)],
            Action::SaveAs => vec![KeyboardShortcut::new(command | Modifiers::SHIFT, Key::S)],
            Action::Open => vec![KeyboardShortcut::new(command, Key::O)],
            Action::New => vec![KeyboardShortcut::new(command, Key::N)],
            Action::Settings => vec![KeyboardShortcut::new(command, Key::Comma)],
            Action::Copy => vec![KeyboardShortcut::new(command, Key::C)],
            Action::Cut => vec![KeyboardShortcut::new(command, Key::X)],
            Action::Paste => vec![KeyboardShortcut::new(command, Key::V)],
            Action::SelectAll => vec![KeyboardShortcut::new(command, Key::A)],
        }
    }

    fn named(command: bool, shift: bool, alt: bool, key: &str) -> Shortcut {
        Shortcut {
            command,
            shift,
            alt,
            key: key.to_owned(),
        }
    }

    #[test]
    fn curvas_keys_are_the_keys_the_code_took() {
        for action in ACTIONS {
            assert_eq!(
                shortcuts_for(&curva_keys(), action),
                before(action),
                "{action:?}"
            );
        }
    }

    #[test]
    fn every_key_name_curva_uses_is_one_egui_knows() {
        for action in ACTIONS {
            for shortcut in curva_shortcuts(action) {
                assert!(
                    egui::Key::from_name(&shortcut.key).is_some(),
                    "{}",
                    shortcut.key
                );
            }
        }
    }

    #[test]
    fn a_profile_can_rebind_one_key_and_keeps_the_rest() {
        let rules = vec![KeyRule {
            action: Action::Undo,
            shortcuts: vec![named(true, false, false, "U")],
        }];
        assert_eq!(
            shortcuts_for(&rules, Action::Undo),
            vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::U)]
        );
        assert_eq!(shortcuts_for(&rules, Action::Redo), before(Action::Redo));
    }

    #[test]
    fn an_empty_list_takes_no_key() {
        let rules = vec![KeyRule {
            action: Action::Save,
            shortcuts: Vec::new(),
        }];
        assert!(shortcuts_for(&rules, Action::Save).is_empty());
    }

    #[test]
    fn a_key_name_egui_does_not_know_is_left_out() {
        let rules = vec![KeyRule {
            action: Action::Save,
            shortcuts: vec![
                named(true, false, false, "NoSuchKey"),
                named(true, false, false, "S"),
            ],
        }];
        assert_eq!(
            shortcuts_for(&rules, Action::Save),
            vec![KeyboardShortcut::new(Modifiers::COMMAND, Key::S)]
        );
    }

    #[test]
    fn keys_survive_saving_and_loading() {
        let keys = curva_keys();
        let text = serde_json::to_string(&keys).unwrap();
        assert_eq!(serde_json::from_str::<Vec<KeyRule>>(&text).unwrap(), keys);
    }

    #[test]
    fn settings_written_before_keys_keep_curvas_keys() {
        let settings: crate::theme::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.keys, curva_keys());
    }
}

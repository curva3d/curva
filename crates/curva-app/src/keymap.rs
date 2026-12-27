//! The keys for Curva's commands, which the active profile sets (#489, step 2). Curva's own
//! profile has the keys the code took before profiles existed, so nothing changes until a profile
//! says otherwise. The typing keys of the command line, the gumball and the selection menu are not
//! commands, so they are still in code.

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
    /// Shows the control points of the selected objects, as F10 does in Rhino.
    PointsOn,
    /// Hides them, as F11 does.
    PointsOff,
    /// Takes away the control points picked, or else the objects selected.
    Delete,
    /// Hides the objects selected, as Rhino's Ctrl+H.
    Hide,
    /// Shows every hidden object, as Rhino's Ctrl+Alt+H.
    Show,
    /// Locks the objects selected, as Rhino's Ctrl+L.
    Lock,
    /// Unlocks every locked object, as Rhino's Ctrl+Alt+L.
    Unlock,
    /// Fits everything in the view.
    ZoomExtents,
    /// Brings Properties to the front, as Rhino's F3.
    Properties,
    /// The interface one step larger, as Ctrl+Plus.
    InterfaceLarger,
    /// The interface one step smaller, as Ctrl+Minus.
    InterfaceSmaller,
    /// The interface back to 100%, as Ctrl+0.
    InterfaceReset,
}

/// Every action, in the order the settings file lists them.
pub const ACTIONS: [Action; 25] = [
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
    Action::PointsOn,
    Action::PointsOff,
    Action::Delete,
    Action::Hide,
    Action::Show,
    Action::Lock,
    Action::Unlock,
    Action::ZoomExtents,
    Action::Properties,
    Action::InterfaceLarger,
    Action::InterfaceSmaller,
    Action::InterfaceReset,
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
    pub(crate) fn to_egui(&self) -> Option<egui::KeyboardShortcut> {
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

/// The keys that run `command` in `rules`, as they are read on this system; empty for a command
/// with none.
pub(crate) fn keys_of(ctx: &egui::Context, rules: &[KeyRule], command: &str) -> String {
    let Some((_, action)) = COMMAND_ACTIONS.iter().find(|(name, _)| *name == command) else {
        return String::new();
    };
    shortcuts_for(rules, *action)
        .first()
        .map_or_else(String::new, |shortcut| ctx.format_shortcut(shortcut))
}

/// The commands an action runs, for showing their keys beside them.
const COMMAND_ACTIONS: [(&str, Action); 15] = [
    ("Undo", Action::Undo),
    ("Redo", Action::Redo),
    ("New", Action::New),
    ("Open", Action::Open),
    ("Save", Action::Save),
    ("SaveAs", Action::SaveAs),
    ("SelAll", Action::SelectAll),
    ("PointsOn", Action::PointsOn),
    ("PointsOff", Action::PointsOff),
    ("Delete", Action::Delete),
    ("Hide", Action::Hide),
    ("Show", Action::Show),
    ("Lock", Action::Lock),
    ("Unlock", Action::Unlock),
    ("ZoomExtents", Action::ZoomExtents),
];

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
        Action::PointsOn => &[("F10", false, false, false)],
        Action::PointsOff => &[("F11", false, false, false)],
        Action::Delete => &[("Delete", false, false, false)],
        Action::Hide => &[("H", true, false, false)],
        Action::Show => &[("H", true, false, true)],
        Action::Lock => &[("L", true, false, false)],
        Action::Unlock => &[("L", true, false, true)],
        Action::ZoomExtents => &[("E", true, false, false)],
        Action::Properties => &[("F3", false, false, false)],
        Action::InterfaceLarger => &[("Plus", true, false, false), ("Equals", true, false, false)],
        Action::InterfaceSmaller => &[("Minus", true, false, false)],
        Action::InterfaceReset => &[("0", true, false, false)],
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

/// The shortcuts `action` takes under `rules`: the profile's, or Curva's when the profile does not
/// list the action.
pub(crate) fn shortcuts_of(rules: &[KeyRule], action: Action) -> Vec<Shortcut> {
    match rules.iter().find(|rule| rule.action == action) {
        Some(rule) => rule.shortcuts.clone(),
        None => curva_shortcuts(action),
    }
}

/// The egui shortcuts `action` takes under `rules`. A key name egui does not know is left out.
pub fn shortcuts_for(rules: &[KeyRule], action: Action) -> Vec<egui::KeyboardShortcut> {
    shortcuts_of(rules, action)
        .iter()
        .filter_map(Shortcut::to_egui)
        .collect()
}

/// The shortcut a key press makes, with the modifiers it was pressed with.
pub(crate) fn from_press(key: egui::Key, modifiers: egui::Modifiers) -> Shortcut {
    Shortcut {
        command: modifiers.command,
        shift: modifiers.shift,
        alt: modifiers.alt,
        key: key.name().to_owned(),
    }
}

/// Makes `shortcut` the only key `action` takes, as the Keys list does when a key is pressed for it.
pub(crate) fn set_only(keys: &mut Vec<KeyRule>, action: Action, shortcut: Shortcut) {
    let shortcuts = vec![shortcut];
    match keys.iter_mut().find(|rule| rule.action == action) {
        Some(rule) => rule.shortcuts = shortcuts,
        None => keys.push(KeyRule { action, shortcuts }),
    }
}

/// Whether another command takes one of the keys `action` takes, so the key would be ambiguous.
pub(crate) fn is_shared(keys: &[KeyRule], action: Action) -> bool {
    let mine = shortcuts_of(keys, action);
    keys.iter()
        .filter(|rule| rule.action != action)
        .any(|rule| {
            rule.shortcuts
                .iter()
                .any(|shortcut| mine.contains(shortcut))
        })
}

/// Takes the first of `shortcuts` that was pressed this frame, and says whether one was. The rest
/// are not looked at, as with `||`.
pub fn consume(input: &mut egui::InputState, shortcuts: &[egui::KeyboardShortcut]) -> bool {
    shortcuts
        .iter()
        .any(|shortcut| input.consume_shortcut(shortcut))
}

/// Whether one of `shortcuts` was pressed this frame. Unlike [`consume`], the press is left for
/// the other handlers: a text field still gets the Delete it is sent.
pub fn pressed(input: &egui::InputState, shortcuts: &[egui::KeyboardShortcut]) -> bool {
    pressed_in(&input.events, shortcuts)
}

/// [`pressed`] over one frame's events. Repeats count, as `key_pressed` counts them.
fn pressed_in(events: &[egui::Event], shortcuts: &[egui::KeyboardShortcut]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Key { key, pressed: true, modifiers, .. }
                if shortcuts.iter().any(|shortcut| {
                    shortcut.logical_key == *key && modifiers.matches_logically(shortcut.modifiers)
                })
        )
    })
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
            Action::PointsOn => vec![KeyboardShortcut::new(Modifiers::NONE, Key::F10)],
            Action::PointsOff => vec![KeyboardShortcut::new(Modifiers::NONE, Key::F11)],
            Action::Delete => vec![KeyboardShortcut::new(Modifiers::NONE, Key::Delete)],
            Action::Hide => vec![KeyboardShortcut::new(command, Key::H)],
            Action::Show => vec![KeyboardShortcut::new(command | Modifiers::ALT, Key::H)],
            Action::Lock => vec![KeyboardShortcut::new(command, Key::L)],
            Action::Unlock => vec![KeyboardShortcut::new(command | Modifiers::ALT, Key::L)],
            Action::ZoomExtents => vec![KeyboardShortcut::new(command, Key::E)],
            Action::Properties => vec![KeyboardShortcut::new(Modifiers::NONE, Key::F3)],
            Action::InterfaceLarger => vec![
                KeyboardShortcut::new(command, Key::Plus),
                KeyboardShortcut::new(command, Key::Equals),
            ],
            Action::InterfaceSmaller => vec![KeyboardShortcut::new(command, Key::Minus)],
            Action::InterfaceReset => vec![KeyboardShortcut::new(command, Key::Num0)],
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
    fn commands_with_keys_show_them_and_the_others_show_none() {
        for (name, _) in COMMAND_ACTIONS {
            let found = curva_commands::commands::resolve(name).map(|def| def.name);
            assert_eq!(found, Some(name));
        }
        let ctx = egui::Context::default();
        let keys = curva_keys();
        assert!(keys_of(&ctx, &keys, "Save").ends_with('S'));
        assert_eq!(keys_of(&ctx, &keys, "PointsOn"), "F10");
        assert_eq!(keys_of(&ctx, &keys, "Loft"), "");
        let none = [KeyRule {
            action: Action::Save,
            shortcuts: Vec::new(),
        }];
        assert_eq!(keys_of(&ctx, &none, "Save"), "", "its keys taken away");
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

    #[test]
    fn a_pressed_key_becomes_the_only_key_its_command_takes() {
        let mut keys = curva_keys();
        set_only(
            &mut keys,
            Action::Undo,
            from_press(Key::U, Modifiers::COMMAND | Modifiers::SHIFT),
        );
        assert_eq!(
            shortcuts_for(&keys, Action::Undo),
            vec![KeyboardShortcut::new(
                Modifiers::COMMAND | Modifiers::SHIFT,
                Key::U
            )]
        );
        assert_eq!(shortcuts_for(&keys, Action::Redo), before(Action::Redo));
    }

    #[test]
    fn a_pressed_key_keeps_the_name_the_settings_file_reads_back() {
        let shortcut = from_press(Key::Comma, Modifiers::COMMAND);
        assert_eq!(shortcut.key, "Comma");
        assert_eq!(
            shortcut.to_egui(),
            Some(KeyboardShortcut::new(Modifiers::COMMAND, Key::Comma))
        );
    }

    #[test]
    fn a_key_two_commands_take_is_shared_by_both() {
        let mut keys = curva_keys();
        assert!(!is_shared(&keys, Action::Undo));
        // Ctrl+Y is Redo's; Undo taking it too makes both ambiguous.
        set_only(
            &mut keys,
            Action::Undo,
            from_press(Key::Y, Modifiers::COMMAND),
        );
        assert!(is_shared(&keys, Action::Undo));
        assert!(is_shared(&keys, Action::Redo));
    }

    #[test]
    fn only_a_press_of_the_shortcut_counts() {
        let delete = [KeyboardShortcut::new(Modifiers::NONE, Key::Delete)];
        let event = |key, pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(pressed_in(&[event(Key::Delete, true)], &delete));
        assert!(!pressed_in(&[event(Key::Delete, false)], &delete));
        assert!(!pressed_in(&[event(Key::Backspace, true)], &delete));
        // As egui's shortcuts: an extra Shift still matches, a Ctrl the shortcut lacks does not.
        let held = |modifiers| egui::Event::Key {
            key: Key::Delete,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        };
        assert!(pressed_in(&[held(Modifiers::SHIFT)], &delete));
        assert!(!pressed_in(&[held(Modifiers::COMMAND)], &delete));
    }
}

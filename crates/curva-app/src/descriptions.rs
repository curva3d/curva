//! What is said of each command and control under the pointer: its name, the keys that run it now,
//! and its line in `crates/curva-commands/locales/en-about.txt`, the one place for those words.

use crate::keymap::{KeyRule, keys_of};
use crate::ui_kit::Description;
use curva_commands::{Message, Translations};
use eframe::egui;

/// What is said of the control named by `key`.
pub(crate) fn of_control(text: &Translations, key: &'static str) -> Description {
    Description {
        name: text.render(&Message::new(key)),
        keys: String::new(),
        line: text.about(key).unwrap_or_default().to_owned(),
    }
}

/// What is said of `command`, with the keys `rules` give it.
pub(crate) fn of_command(
    ctx: &egui::Context,
    text: &Translations,
    rules: &[KeyRule],
    command: &str,
) -> Description {
    Description {
        name: command.to_owned(),
        keys: keys_of(ctx, rules, command),
        line: text.about(command).unwrap_or_default().to_owned(),
    }
}

impl crate::Curva {
    /// What is said of the control named by `key`.
    pub(crate) fn about(&self, key: &'static str) -> Description {
        of_control(&self.text, key)
    }

    /// What is said of `command`.
    pub(crate) fn about_command(&self, ctx: &egui::Context, command: &str) -> Description {
        of_command(ctx, &self.text, &self.settings.keys, command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every control of the top row, the command bar and the drawing aids, and every panel.
    fn controls() -> Vec<&'static str> {
        let mut keys = vec![
            "ui.search",
            "ui.tabs.more",
            "ui.piece.assistant",
            "ui.specialization.choose",
            "ui.workspaces",
            "ui.sheet.open",
            "ui.sheet.pin",
            "ui.sheet.close",
            "ui.panel.hide",
            "ui.panel.close",
            "ui.panel.fold",
            "ui.panel.unfold",
            "ui.panels.show",
            "ui.focus.done",
            "ui.osnap",
            "ui.snaps",
            "ui.filter",
            "ui.level.current",
            "ui.layer.current",
            "ui.command.fold",
            "ui.command.unfold",
            "ui.command.cancel",
            "ui.command.done",
        ];
        keys.extend(
            crate::command_bar::TAB_GROUPS
                .iter()
                .chain(crate::command_bar::ARCHITECTURE_GROUPS)
                .map(|group| group.name),
        );
        keys.push(crate::command_bar::SHEET_GROUP.name);
        keys.extend(["ui.unit", "ui.display_style"]);
        keys.extend([
            "ui.divider",
            "ui.open_views.add",
            "ui.open_views.tab",
            "ui.open_views.close",
            "ui.open_views.close_others",
            "ui.open_views.previous",
            "ui.open_views.next",
        ]);
        keys.extend(crate::corner::VIEW_BUTTONS);
        keys.extend(crate::drawing_aids::AIDS);
        keys.extend(crate::drawing_aids::SNAP_KINDS.map(crate::snap_label));
        keys.extend(crate::panels::list::PANELS.iter().map(|panel| panel.name));
        keys
    }

    #[test]
    fn every_control_is_described() {
        let text = Translations::english();
        for key in controls() {
            let about = of_control(&text, key);
            assert_ne!(about.name, key, "{key} has no name");
            assert!(
                !about.line.is_empty(),
                "{key} has no line in locales/en-about.txt"
            );
        }
    }

    #[test]
    fn a_command_is_described_with_its_keys() {
        let ctx = egui::Context::default();
        let text = Translations::english();
        let undo = of_command(&ctx, &text, &crate::keymap::curva_keys(), "Undo");
        assert_eq!(undo.name, "Undo");
        assert_eq!(undo.line, "Step back one command");
        assert!(undo.keys.contains('Z'), "{undo:?}");
    }
}

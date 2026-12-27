//! The sheet clipboard of the Layouts panel: Copy sheet and Paste sheet, the keys that make them,
//! and the window's copy and paste events the panel takes for them.

use super::Asked;
use crate::*;

/// A sheet copied for Paste sheet: a snapshot of its document at Copy (its sheet, objects, layers and linetypes), and
/// the sheet's number in that snapshot. Paste always builds the new sheet from the snapshot, in this file or another.
pub(super) struct SheetClip {
    pub(super) sheet: Document,
    pub(super) layout: u64,
}

/// The sheet keys the Layouts panel takes when it has the keyboard: Ctrl+C copies the selected sheet, and
/// Ctrl+V pastes the kept sheet after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SheetKey {
    Copy,
    Paste,
}

/// The sheet action a key press makes, given whether the Layouts panel has the keyboard, whether a
/// sheet is selected in it and whether a sheet is kept for Paste sheet. `None` leaves the key to the
/// rest of the app, the objects' copy and paste included.
pub(crate) fn sheet_key_action(
    panel_focused: bool,
    sheet_selected: bool,
    sheet_kept: bool,
    key: SheetKey,
) -> Option<SheetKey> {
    if !panel_focused || !sheet_selected {
        return None;
    }
    match key {
        SheetKey::Copy => Some(SheetKey::Copy),
        SheetKey::Paste => sheet_kept.then_some(SheetKey::Paste),
    }
}

/// The window's Copy and Paste events of the mark, taken out of `events` for the panel when it takes
/// them. Anything else stays for the rest of the app.
fn take_sheet_events(events: &mut Vec<egui::Event>, copy: bool, paste: bool) -> (bool, bool) {
    let (mut took_copy, mut took_paste) = (false, false);
    events.retain(|event| match event {
        egui::Event::Copy if copy => {
            took_copy = true;
            false
        }
        egui::Event::Paste(text) if paste && text == CLIPBOARD_MARK => {
            took_paste = true;
            false
        }
        _ => true,
    });
    (took_copy, took_paste)
}

impl Curva {
    /// Copy sheet and Paste sheet from the keys, when the panel has the keyboard (see
    /// `sheet_keys_taken`), as the sheet's menu does. Then the panel's focus is set for the next frame:
    /// a press inside it gives it, a press anywhere else takes it.
    pub(super) fn sheet_keys(&mut self, ui: &egui::Ui) {
        let (copy, paste) = self.frames.layouts_ui.sheet_keys_taken(ui.ctx());
        if let Some(id) = self
            .frames
            .layouts_ui
            .picked_sheet()
            .filter(|_| copy || paste)
        {
            let keys = &self.settings.keys;
            let copy_keys = keymap::shortcuts_for(keys, Action::Copy);
            let paste_keys = keymap::shortcuts_for(keys, Action::Paste);
            let (copy_asked, paste_asked) = ui.ctx().input_mut(|input| {
                let copy_key = copy && keymap::consume(input, &copy_keys);
                let paste_key = paste && keymap::consume(input, &paste_keys);
                let (copy_event, paste_event) = take_sheet_events(&mut input.events, copy, paste);
                (copy_key || copy_event, paste_key || paste_event)
            });
            if copy_asked {
                self.layouts_asked(Asked::CopySheet(id));
            }
            if paste_asked {
                self.layouts_asked(Asked::PasteSheet(id));
            }
        }
        let pressed = ui.input(|input| input.pointer.primary_pressed());
        let state = &mut self.frames.layouts_ui;
        if pressed {
            state.keys_focus = ui.rect_contains_pointer(ui.max_rect());
        }
        state.keys_frame = ui.ctx().cumulative_frame_nr();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_c_copies_the_selected_sheet_only_with_the_panel_focused() {
        assert_eq!(
            sheet_key_action(true, true, false, SheetKey::Copy),
            Some(SheetKey::Copy)
        );
        assert_eq!(sheet_key_action(true, false, false, SheetKey::Copy), None);
        assert_eq!(sheet_key_action(false, true, false, SheetKey::Copy), None);
    }

    #[test]
    fn ctrl_v_pastes_the_kept_sheet_only_with_the_panel_focused_and_a_sheet_selected() {
        assert_eq!(
            sheet_key_action(true, true, true, SheetKey::Paste),
            Some(SheetKey::Paste)
        );
        assert_eq!(sheet_key_action(true, true, false, SheetKey::Paste), None);
        assert_eq!(sheet_key_action(true, false, true, SheetKey::Paste), None);
        assert_eq!(sheet_key_action(false, true, true, SheetKey::Paste), None);
    }
}

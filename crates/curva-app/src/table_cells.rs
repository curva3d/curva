//! Typing into a cell of a table, on the sheet: a double-click on a cell opens its words in a small editor beside
//! it, as a note's are. Enter types the cell into the object behind its row, as one undo step; Tab types it and goes
//! to the next cell that can be typed into; Escape leaves the cell as it was. A computed cell, such as an area or a
//! count, says in the command bar that it is worked out from the model.

use crate::table_edit;
use crate::*;
use curva_document::Document;

/// A cell being typed into.
pub(crate) struct CellEditing {
    /// The table.
    table: u64,
    /// The line, its heading counted as line 0, and the column, as `cell_target` counts them.
    line: usize,
    column: usize,
    /// Its words as they are being typed.
    words: String,
    /// Where the editor opens, on screen.
    at: egui::Pos2,
    /// Whether the editor has been given the keyboard yet.
    focused: bool,
}

/// The cell being typed into, if any.
#[derive(Default)]
pub(crate) struct CellEditor {
    pub(crate) open: Option<CellEditing>,
}

/// The next cell after `from` in reading order, wrapping at the end, that `can_type` says can be typed into.
pub(crate) fn next_typeable(
    lines: usize,
    columns: usize,
    from: (usize, usize),
    can_type: impl Fn(usize, usize) -> bool,
) -> Option<(usize, usize)> {
    let total = lines * columns;
    if total == 0 {
        return None;
    }
    let start = from.0 * columns + from.1;
    (1..=total)
        .map(|step| (start + step) % total)
        .map(|index| (index / columns, index % columns))
        .find(|&(line, column)| can_type(line, column))
}

impl Curva {
    /// Opens the cell editor when a table's cell is double-clicked; returns whether one was taken, a computed cell
    /// included (it says why it cannot be typed into).
    pub(crate) fn table_cell_double_click(
        &mut self,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if !response.double_clicked() || self.processor.is_running() {
            return false;
        }
        let Some(at) = response.interact_pointer_pos() else {
            return false;
        };
        let local = at - response.rect.min;
        let screen = [f64::from(local.x), f64::from(local.y)];
        let camera = self.panes[pane].camera;
        let Some(id) = self.outlines.pick(&camera, screen, size, crate::PICK_REACH) else {
            return false;
        };
        if !table_edit::is_table(&self.doc, id) {
            return false;
        }
        let Some(edges) = self.doc.table_edges(id) else {
            return false;
        };
        let Some(point) = camera.line_point(screen, size, edges.top[0], [0.0, 0.0, 1.0]) else {
            return false;
        };
        let (Some(line), Some(column)) = (
            self.doc.table_line_at(id, point),
            self.doc.table_column_at(id, point),
        ) else {
            return false;
        };
        self.open_cell(id, line, column, at);
        true
    }

    /// Opens the editor on a cell, or says why it cannot be typed into.
    fn open_cell(&mut self, table: u64, line: usize, column: usize, at: egui::Pos2) {
        if let Err(key) = self.doc.cell_target(table, line, column) {
            let said = self.text.render(&Message::new(key));
            self.processor.note(said);
            return;
        }
        let words = self
            .doc
            .table_cell_words(table, line, column)
            .unwrap_or_default();
        self.cell_editing.open = Some(CellEditing {
            table,
            line,
            column,
            words,
            at,
            focused: false,
        });
    }

    /// Types the editor's words into its cell, as one undo step; a refused cell says why.
    fn commit_cell(&mut self, editing: &CellEditing) -> bool {
        let (table, line, column) = (editing.table, editing.line, editing.column);
        let words = editing.words.clone();
        let mut result = Ok(());
        self.table_undo_step(|doc: &mut Document| {
            result = doc.set_table_cell(table, line, column, &words);
        });
        match result {
            Ok(()) => true,
            Err(key) => {
                let said = self.text.render(&Message::new(key));
                self.processor.note(said);
                false
            }
        }
    }

    /// Opens the next cell that can be typed into after the one being left.
    fn open_next_cell(&mut self, table: u64, line: usize, column: usize, at: egui::Pos2) {
        let Some(edges) = self.doc.table_edges(table) else {
            return;
        };
        let columns = edges.top.len().saturating_sub(1);
        let doc = &self.doc;
        let can_type = |l: usize, c: usize| doc.cell_target(table, l, c).is_ok();
        if let Some((next_line, next_column)) =
            next_typeable(edges.lines, columns, (line, column), can_type)
        {
            self.open_cell(table, next_line, next_column, at);
        }
    }

    /// The cell editor, while a cell is being typed into. Enter types and closes, Tab types and moves on, Escape
    /// closes and leaves the cell as it was.
    pub(crate) fn table_cell_editor(&mut self, ctx: &egui::Context) {
        let Some(mut editing) = self.cell_editing.open.take() else {
            return;
        };
        let enter = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let tab = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let area = egui::Area::new(egui::Id::NULL.with("table cell editor"))
            .fixed_pos(editing.at + ui_kit::BESIDE_POINTER)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui_kit::lit_panel_frame().show(ui, |ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut editing.words)
                            .desired_width(ui_kit::TEXT_BOX),
                    );
                    if !editing.focused {
                        edit.request_focus();
                        editing.focused = true;
                    }
                });
            });
        if escape {
            return;
        }
        let pressed_outside = ctx.input(|i| i.pointer.any_pressed())
            && ctx
                .input(|i| i.pointer.press_origin())
                .is_some_and(|p| !area.response.rect.contains(p));
        if enter || tab || pressed_outside {
            // A refused value keeps the editor open, with the reason in the command bar.
            if !self.commit_cell(&editing) {
                self.cell_editing.open = Some(editing);
                return;
            }
            if tab {
                self.open_next_cell(editing.table, editing.line, editing.column, editing.at);
            }
            return;
        }
        self.cell_editing.open = Some(editing);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_to_the_next_cell_that_can_be_typed_into_and_wraps_at_the_end() {
        let typeable =
            |line: usize, column: usize| !(line == 1 && column == 0) && !(line == 0 && column == 2);
        assert_eq!(next_typeable(2, 3, (0, 0), typeable), Some((0, 1)));
        // From (0,1): (0,2) and (1,0) are computed, so the next typeable one is (1,1).
        assert_eq!(next_typeable(2, 3, (0, 1), typeable), Some((1, 1)));
        // From the last cell, the first typeable one comes round again.
        assert_eq!(next_typeable(2, 3, (1, 2), typeable), Some((0, 0)));
        assert_eq!(next_typeable(2, 3, (0, 0), |_, _| false), None);
        assert_eq!(next_typeable(0, 3, (0, 0), |_, _| true), None);
    }
}

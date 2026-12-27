//! The grips of the one selected table, on a sheet or in a plan: a grip on the line at the right of each column,
//! to drag that column's width (its cells wrap again, and a column is never narrower than its longest word), and a
//! grip under the bottom, to drag how many rows this part shows, the rest going on in the next part. The table moves
//! by its corner, as it always has. A drag shows its grip at the pointer, and the drop writes the change as one undo
//! step. Esc ends a drag.

use crate::table_edit;
use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_document::Document;
use curva_document::schedule::TableEdges;
use curva_kernel::Point;

/// What a table grip does when dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TableGrip {
    /// The line at the right of column `n`: it drags that column's width.
    Column(usize),
    /// The bottom of the table: it drags how many rows this part shows.
    Rows,
}

/// A drag of one table grip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TableDrag {
    /// The table whose grip it is.
    pub(crate) table: u64,
    /// What the grip does.
    pub(crate) grip: TableGrip,
    /// Where the grip was when the drag began, and where it is now.
    pub(crate) drag: CornerDrag,
}

/// The rows of data that fit a depth below the top of a table, in model units: the lines it shows, less its
/// heading, and never fewer than one.
pub(crate) fn rows_for_depth(depth: f64, edges: &TableEdges) -> usize {
    let lines = if depth <= edges.height {
        1
    } else {
        ((depth - edges.height) / edges.line).floor() as usize + 1
    };
    lines.saturating_sub(edges.heading_rows).max(1)
}

/// A width shown in the units of `display_mm` (millimetres on a sheet, the model's own unit in the model). `unit_mm`
/// is how many millimetres one model unit is. A width in metres reads with three decimals, as `3.000 m`.
pub(crate) fn width_label(width: f64, unit_mm: f64, display_mm: f64) -> String {
    let shown = width * unit_mm / display_mm;
    if display_mm == 1000.0 {
        format!("{shown:.3} m")
    } else {
        format!("{shown:.0} mm")
    }
}

/// The unit word a width is typed in.
pub(crate) fn display_word(display_mm: f64) -> &'static str {
    if display_mm == 1000.0 { "m" } else { "mm" }
}

/// The model width of a number typed in the shown units.
pub(crate) fn width_from_typed(typed: f64, unit_mm: f64, display_mm: f64) -> f64 {
    typed * display_mm / unit_mm
}

/// How far `to` is from `from` along `direction`, in model units.
fn along(from: Point, to: Point, direction: Point) -> f64 {
    (0..3).map(|i| (to[i] - from[i]) * direction[i]).sum()
}

/// The direction up the table's lines, of length 1: from its bottom edge to its top.
fn up_of(edges: &TableEdges) -> Point {
    let d: Point = [0, 1, 2].map(|i| edges.top[0][i] - edges.bottom[0][i]);
    let len = d
        .iter()
        .map(|v| v * v)
        .sum::<f64>()
        .sqrt()
        .max(f64::MIN_POSITIVE);
    [d[0] / len, d[1] / len, d[2] / len]
}

impl Curva {
    /// The selected table and its grid, when exactly one table is selected.
    fn selected_table(&self) -> Option<(u64, TableEdges)> {
        let [id] = self.doc.selection().as_slice() else {
            return None;
        };
        if !table_edit::is_table(&self.doc, *id) {
            return None;
        }
        Some((*id, self.doc.table_edges(*id)?))
    }

    /// The grips of the selected table, in model units, each with its place; a grip being dragged is at the pointer.
    fn table_grips_at(&self) -> Vec<(TableGrip, Point)> {
        let Some((table, edges)) = self.selected_table() else {
            return Vec::new();
        };
        let mut grips: Vec<(TableGrip, Point)> = edges
            .top
            .iter()
            .skip(1)
            .enumerate()
            .map(|(k, p)| (TableGrip::Column(k), *p))
            .collect();
        if let (Some(a), Some(b)) = (edges.bottom.first(), edges.bottom.last()) {
            grips.push((
                TableGrip::Rows,
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]],
            ));
        }
        let held = self.table_drag.filter(|d| d.table == table);
        grips
            .into_iter()
            .map(|(grip, at)| match held {
                Some(h) if h.grip == grip => (grip, h.drag.to),
                _ => (grip, at),
            })
            .collect()
    }

    /// Paints the grips of the selected table: the column lines with the wall corners, the bottom with the arrows.
    pub(crate) fn paint_table_grips(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let camera = self.panes[pane].camera;
        let (mut corners, mut arrows) = (Vec::new(), Vec::new());
        for (grip, at) in self.table_grips_at() {
            let Some(s) = camera.project(at, size) else {
                continue;
            };
            match grip {
                TableGrip::Column(_) => corners.push(s),
                TableGrip::Rows => arrows.push(s),
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
        if let Some((at, label)) = self.width_readout(pane, size, rect) {
            ui.painter_at(rect).text(
                at,
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(12.0),
                ui.visuals().text_color(),
            );
        }
    }

    /// The table grip under a screen point, within reach, with its drag started where the grip is.
    fn table_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<TableDrag> {
        let camera = self.panes[pane].camera;
        let (table, _) = self.selected_table()?;
        let items = self
            .table_grips_at()
            .into_iter()
            .filter_map(|(grip, p)| camera.project(p, size).map(|s| ((grip, p), s)));
        let (grip, start) = nearest(items, at)?;
        Some(TableDrag {
            table,
            grip,
            drag: CornerDrag::start(start),
        })
    }

    /// What a width is shown and typed in: millimetres on a sheet, the model's own unit in the model.
    fn display_mm(&self, pane: usize) -> f64 {
        if self.shows_sheet(pane) {
            1.0
        } else {
            self.doc.state().unit.millimetres()
        }
    }

    /// The width a column drag would set, in millimetres, shown beside its grip, or the digits typed so far.
    fn width_readout(
        &self,
        pane: usize,
        size: [f64; 2],
        rect: egui::Rect,
    ) -> Option<(egui::Pos2, String)> {
        let held = self.table_drag?;
        let TableGrip::Column(k) = held.grip else {
            return None;
        };
        let (table, edges) = self.selected_table().filter(|t| t.0 == held.table)?;
        let unit_mm = self.doc.state().unit.millimetres();
        let display = self.display_mm(pane);
        let least = self.doc.table_min_column_width(table, k);
        let width = along(edges.top[k], held.drag.to, edges.across).max(least);
        let label = if self.table_typed.is_empty() {
            width_label(width, unit_mm, display)
        } else {
            format!("{} {}", self.table_typed, display_word(display))
        };
        let s = self.panes[pane].camera.project(held.drag.to, size)?;
        Some((rect.min + egui::vec2(s[0] as f32, s[1] as f32), label))
    }

    /// Takes what is typed during a column drag: digits and a point make the width in millimetres, Backspace takes
    /// one back, and Enter sets the column to that width. A width below the least is refused with its reason and
    /// the drag goes on. True when the typing took the event.
    fn typed_width(&mut self, ui: &egui::Ui, pane: usize, held: &mut TableDrag) -> bool {
        let TableGrip::Column(k) = held.grip else {
            return false;
        };
        let typed: String = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .flat_map(|text| text.chars().collect::<Vec<char>>())
                .filter(|c| c.is_ascii_digit() || *c == '.')
                .collect()
        });
        self.table_typed.push_str(&typed);
        if ui.input(|i| i.key_pressed(egui::Key::Backspace)) {
            self.table_typed.pop();
        }
        if !ui.input(|i| i.key_pressed(egui::Key::Enter)) || self.table_typed.is_empty() {
            return false;
        }
        let Some((table, _)) = self.selected_table().filter(|t| t.0 == held.table) else {
            return false;
        };
        let unit_mm = self.doc.state().unit.millimetres();
        let display = self.display_mm(pane);
        let Ok(mm) = self.table_typed.parse::<f64>() else {
            self.table_typed.clear();
            self.table_drag = Some(*held);
            return true;
        };
        let width = width_from_typed(mm, unit_mm, display);
        let least = self.doc.table_min_column_width(table, k);
        if width < least {
            let said = self.text.render(&Message::with(
                "warn.table.too_narrow",
                vec![format!("{:.0}", least * unit_mm)],
            ));
            self.processor.note(said);
            self.table_typed.clear();
            self.table_drag = Some(*held);
            return true;
        }
        if let Some(key) = self.shown_key(table, k) {
            self.table_undo_step(|doc| doc.set_table_width(table, &key, width));
        }
        self.table_typed.clear();
        true
    }

    /// The key of the `k`th shown column of a table.
    fn shown_key(&self, table: u64, k: usize) -> Option<String> {
        self.doc
            .table_columns_of(table)
            .into_iter()
            .filter(|c| c.shown)
            .nth(k)
            .map(|c| c.key)
    }

    /// Makes one edit as one undo step.
    pub(crate) fn table_undo_step(&mut self, edit: impl FnOnce(&mut Document)) {
        let mark = self.doc.undo_mark();
        let before = self.doc.state().clone();
        edit(&mut self.doc);
        self.doc.squash_undo(mark, before);
    }

    /// Writes the end of a table drag: a column takes the width the pointer gives it, never less than its longest
    /// word; the bottom takes the rows its depth fits.
    fn finish_table_drag(&mut self, held: TableDrag) {
        let Some((table, edges)) = self.selected_table().filter(|t| t.0 == held.table) else {
            return;
        };
        let to = held.drag.to;
        match held.grip {
            TableGrip::Column(k) => {
                let Some(key) = self.shown_key(table, k) else {
                    return;
                };
                let least = self.doc.table_min_column_width(table, k);
                let width = along(edges.top[k], to, edges.across).max(least);
                self.table_undo_step(|doc| doc.set_table_width(table, &key, width));
            }
            TableGrip::Rows => {
                let rows = rows_for_depth(along(to, edges.top[0], up_of(&edges)), &edges);
                self.table_undo_step(|doc| doc.set_table_rows(table, rows));
            }
        }
    }

    /// A press on a table grip starts its drag, and the drop writes it. Returns true when it took the event.
    pub(crate) fn table_grip_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.table_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                return true;
            }
            if self.typed_width(ui, pane, &mut held) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                self.finish_table_drag(held);
            } else {
                self.table_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some(held) = press.and_then(|p| self.table_grip_at(pane, size, local(p)))
        {
            self.table_typed.clear();
            self.table_drag = Some(held);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(height: f64, heading: usize) -> TableEdges {
        TableEdges {
            top: Vec::new(),
            bottom: Vec::new(),
            across: [1.0, 0.0, 0.0],
            height,
            line: 400.0,
            heading_rows: heading,
        }
    }

    #[test]
    fn the_rows_a_depth_fits_follow_its_lines_and_are_never_fewer_than_one() {
        let edges = grid(250.0, 1);
        assert_eq!(rows_for_depth(100.0, &edges), 1);
        // A depth of the heading and three more lines: four lines, the heading leaves three rows.
        assert_eq!(rows_for_depth(250.0 + 3.0 * 400.0, &edges), 3);
        assert_eq!(rows_for_depth(250.0 + 3.0 * 400.0 + 100.0, &edges), 3);
    }

    #[test]
    fn the_distance_along_a_direction_is_the_part_of_it_that_lies_along_it() {
        assert_eq!(
            along([0.0, 0.0, 0.0], [3.0, 4.0, 0.0], [1.0, 0.0, 0.0]),
            3.0
        );
        assert_eq!(
            along([3.0, 4.0, 0.0], [0.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            -4.0
        );
    }
}

#[cfg(test)]
mod width_unit_tests {
    use super::*;

    #[test]
    fn a_width_on_a_sheet_reads_in_millimetres_and_in_the_model_in_its_own_unit() {
        // A 3000 wide column of a millimetre model: 3000 mm on a sheet and in the model.
        assert_eq!(width_label(3000.0, 1.0, 1.0), "3000 mm");
        // The same column in a metre model: 3.000 on the model, and 3000 mm on a sheet.
        assert_eq!(width_label(3.0, 1000.0, 1000.0), "3.000 m");
        assert_eq!(width_label(3.0, 1000.0, 1.0), "3000 mm");
        // What is typed reads back into the model's width in both units.
        assert_eq!(width_from_typed(3000.0, 1.0, 1.0), 3000.0);
        assert!((width_from_typed(3.0, 1000.0, 1000.0) - 3.0).abs() < 1e-9);
        assert!((width_from_typed(3000.0, 1000.0, 1.0) - 3.0).abs() < 1e-9);
    }
}

//! The Layers panel's table: a header row whose dividers size each column, then a row for
//! each layer. The names stay in place and the other columns scroll sideways under them (owner,
//! 22 December 2026).

mod cells;
mod menu;
mod row;

use super::layers::tree_rows;
use crate::layout::{Column, Columns};
use crate::*;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The table being drawn: where its cells go, the layer that is current, the entered detail
/// with the layers hidden in it, and how wide each column's widest cell is so far.
pub(super) struct Table {
    id: egui::Id,
    /// How wide the names are.
    name: f32,
    /// The other columns, with their widths, in order.
    columns: Vec<(Column, f32)>,
    gap: f32,
    row: f32,
    /// The panel's width, which the table fills.
    width: f32,
    /// How far the columns after the name are scrolled.
    offset: f32,
    current: u64,
    in_detail: Option<(u64, Vec<u64>)>,
    widest: BTreeMap<Column, f32>,
    /// The layers the selected objects are on, softly lit.
    lit: BTreeSet<u64>,
    /// The layers listed, top to bottom, for picking a run of them.
    listed: Vec<u64>,
}

/// How wide the names are in `room` beside `others`: all that is left where everything fits, else
/// `wanted`, up to a share of the room so there is something to scroll.
fn name_width(wanted: f32, others: f32, room: f32) -> f32 {
    let least = Column::Name.least();
    let most = (room * ui_kit::LAYER_NAME_SHARE).max(least);
    (room - others).max(wanted.clamp(least, most))
}

/// How far columns `others` wide can scroll where they have `room`.
fn furthest(others: f32, room: f32) -> f32 {
    (others - room).max(0.0)
}

impl Table {
    /// The cell of the name in the row at `rect`.
    fn name_cell(&self, rect: egui::Rect) -> egui::Rect {
        egui::Rect::from_min_size(rect.min, egui::vec2(self.name, self.row))
    }

    /// The part of the row at `rect` the other columns show in.
    fn window(&self, rect: egui::Rect) -> egui::Rect {
        rect.with_min_x((rect.min.x + self.name + self.gap).min(rect.max.x))
    }

    /// The cell of the column at `index` in the row at `rect`, scrolled as it is.
    fn cell(&self, rect: egui::Rect, index: usize) -> egui::Rect {
        let before = self.columns[..index].iter();
        let along: f32 = before.map(|(_, width)| width + self.gap).sum();
        egui::Rect::from_min_size(
            egui::pos2(self.window(rect).min.x + along - self.offset, rect.min.y),
            egui::vec2(self.columns[index].1, self.row),
        )
    }

    /// How wide the columns after the name are together.
    fn others(&self) -> f32 {
        let widths = self.columns.iter().map(|(_, width)| width + self.gap);
        (widths.sum::<f32>() - self.gap).max(0.0)
    }

    fn furthest(&self) -> f32 {
        furthest(self.others(), self.width - self.name - self.gap)
    }

    /// Lays out `add` in the column at `index` of the row at `rect`, clipped to its cell, and
    /// notes how wide it came out.
    fn in_cell(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        index: usize,
        add: impl FnOnce(&mut egui::Ui),
    ) {
        let cell = self.cell(rect, index);
        let centred = self.columns[index].0.centred();
        let shown = cell.intersect(self.window(rect));
        if !shown.is_positive() {
            return;
        }
        let place = egui::UiBuilder::new()
            .max_rect(if let Some(wide) = centred {
                egui::Rect::from_center_size(cell.center(), egui::vec2(wide, cell.height()))
            } else {
                cell.shrink2(egui::vec2(ui_kit::LAYER_PAD, 0.0))
            })
            .id_salt(self.columns[index].0)
            .layout(egui::Layout::left_to_right(egui::Align::Center));
        let mut child = ui.new_child(place);
        child.set_clip_rect(shown.intersect(ui.clip_rect()));
        ui_kit::bare_controls(&mut child);
        add(&mut child);
        ui_checks::note_spot(ui.ctx(), ("layer cell", self.columns[index].0.name()), cell);
        let widest = self.widest.entry(self.columns[index].0).or_default();
        *widest = widest.max(child.min_rect().width());
    }
}

/// What dragging or double-clicking a divider did: made its column this wide, for good or, while
/// it is dragged, for now.
struct Resized {
    column: Column,
    width: f32,
    finished: bool,
}

/// The divider after `column`, whose heading is at `rect`: dragged, it sizes the column;
/// double-clicked, it fits the column to its widest cell last frame.
fn column_divider(
    ui: &egui::Ui,
    table: &Table,
    rect: egui::Rect,
    (column, now): (Column, f32),
    fits: f32,
) -> Option<Resized> {
    let divider = egui::Rect::from_center_size(
        egui::pos2(rect.max.x + table.gap / 2.0, rect.center().y),
        egui::vec2(table.gap.max(6.0), table.row),
    );
    let id = table.id.with(("divider", column));
    let handle = ui.interact(divider, id, egui::Sense::click_and_drag());
    if handle.hovered() || handle.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        ui_kit::divider_lit(ui, divider.center().x, divider.y_range());
    } else {
        ui_kit::divider_faint(ui, divider.center().x, divider.y_range());
    }
    let resized = |width, finished| {
        Some(Resized {
            column,
            width,
            finished,
        })
    };
    if handle.double_clicked() && fits > 0.0 {
        return resized(fits.ceil(), true);
    }
    if handle.dragged() {
        return resized(now + handle.drag_delta().x, false);
    }
    handle.drag_stopped().then_some(())?;
    resized(now.round(), true)
}

impl Curva {
    /// The layers as a table with a header row whose dividers size each column.
    pub(super) fn layer_table(&mut self, ui: &mut egui::Ui, current: u64) {
        let id = ui.scope_id().with("layer table");
        // What each column's widest cell measured last frame, for fitting a column to it.
        let widest_id = id.with("widest");
        let last_widest: BTreeMap<Column, f32> =
            ui.data(|d| d.get_temp(widest_id)).unwrap_or_default();
        let mut table = self.layer_table_size(ui, id, current);
        ui_kit::rows_together(ui);
        let top = ui.cursor().min;
        self.layer_header(ui, &mut table, &last_widest);
        let cache = self.layer_cache();
        let rows = self.listed_layers(&cache.sorted, &cache.with_objects);
        table.listed = rows.iter().map(|(layer, ..)| layer.id).collect();
        for (layer, depth, has_sublayers) in rows {
            let listed = row::Listed {
                layer,
                depth,
                has_sublayers,
            };
            self.layer_row(ui, &mut table, &listed, &cache.state);
        }
        // Clear of the last row, for the bar that scrolls the columns.
        ui.add_space(ui_kit::ROW_GAP + ui_kit::SIDE_SCROLL);
        let bottom = egui::pos2(top.x + table.width, ui.cursor().min.y);
        scroll_columns(ui, &mut table, egui::Rect::from_min_max(top, bottom));
        ui.data_mut(|d| d.insert_temp(widest_id, table.widest));
    }

    /// The layer table's inputs from the model. Made again only when the model's revision or the
    /// sort has changed since the last frame, so a frame with no change copies nothing.
    fn layer_cache(&mut self) -> std::sync::Arc<super::layer_tools::LayerCache> {
        let revision = self.doc.revision();
        let sort = self.frames.layers_ui.sort;
        if let Some(cache) = &self.frames.layers_ui.cache
            && cache.revision == revision
            && cache.sort == sort
        {
            return cache.clone();
        }
        let state = curva_document::State {
            layers: self.doc.layers().to_vec(),
            ..curva_document::State::default()
        };
        let mut sorted = state.layers.clone();
        if let Some((column, down)) = sort {
            let patterns = self.doc.state();
            sorted.sort_by(|a, b| {
                let order = cells::order(column, a, b, patterns);
                if down { order.reverse() } else { order }
            });
        }
        let with_objects = self
            .doc
            .state()
            .objects
            .iter()
            .map(|o| o.layer)
            .collect();
        let cache = std::sync::Arc::new(super::layer_tools::LayerCache {
            revision,
            sort,
            state,
            sorted,
            with_objects,
        });
        self.frames.layers_ui.cache = Some(cache.clone());
        cache
    }

    /// The rows to show, each with its depth and whether it has sublayers: the search and the
    /// filters leave out layers, as in Rhino.
    fn listed_layers<'a>(
        &self,
        layers: &'a [curva_document::Layer],
        with_objects: &std::collections::HashSet<u64>,
    ) -> Vec<(&'a curva_document::Layer, usize, bool)> {
        let search = &self.frames.layers_ui.search;
        let filter = self.frames.layers_ui.filter;
        let picked = &self.frames.layers_ui.picked;
        tree_rows(layers)
            .into_iter()
            .filter(|(layer, ..)| {
                super::layer_tools::name_matches(&layer.name, search)
                    && (!filter.picked_only || picked.contains(&layer.id))
                    && filter.passes(
                        layer.visible,
                        layer.locked,
                        with_objects.contains(&layer.id),
                    )
            })
            .collect()
    }

    /// The table's columns for the panel, with a column, while a detail is entered, that hides
    /// layers in that detail only (spec `layouts.md` §2).
    fn layer_table_size(&self, ui: &egui::Ui, id: egui::Id, current: u64) -> Table {
        // Close-set columns, so the name has the room (owner, 22 November 2026).
        let gap = ui_kit::TIGHT_GAP;
        let set = &self.layout.layer_table;
        let in_detail = self.sheets.entered.and_then(|frame| {
            self.doc
                .detail_of(frame)
                .map(|(_, d)| (frame, d.hidden_layers.clone()))
        });
        let columns: Vec<(Column, f32)> = Column::AFTER_NAME
            .into_iter()
            .filter(|column| set.shows(*column))
            .filter(|column| *column != Column::InDetail || in_detail.is_some())
            .map(|column| (column, set.width(column)))
            .collect();
        let width = ui.available_width();
        let mut table = Table {
            id,
            name: 0.0,
            columns,
            gap,
            row: ui_kit::LAYER_ROW,
            width,
            offset: ui.data(|d| d.get_temp(id.with("offset"))).unwrap_or(0.0),
            current,
            in_detail,
            widest: BTreeMap::new(),
            lit: self.doc.layers_of_selection(),
            listed: Vec::new(),
        };
        table.name = name_width(set.width(Column::Name), table.others(), width - gap);
        table.offset = table.offset.clamp(0.0, table.furthest());
        table
    }

    /// The header, with a divider after each column to drag or double-click. A click on a heading
    /// sorts by it. A layer dropped on it goes to the top level (spec `sublayers.md` §2).
    fn layer_header(
        &mut self,
        ui: &mut egui::Ui,
        table: &mut Table,
        last_widest: &BTreeMap<Column, f32>,
    ) {
        let size = egui::vec2(table.width, ui_kit::LAYER_HEADINGS);
        let (header, response) = ui.allocate_exact_size(size, egui::Sense::click());
        if let Some(dragged) = response.dnd_release_payload::<u64>() {
            let moved = self.picked_with(*dragged);
            self.undoable(|doc| {
                for id in moved {
                    doc.set_layer_parent(id, None);
                }
            });
        }
        ui_kit::drop_outline::<u64>(ui, &response, header);
        response.context_menu(|ui| self.columns_menu(ui));
        let whole = ui.clip_rect();
        let name = table.name_cell(header);
        let mut resized = None;
        // The name last, over what scrolls under it.
        let columns = table.columns.clone().into_iter().enumerate();
        let cells = columns.map(|(index, of)| (table.cell(header, index), of));
        let cells: Vec<_> = cells.chain([(name, (Column::Name, table.name))]).collect();
        for (cell, of) in cells {
            let within = if of.0 == Column::Name {
                header
            } else {
                table.window(header)
            };
            ui.set_clip_rect(whole.intersect(within));
            self.layer_heading(ui, table, cell, of.0);
            let fits = last_widest.get(&of.0).copied().unwrap_or(0.0);
            resized = column_divider(ui, table, cell, of, fits).or(resized);
        }
        ui.set_clip_rect(whole);
        if let Some(resized) = resized {
            let set: &mut Columns = &mut self.layout.layer_table;
            set.set_width(resized.column, resized.width);
            if resized.finished {
                self.save_layout();
            }
        }
    }

    /// The heading of `column` in `cell`, with an arrow when the layers are sorted by it: a click
    /// sorts up, then down, then goes back to the list's own order.
    fn layer_heading(&mut self, ui: &egui::Ui, table: &Table, cell: egui::Rect, column: Column) {
        // "Name" starts where the rows' names do, past the room kept for the arrow.
        let inset = if column == Column::Name {
            ui_kit::LAYER_ARROW + ui_kit::LAYER_RING + ui_kit::LAYER_GAP
        } else {
            0.0
        };
        let sort = self.frames.layers_ui.sort;
        let sorted = sort.filter(|(by, _)| *by == column).map(|(_, down)| down);
        let words = self.text.render(&Message::new(column.heading()));
        let id = table.id.with(("heading", column));
        let place = cell.with_min_x(cell.min.x + inset);
        if ui_kit::heading_cell(ui, place, id, (&words, column.centred().is_some()), sorted)
            .clicked()
        {
            self.frames.layers_ui.sort = match sorted {
                None => Some((column, false)),
                Some(false) => Some((column, true)),
                Some(true) => None,
            };
        }
    }

    /// Which columns show.
    pub(super) fn columns_menu(&mut self, ui: &mut egui::Ui) {
        ui_kit::menu_heading(ui, &self.text.render(&Message::new("ui.layer.columns")));
        let mut changed = false;
        for column in Column::AFTER_NAME {
            let mut shown = self.layout.layer_table.shows(column);
            let name = self.text.render(&Message::new(column.heading()));
            if ui_kit::menu_switch(ui, true, &mut shown, name).changed() {
                self.layout.layer_table.show(column, shown);
                changed = true;
            }
        }
        if changed {
            self.save_layout();
        }
    }
}

/// Scrolls the columns after the name with the wheel over `rect`, the table, or the bar along the
/// bottom of what shows of it, and shades the names over them.
fn scroll_columns(ui: &egui::Ui, table: &mut Table, rect: egui::Rect) {
    let furthest = table.furthest();
    if furthest <= 0.0 {
        return;
    }
    let shown = rect.intersect(ui.clip_rect());
    let window = table.window(shown);
    let mut offset = table.offset;
    if ui.rect_contains_pointer(shown) {
        offset -= ui_kit::take_sideways_wheel(ui);
    }
    let track = window.with_min_y(window.max.y - ui_kit::SIDE_SCROLL);
    let whole = furthest + window.width();
    let id = table.id.with("sideways");
    offset += ui_kit::side_scroll_bar(ui, id, track, (offset, whole));
    let offset = offset.clamp(0.0, furthest);
    if offset > 0.5 {
        ui_kit::name_shade(ui, window);
    }
    ui.data_mut(|d| d.insert_temp(table.id.with("offset"), offset));
    if (offset - table.offset).abs() > 0.01 {
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_columns_never_run_past_the_panel() {
        // Too wide for it, they scroll under the name, which leaves them room (owner, 22 December
        // 2026); they used to be squeezed.
        let (others, room) = (500.0, 290.0);
        let name = name_width(150.0, others, room);
        assert_eq!(name, 150.0);
        assert_eq!(name + (others - furthest(others, room - name)), room);
    }

    #[test]
    fn a_wide_panel_gives_the_name_the_room_left() {
        assert_eq!(name_width(150.0, 300.0, 600.0), 300.0);
        assert_eq!(furthest(300.0, 300.0), 0.0);
    }

    #[test]
    fn a_very_narrow_panel_keeps_every_column_at_its_least() {
        // The name is at its least, and the others keep their own width and scroll.
        assert_eq!(name_width(150.0, 300.0, 50.0), Column::Name.least());
        assert_eq!(furthest(300.0, 20.0), 280.0);
    }
}

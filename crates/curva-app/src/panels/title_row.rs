//! A panel's title row: its name, or a tab per piece, which are its grips, and the controls to
//! hide and close it.

use super::frames::PanelEvent;
use crate::*;

/// The title of piece `index` at `tabs[index]`, in the title row of the panel at `frame`'s
/// rectangle (`frame` is the row, then the panel). On a panel with several pieces it is a tab:
/// clicked, it shows its piece; dragged out of the row, the piece comes out as a panel of its
/// own; let go along the row, the tab moves there.
fn title_tab(
    ui: &egui::Ui,
    place: &layout::Place,
    frame: (egui::Rect, egui::Rect),
    tabs: &[egui::Rect],
    index: usize,
    galley: std::sync::Arc<egui::Galley>,
    iconic: bool,
) -> Option<PanelEvent> {
    let (row, rect) = frame;
    let mut event = None;
    let tab = tabs[index];
    if crate::ui_checks::recording() {
        // The checks find a tab by the piece it shows, to pull it out; nothing else reads this.
        let piece = place.pieces[index];
        ui.ctx()
            .data_mut(|data| data.insert_temp(egui::Id::unique(("ui-checks-tab", piece)), tab));
    }
    let active = index == place.active.min(place.pieces.len() - 1);
    if place.pieces.len() > 1 {
        let response = ui
            .interact(
                tab.expand(ui_kit::TIGHT_GAP / 2.0),
                ui.scope_id().with(("tab", index)),
                egui::Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::Grab);
        // A tab shown as its icon says its name on hover.
        let response = if iconic {
            ui_kit::whole_text(response, galley.text().to_owned())
        } else {
            response
        };
        // A view held over the Layouts tab turns to that list, to be dropped on a layout.
        let over = place.pieces[index] == layout::Piece::Layouts
            && response
                .dnd_hover_payload::<super::views::DraggedView>()
                .is_some();
        let held = response.id.with("view held over");
        let held = ui.animate_bool_with_time(held, over, ui_kit::MENU_AFTER as f32);
        if over && !active && held >= 1.0 {
            return Some(PanelEvent::TabChosen(index));
        }
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let in_row = pointer.is_some_and(|at| row.expand2(egui::vec2(0.0, 10.0)).contains(at));
        if response.double_clicked() {
            event = Some(PanelEvent::Hide);
        } else if response.clicked() {
            event = Some(PanelEvent::TabChosen(index));
        } else if response.dragged()
            && !in_row
            && let Some(at) = pointer
        {
            event = Some(PanelEvent::DragStarted(
                at - rect.min,
                Some(place.pieces[index]),
            ));
        } else if response.drag_stopped()
            && in_row
            && let Some(at) = pointer
        {
            event = Some(PanelEvent::TabMoved(index, tab_slot(tabs, at.x)));
        }
    }
    if iconic {
        let piece = place.pieces[index];
        ui_kit::title_icon_tab(ui, tab, active, |painter, rect, colour| {
            crate::icons::panels::panel_icon(painter, rect, piece, colour);
        });
    } else {
        ui_kit::title_tab(ui, row, tab, galley, active);
    }
    event
}

/// The row a panel of `rect` has for its title: its name or tabs, its grip and its buttons.
pub(crate) fn title_row_in(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        rect.min + egui::Vec2::splat(PANEL_MARGIN),
        egui::vec2(rect.width() - 2.0 * PANEL_MARGIN, TITLE_ROW),
    )
}

/// The centres of the hide arrow at a title row's end and of the close cross before it, as
/// `title_buttons` draws them. The self-driven checks click these same points.
pub(crate) fn title_button_centres(row: egui::Rect) -> (egui::Pos2, egui::Pos2) {
    let hide = egui::pos2(row.max.x - ui_kit::TITLE_BUTTON / 2.0, row.center().y);
    (hide, hide - egui::vec2(TITLE_STEP, 0.0))
}

/// From one button of the title row to the next.
const TITLE_STEP: f32 = ui_kit::TITLE_BUTTON + ui_kit::TIGHT_GAP;

/// Which tabs show as icons rather than names, given each name's `widths`, the `showing` one,
/// the `icon` width, the `spacing` between tabs and the `room` they have: none when all names
/// fit; else every tab but the one showing; else all of them (owner, 25 November 2026).
pub(crate) fn iconic_tabs(
    widths: &[f32],
    showing: usize,
    icon: f32,
    spacing: f32,
    room: f32,
) -> Vec<bool> {
    let gaps = spacing * widths.len().saturating_sub(1) as f32;
    if widths.len() < 2 || widths.iter().sum::<f32>() + gaps <= room {
        return vec![false; widths.len()];
    }
    let others = icon * (widths.len() - 1) as f32;
    let named = widths.get(showing).copied().unwrap_or(icon);
    let keep_name = named + others + gaps <= room;
    (0..widths.len())
        .map(|k| !(keep_name && k == showing))
        .collect()
}

/// Tabs of `widths` side by side, `spacing` apart, from the start of `row`.
fn tab_rects(widths: &[f32], row: egui::Rect, spacing: f32) -> Vec<egui::Rect> {
    widths
        .iter()
        .scan(row.min.x, |left, width| {
            let tab = egui::Rect::from_min_size(
                egui::pos2(*left, row.min.y),
                egui::vec2(*width, TITLE_ROW),
            );
            *left += width + spacing;
            Some(tab)
        })
        .collect()
}

/// Where along a row of tabs a tab let go at `x` lands, as an index among them.
pub(crate) fn tab_slot(tabs: &[egui::Rect], x: f32) -> usize {
    tabs.iter()
        .position(|tab| x < tab.center().x)
        .unwrap_or(tabs.len().saturating_sub(1))
}

/// Whether a panel has a cross of its own: one that floats, or one that a command opened.
fn closes_itself(place: &layout::Place) -> bool {
    matches!(place.dock, layout::Dock::Floating { .. })
        || super::frames::closes_without_asking(&place.pieces)
}

impl Curva {
    /// A panel's title row: a tab per piece, the showing one on a ground of its own, then the grip
    /// and an arrow that hides the panel. The whole row is the grip: dragging a tab of a panel
    /// with several pulls that piece out, dragging elsewhere moves the panel.
    pub(crate) fn panel_title(
        &self,
        ui: &egui::Ui,
        place: &layout::Place,
        rect: egui::Rect,
    ) -> PanelEvent {
        let mut event = PanelEvent::Nothing;
        let font = ui_kit::title_font();
        let row = title_row_in(rect);
        let galleys: Vec<_> = place
            .pieces
            .iter()
            .map(|piece| {
                ui_kit::galley(
                    ui,
                    self.text.render(&Message::new(piece.name_key())),
                    font.clone(),
                )
            })
            .collect();
        if let Some(grabbed) = self.title_grip(ui, row, rect, false) {
            event = grabbed;
        }
        let spacing = ui_kit::TIGHT_GAP;
        let closes = closes_itself(place);
        let names: Vec<f32> = galleys
            .iter()
            .map(|galley| galley.size().x.ceil() + 2.0 * ui_kit::TAB_PAD)
            .collect();
        let showing = place.active.min(place.pieces.len().saturating_sub(1));
        let buttons = if closes { 2.0 } else { 1.0 };
        let room = row.width() - ui_kit::TITLE_GRIP - buttons * TITLE_STEP;
        let iconic = iconic_tabs(&names, showing, TITLE_ROW, spacing, room);
        let widths: Vec<f32> = names
            .iter()
            .zip(&iconic)
            .map(|(name, icon)| if *icon { TITLE_ROW } else { *name })
            .collect();
        let tabs = tab_rects(&widths, row, spacing);
        for (index, galley) in galleys.into_iter().enumerate() {
            let icon = iconic[index];
            if let Some(tabbed) = title_tab(ui, place, (row, rect), &tabs, index, galley, icon) {
                event = tabbed;
            }
        }
        if let Some(button) = self.title_buttons(ui, place, row, rect) {
            event = button;
        }
        event
    }

    /// The head of a panel that floats as a dialog, which moves it, and the cross that closes it.
    /// Print closes with its Cancel.
    pub(crate) fn dialog_head(
        &self,
        ui: &egui::Ui,
        place: &layout::Place,
        rect: egui::Rect,
    ) -> PanelEvent {
        let paged = place.showing() == layout::Piece::Settings;
        let mut head = rect.with_max_y(rect.min.y + ui_kit::DIALOG_HEAD);
        if paged {
            head.min.x += ui_kit::SIDE_NAMES;
        }
        let mut event = self.title_grip(ui, head, rect, true);
        if paged && ui_kit::dialog_cross(ui, head, self.about("ui.panel.close")).clicked() {
            event = Some(PanelEvent::Close);
        }
        event.unwrap_or(PanelEvent::Nothing)
    }

    /// The title row as a whole, which moves the panel, and its menu with Reset layout and, for
    /// one with no buttons of its own (`bare`), Hide.
    pub(crate) fn title_grip(
        &self,
        ui: &egui::Ui,
        row: egui::Rect,
        rect: egui::Rect,
        bare: bool,
    ) -> Option<PanelEvent> {
        let mut event = None;
        let grip = ui
            .interact(
                row,
                ui.scope_id().with("title"),
                egui::Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::Grab);
        if grip.double_clicked() && !bare {
            event = Some(PanelEvent::Hide);
        }
        if grip.drag_started()
            && let Some(at) = grip.interact_pointer_pos()
        {
            event = Some(PanelEvent::DragStarted(at - rect.min, None));
        }
        grip.context_menu(|ui| {
            for (key, chosen) in [
                ("ui.panel.hide", PanelEvent::Hide),
                ("ui.panel.close", PanelEvent::Close),
            ] {
                let offered = bare || matches!(chosen, PanelEvent::Close);
                if offered && ui.button(self.text.render(&Message::new(key))).clicked() {
                    event = Some(chosen);
                    ui.close();
                }
            }
            if ui
                .button(self.text.render(&Message::new("ui.layout.reset")))
                .clicked()
            {
                event = Some(PanelEvent::Reset);
                ui.close();
            }
        });
        event
    }

    /// At the title row's end: the grip's dots, a cross that closes a panel that floats or that a
    /// command opened, and the arrow that hides it, pointing to the edge it hides to. The others
    /// close from the row's menu.
    fn title_buttons(
        &self,
        ui: &egui::Ui,
        place: &layout::Place,
        row: egui::Rect,
        rect: egui::Rect,
    ) -> Option<PanelEvent> {
        let mut event = None;
        let window = self.window_rect;
        let side = self.layout.tucks_to(place.id(), rect, window);
        let edge = self.layout.edge_of(place.id(), rect, window);
        let (hide_at, close_at) = title_button_centres(row);
        let close = egui::Rect::from_center_size(close_at, egui::Vec2::splat(ui_kit::TITLE_BUTTON));
        let hide =
            egui::Rect::from_center_size(hide_at, egui::vec2(ui_kit::TITLE_BUTTON, TITLE_ROW));
        let towards = match edge {
            _ if side == Some(layout::Dock::Left) => egui::vec2(-1.0, 0.0),
            _ if side == Some(layout::Dock::Right) => egui::vec2(1.0, 0.0),
            layout::Edge::Top => egui::vec2(0.0, -1.0),
            layout::Edge::Bottom => egui::vec2(0.0, 1.0),
            layout::Edge::Left => egui::vec2(-1.0, 0.0),
            layout::Edge::Right => egui::vec2(1.0, 0.0),
        };
        let closes = closes_itself(place);
        let last = if closes { close_at } else { hide_at };
        let grip = last - egui::vec2(f32::midpoint(TITLE_STEP, ui_kit::TITLE_GRIP), 0.0);
        ui_kit::grip_dots(ui, grip, 3);
        let hint = self.about(if side.is_some() {
            "ui.panel.fold"
        } else {
            "ui.panel.hide"
        });
        let hidden = ui_kit::title_button(ui, hide, "hide", hint, |painter, at, stroke| {
            ui_kit::chevron(painter, at, towards, stroke);
        });
        ui_checks::note_spot(ui.ctx(), ("fold", place.showing().name_key()), hide);
        if hidden.clicked() {
            event = Some(PanelEvent::Hide);
        }
        if !closes {
            return event;
        }
        let hint = self.about("ui.panel.close");
        let closed = ui_kit::title_button(ui, close, "close", hint, ui_kit::cross);
        if ui
            .ctx()
            .pointer_hover_pos()
            .is_some_and(|p| row.contains(p))
        {
            debug_log_title(ui, &place.pieces, rect, row, hide, close, &hidden, &closed);
        }
        if closed.clicked() {
            event = Some(PanelEvent::Close);
        }
        event
    }
}

/// Checks only (`--ui-checks`): one line per frame while the pointer is in a title row, appended
/// to `title-row.log` in the check's own folder. A normal run writes nothing.
#[allow(clippy::too_many_arguments)]
fn debug_log_title(
    ui: &egui::Ui,
    pieces: &[layout::Piece],
    drawn: egui::Rect,
    row: egui::Rect,
    hide: egui::Rect,
    close: egui::Rect,
    hidden: &egui::Response,
    closed: &egui::Response,
) {
    use std::io::Write;
    let Some(path) = crate::ui_checks::file_in_folder("title-row.log") else {
        return;
    };
    let ctx = ui.ctx();
    let pointer = ctx.pointer_hover_pos();
    let layer_on_top = pointer.and_then(|p| ctx.layer_id_at(p));
    let line = format!(
        "pieces={pieces:?} pointer={pointer:?} drawn={drawn:?} title={row:?} \
         hide_rect={hide:?} close_rect={close:?} hide_hovered={} hide_clicked={} close_hovered={} \
         close_down={} close_clicked={} pointer_over_area={} layer_on_top={layer_on_top:?} \
         ui_layer={:?} any_click={}\n",
        hidden.hovered(),
        hidden.clicked(),
        closed.hovered(),
        closed.is_pointer_button_down_on(),
        closed.clicked(),
        ctx.is_pointer_over_egui(),
        ui.layer_id(),
        ctx.input(|i| i.pointer.any_click()),
    );
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::iconic_tabs;

    #[test]
    fn names_show_while_they_fit_then_icons_take_their_place() {
        let names = [60.0, 70.0, 80.0];
        // All three names and the gaps between them fit.
        assert_eq!(iconic_tabs(&names, 1, 20.0, 10.0, 300.0), [false; 3]);
        // They do not: the one showing keeps its name, the others become icons.
        assert_eq!(
            iconic_tabs(&names, 1, 20.0, 10.0, 150.0),
            [true, false, true]
        );
        // Even that does not fit: all icons.
        assert_eq!(iconic_tabs(&names, 2, 20.0, 10.0, 90.0), [true; 3]);
        // A panel of one piece always shows its name.
        assert_eq!(iconic_tabs(&[500.0], 0, 20.0, 10.0, 90.0), [false]);
    }
}

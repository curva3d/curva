//! The command bar's two islands, floating over the model between the panels at the sides: the
//! groups of the tab, and Transform (`docs/specs/ui-frame.md`, step 4).

use super::Pressed;
use crate::panels::frames::PanelEvent;
use crate::*;

/// The island around what stands at `held`, in the row at `row`.
pub(super) fn around(held: egui::Rect, row: egui::Rect) -> egui::Rect {
    egui::Rect::from_x_y_ranges(held.x_range(), row.y_range()).expand(ui_kit::COMMAND_PAD)
}

impl Curva {
    /// Draws the command bar at `drawn`: each island as wide as what it holds. An empty part of
    /// one moves the bar, and a right-click there hides or closes it. `glowing` lights it while
    /// a panel dragged over it would merge into it.
    pub(crate) fn command_islands(
        &mut self,
        ctx: &egui::Context,
        place: &layout::Place,
        drawn: egui::Rect,
        glowing: bool,
    ) -> PanelEvent {
        let mut event = PanelEvent::Nothing;
        egui::Area::new(egui::Id::NULL.with(("panel", place.id())))
            .fixed_pos(drawn.min)
            .order(egui::Order::Middle)
            .constrain(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(drawn.expand(SHADOW_ROOM));
                // Drawn once their widths are known, under what they hold.
                let under = ui_kit::kept_island(ui);
                // The first island as last drawn: its grip lies under its buttons.
                if let Some(grabbed) = self.island_grip(ui, 0, drawn) {
                    event = grabbed;
                }
                ui_kit::panel_room(ui, drawn.size(), ui_kit::COMMAND_PAD, |ui| {
                    self.command_tabs(ui)
                });
                if let Some(island) = self.command_bar.islands.first() {
                    ui_kit::fill_island(ui, under, *island, self.settings.glass);
                    if glowing {
                        ui_kit::glow::merge_glow(ui, *island);
                    }
                }
                if matches!(place.dock, layout::Dock::Floating { .. })
                    && let Some(resize) = crate::panels::resize::resize_handles(ui, place, drawn)
                {
                    event = resize;
                }
            });
        self.command_bar.moved.take().unwrap_or(event)
    }

    /// The empty part of island `index`, as last drawn, which moves the bar drawn at `bar`.
    fn island_grip(&self, ui: &egui::Ui, index: usize, bar: egui::Rect) -> Option<PanelEvent> {
        let island = *self.command_bar.islands.get(index)?;
        self.title_grip(ui, island, bar, true)
    }

    /// Transform in an island of its own, against the right end of `row`. Returns where its
    /// buttons start.
    pub(super) fn transform_island(
        &mut self,
        ui: &egui::Ui,
        row: egui::Rect,
        pressed: &mut Pressed,
    ) -> f32 {
        let bar = row.expand(ui_kit::COMMAND_PAD);
        let left = self.transform_place(ui, row).0;
        let island = around(row.with_min_x(left), row);
        egui::Area::new(egui::Id::NULL.with("transform island"))
            .fixed_pos(island.min)
            .order(egui::Order::Middle)
            .constrain(false)
            .show(ui.ctx(), |ui| {
                ui.set_clip_rect(island.expand(SHADOW_ROOM));
                let under = ui_kit::kept_island(ui);
                ui_kit::fill_island(ui, under, island, self.settings.glass);
                if let Some(grabbed) = self.title_grip(ui, island, bar, true) {
                    self.command_bar.moved = Some(grabbed);
                }
                self.transform_group(ui, row, pressed);
                ui.allocate_rect(island, egui::Sense::hover());
            });
        left
    }
}

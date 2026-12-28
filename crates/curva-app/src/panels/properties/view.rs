//! What Properties shows with nothing selected: the view in use.

use crate::panels::view_picker::Picked;
use crate::*;
use curva_viewport::StandardView;

/// The views to look from, in the order they are listed.
const VIEWS: [StandardView; 8] = [
    StandardView::Perspective,
    StandardView::TwoPoint,
    StandardView::Top,
    StandardView::Bottom,
    StandardView::Front,
    StandardView::Back,
    StandardView::Left,
    StandardView::Right,
];

impl Curva {
    /// The view in use: how it is drawn, where it looks from and its lens, to save or open again.
    pub(super) fn view_properties(&mut self, ui: &mut egui::Ui) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        if self.in_flat_space() {
            ui_kit::panel_title(ui, &say("ui.properties.none"), "");
            return;
        }
        let pane = &self.panes[self.active];
        let (view, display, camera) = (pane.view, pane.display, pane.camera);
        let title = pane.named.clone().unwrap_or_else(|| say(view_label(view)));
        ui_kit::panel_title(ui, &title, &say("ui.properties.this_view"));
        let mut mode = display;
        ui_kit::field_row(ui, &say("ui.properties.display"), |ui| {
            ui_kit::dropdown(ui, "view display", say(grid::mode_key(display)), |ui| {
                for option in grid::DISPLAY_MODES {
                    ui_kit::pick(ui, &mut mode, option, say(grid::mode_key(option)));
                }
            });
        });
        let mut picked = None;
        let mut from = view;
        ui_kit::field_row(ui, &say("ui.properties.looks_from"), |ui| {
            ui_kit::dropdown(ui, "view looks from", say(view_label(view)), |ui| {
                for option in VIEWS {
                    let row = ui_kit::pick(ui, &mut from, option, say(view_label(option)));
                    if row.changed() {
                        picked = Some(Picked::View(option));
                    }
                }
            });
        });
        // Only a perspective has a lens.
        if !camera.is_parallel() {
            let mut lens = camera.lens_length();
            ui_kit::field_row(ui, &say("ui.view.lens"), |ui| {
                let field = egui::DragValue::new(&mut lens)
                    .range(5.0..=2000.0)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix(" mm");
                if ui.add(field).changed() {
                    picked = Some(Picked::Lens(lens));
                }
            });
        }
        // A plan shows the switch for what lies above its cut (on by default, kept per view).
        let mut above = self.pane_shows_above(self.active);
        let plan = view == StandardView::Top;
        let above_toggled =
            plan && self.switch_row(ui, &say("ui.properties.show_above"), &mut above);
        // A plan's shadows of its objects, under its lines: off by default, kept per pane.
        let mut shadows = self.pane_shows_shadows(self.active);
        let shadows_toggled =
            plan && self.switch_row(ui, &say("ui.properties.show_shadows"), &mut shadows);
        let names = ["ui.properties.save_view", "ui.properties.duplicate_view"].map(say);
        let clicked = ui_kit::foot_buttons(ui, names.each_ref().map(String::as_str), false);
        if above_toggled {
            self.set_pane_shows_above(self.active, above);
        }
        if shadows_toggled {
            self.set_pane_shows_shadows(self.active, shadows);
        }
        if mode != display {
            self.panes[self.active].set_display(mode);
        }
        if let Some(picked) = picked {
            self.look(picked);
        }
        match clicked {
            Some(0) => self.processor.submit(&mut self.doc, "NamedView"),
            Some(_) => self.duplicate_view(),
            None => {}
        }
    }
}

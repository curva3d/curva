//! A detail's and a clipping plane's own properties.

use crate::*;
use curva_document::layouts::scale_text;

/// The views a detail can be given, as they are listed.
const DETAIL_VIEWS: [&str; 7] = [
    "Top",
    "Bottom",
    "Front",
    "Back",
    "Right",
    "Left",
    "Perspective",
];

/// The scales offered: 1:1 to 1:1000, then those that enlarge.
const DETAIL_SCALES: [f64; 15] = [
    1.0,
    1.0 / 2.0,
    1.0 / 5.0,
    1.0 / 10.0,
    1.0 / 20.0,
    1.0 / 25.0,
    1.0 / 50.0,
    1.0 / 100.0,
    1.0 / 200.0,
    1.0 / 250.0,
    1.0 / 500.0,
    1.0 / 1000.0,
    2.0,
    5.0,
    10.0,
];

impl Curva {
    /// A selected detail's view, scale, display mode and lock (spec `layouts.md` §2).
    pub(super) fn detail_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        let Some((_, detail)) = self.doc.detail_of(frame).map(|(l, d)| (l, d.clone())) else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut changed = detail.clone();
        let shown = changed.projection.clone();
        ui_kit::field_row(ui, &say("ui.detail.projection"), |ui| {
            ui_kit::dropdown(ui, "detail projection", shown, |ui| {
                for key in DETAIL_VIEWS {
                    ui_kit::pick(ui, &mut changed.projection, key.to_owned(), key);
                }
            });
        });
        // Another standard view looks its own way; a turned flat view keeps its scale.
        if changed.projection != detail.projection {
            changed.look = None;
            changed.scale =
                (changed.projection != "Perspective").then(|| changed.scale.unwrap_or(0.01));
        }
        if let Some(scale) = changed.scale {
            ui_kit::field_row(ui, &say("ui.detail.scale"), |ui| {
                ui_kit::dropdown(ui, "detail scale", scale_text(scale), |ui| {
                    for value in DETAIL_SCALES {
                        let chosen = (scale - value).abs() < 1e-12;
                        if ui_kit::choice(ui, chosen, scale_text(value)).clicked() {
                            changed.scale = Some(value);
                        }
                    }
                });
            });
        }
        let shown = changed.display.clone();
        ui_kit::field_row(ui, &say("ui.detail.display"), |ui| {
            ui_kit::dropdown(ui, "detail display", shown, |ui| {
                for mode in ["Wireframe", "Shaded", "Ghosted"] {
                    ui_kit::pick(ui, &mut changed.display, mode.to_owned(), mode);
                }
            });
        });
        self.switch_row(ui, &say("ui.detail.locked"), &mut changed.locked);
        if changed != detail {
            self.undoable(|doc| doc.change_detail(frame, |d| *d = changed));
        }
    }

    /// A selected clipping plane's side, section fill and the viewports it cuts (spec
    /// `layouts.md` §3).
    pub(super) fn clipping_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        use curva_document::clipping::{ClipView, SectionFill};
        let Some(plane) = self.doc.clipping_plane_of(frame).cloned() else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut changed = plane.clone();
        self.switch_row(ui, &say("ui.clipping.flipped"), &mut changed.flipped);
        let mut filled = matches!(changed.section, SectionFill::Solid(_));
        let mut colour = match changed.section {
            SectionFill::Solid(colour) => colour,
            SectionFill::None => match SectionFill::default() {
                SectionFill::Solid(colour) => colour,
                SectionFill::None => [0.5; 3],
            },
        };
        let words = ["ui.clipping.no_fill", "ui.clipping.solid_fill"].map(say);
        ui_kit::field_row(ui, &say("ui.clipping.fill"), |ui| {
            if filled {
                ui_kit::row_colour(ui, &mut colour);
            }
            let shown = words[usize::from(filled)].clone();
            ui_kit::dropdown(ui, "section fill", shown, |ui| {
                for (value, word) in [false, true].into_iter().zip(&words) {
                    ui_kit::pick(ui, &mut filled, value, word);
                }
            });
        });
        changed.section = if filled {
            SectionFill::Solid(colour)
        } else {
            SectionFill::None
        };
        ui_kit::field_group(ui, &say("ui.clipping.views"));
        ui.horizontal_wrapped(|ui| {
            for (slot, pane) in self.panes.iter().enumerate() {
                let name = self.text.render(&Message::new(view_label(pane.view)));
                let view = ClipView::Viewport(slot);
                let mut on = changed.views.contains(&view);
                if ui_kit::toggle(ui, &mut on, name).changed() {
                    changed.views.retain(|v| *v != view);
                    if on {
                        changed.views.push(view);
                    }
                }
            }
        });
        if changed != plane {
            self.undoable(|doc| doc.change_clipping_plane(frame, |c| *c = changed));
        }
    }
}

//! A detail's and a clipping plane's own properties.

use crate::panels::opo_properties::committed_drag;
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
    /// An open sheet's own properties, shown when nothing is selected on it: its drawing margins,
    /// left, top, right and bottom, in millimetres (spec `layouts-and-views-panels.md` §3). The
    /// print margin is not touched.
    pub(super) fn sheet_properties(&mut self, ui: &mut egui::Ui, layout: u64) {
        let Some((name, margins)) = self
            .doc
            .layout(layout)
            .map(|l| (l.name.clone(), l.margins()))
        else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::panel_title(ui, &name, &say("ui.layout.properties"));
        let mut edited = margins;
        let mut changed = false;
        let sides = [
            "ui.layout.margin_left",
            "ui.layout.margin_top",
            "ui.layout.margin_right",
            "ui.layout.margin_bottom",
        ];
        for (side, key) in sides.into_iter().enumerate() {
            let label = say(key);
            let id = ui.scope_id().with(("sheet margin", layout, side));
            let typed = ui_kit::field_row(ui, &label, |ui| {
                committed_drag(ui, id, margins[side], |number| {
                    ui_kit::number_or(number, true, String::new())
                        .speed(0.5)
                        .range(0.0..=f64::MAX)
                        .suffix(" mm")
                })
            });
            if let Some(typed) = typed {
                edited[side] = typed;
                changed = true;
            }
        }
        if changed {
            self.undoable(|doc| {
                doc.set_layout_margins(layout, edited);
            });
        }
    }

    /// A selected detail's view, scale, display mode and lock (spec `layouts.md` §2).
    pub(super) fn detail_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        let Some((layout, detail)) = self.doc.detail_of(frame).map(|(l, d)| (l, d.clone())) else {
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
        let resized = self.detail_size(ui, layout, frame);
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
        if let Some([width, height]) = resized {
            self.undoable(|doc| {
                doc.resize_detail(frame, width, height);
            });
        }
    }

    /// A detail's width and height, in millimetres on the sheet: the size it is to have, in the
    /// sheet's unit, once one was typed or dragged.
    fn detail_size(&self, ui: &mut egui::Ui, layout: u64, frame: u64) -> Option<[f64; 2]> {
        let paper = self
            .doc
            .layout(layout)
            .map_or(1.0, |l| l.unit.millimetres());
        let details = self.doc.details_on(layout);
        let (_, [low, high]) = details.into_iter().find(|(d, _)| d.frame == frame)?;
        let size = [high[0] - low[0], high[1] - low[1]];
        let mut resized = None;
        for (axis, label) in ["ui.detail.width", "ui.detail.height"]
            .into_iter()
            .enumerate()
        {
            let label = self.text.render(&Message::new(label));
            let key = ui.scope_id().with(("detail size", frame, axis));
            let typed = ui_kit::field_row(ui, &label, |ui| {
                committed_drag(ui, key, size[axis] * paper, |number| {
                    ui_kit::number_or(number, true, String::new())
                        .speed(1.0)
                        .range(1.0..=f64::MAX)
                        .suffix(" mm")
                })
            });
            if let Some(typed) = typed {
                let mut sized = size;
                sized[axis] = typed / paper;
                resized = Some(sized);
            }
        }
        resized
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

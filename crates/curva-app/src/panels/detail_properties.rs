//! The Properties rows of a selected detail: its view, scale, display, lock, frame size, title and print
//! setting, and the typed scale field. Moved out of `properties.rs`; no change in behaviour.

use crate::*;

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

/// The width and height rows of a selected detail, in millimetres on the sheet: the size it gives when one is typed.
fn size_rows(
    ui: &mut egui::Ui,
    labels: [String; 2],
    doc: &Document,
    layout: u64,
    frame: u64,
    locked: bool,
) -> Option<[f64; 2]> {
    let paper_mm = doc.layout(layout).map_or(1.0, |l| l.unit.millimetres());
    let size = doc
        .details_on(layout)
        .into_iter()
        .find(|(d, _)| d.frame == frame)
        .map_or([0.0; 2], |(_, [low, high])| {
            [high[0] - low[0], high[1] - low[1]]
        });
    let mut resized = None;
    for (axis, label) in labels.into_iter().enumerate() {
        ui.label(label);
        let mut mm = size[axis] * paper_mm;
        let edit = egui::DragValue::new(&mut mm)
            .speed(1.0)
            .range(1.0..=f64::MAX)
            .suffix(" mm");
        // A locked detail shows its size as it is: the rows cannot take a value.
        if ui.add_enabled(!locked, edit).changed() {
            let mut sized = size;
            sized[axis] = mm / paper_mm;
            resized = Some(sized);
        }
        ui.end_row();
    }
    resized
}

impl Curva {
    /// A selected detail's view, scale, display mode and lock (spec `layouts.md` §2).
    pub(super) fn detail_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        let Some((layout, detail)) = self.doc.detail_of(frame).map(|(l, d)| (l, d.clone())) else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.detail"));
        let mut changed = detail.clone();
        let mut resized: Option<[f64; 2]> = None;
        // The title: shown or not, and a number typed over the automatic one (empty takes it back).
        let was_shown = self.doc.detail_title(frame).is_some_and(|t| t.shown);
        let mut title_shown = was_shown;
        let was_print_frame = !self.doc.frame_printed_off(frame);
        let mut print_frame = was_print_frame;
        let typed_number = self
            .doc
            .detail_title(frame)
            .and_then(|t| t.number.clone())
            .unwrap_or_default();
        let mut title_number = typed_number.clone();
        let mut title_lost_focus = false;
        egui::Grid::new("detail properties").show(ui, |ui| {
            projection_row(ui, &say, detail.locked, &mut changed.projection);
            // Another standard view looks its own way; a turned flat view keeps its scale.
            if changed.projection != detail.projection {
                changed.look = None;
                changed.scale =
                    (changed.projection != "Perspective").then(|| changed.scale.unwrap_or(0.01));
            }
            if let Some(scale) = changed.scale {
                scale_row(ui, frame, detail.locked, scale, &mut changed.scale, &say);
            }
            resized = size_rows(
                ui,
                [say("ui.detail.width"), say("ui.detail.height")],
                &self.doc,
                layout,
                frame,
                detail.locked,
            )
            .or(resized);
            ui.label(say("ui.detail.display"));
            ui_kit::dropdown(ui, "detail display", changed.display.clone(), |ui| {
                for mode in ["Wireframe", "Shaded", "Ghosted"] {
                    ui_kit::pick(ui, &mut changed.display, mode.to_owned(), mode);
                }
            });
            ui.end_row();
            ui.label(say("ui.detail.locked"));
            ui_kit::tick(ui, &mut changed.locked);
            ui.end_row();
            title_lost_focus = title_rows(
                ui,
                &say,
                &mut title_shown,
                &mut print_frame,
                &mut title_number,
            );
        });
        if print_frame != was_print_frame {
            self.undoable(|doc| {
                doc.set_frame_printed_off(frame, !print_frame);
            });
        }
        if title_shown != was_shown {
            self.undoable(|doc| {
                doc.set_detail_title_shown(frame, title_shown);
            });
        }
        if title_lost_focus && title_number != typed_number {
            let number = title_number.clone();
            self.undoable(|doc| {
                doc.set_detail_title_number(frame, Some(number));
            });
        }
        self.commit_detail(frame, &detail, changed, resized);
    }
}

/// A detail's scale typed as a ratio, `1:75` or `75`, under the scale list: Enter or leaving the field
/// sets it when it reads as a scale, and a field left as it was keeps the scale.
fn typed_scale(ui: &mut egui::Ui, frame: u64, scale: f64, out: &mut Option<f64>) {
    let id = egui::Id::new(("detail scale typed", frame));
    let mut typed: String = ui
        .data(|data| data.get_temp(id))
        .unwrap_or_else(|| curva_document::layouts::scale_text(scale));
    let edit = ui.add(egui::TextEdit::singleline(&mut typed).desired_width(64.0));
    if edit.lost_focus() {
        let ratio = curva_document::layouts::parse_typed_scale(typed.trim());
        if let Some(value) = ratio.filter(|v| *v > 0.0 && v.is_finite()) {
            *out = Some(value);
        }
        ui.data_mut(|data| data.remove::<String>(id));
    } else if edit.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, typed));
    }
}

/// The scale row of a flat detail: the usual scales to pick from, and a typed ratio under them.
fn scale_row(
    ui: &mut egui::Ui,
    frame: u64,
    locked: bool,
    scale: f64,
    out: &mut Option<f64>,
    say: &dyn Fn(&'static str) -> String,
) {
    ui.label(say("ui.detail.scale"));
    if locked {
        ui.label(curva_document::layouts::scale_text(scale));
    } else {
        ui_kit::dropdown(
            ui,
            "detail scale",
            curva_document::layouts::scale_text(scale),
            |ui| {
                for n in [
                    1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0, 1000.0,
                ] {
                    let value = 1.0 / n;
                    if ui_kit::choice(
                        ui,
                        (scale - value).abs() < 1e-12,
                        curva_document::layouts::scale_text(value),
                    )
                    .clicked()
                    {
                        *out = Some(value);
                    }
                }
                for n in [2.0, 5.0, 10.0] {
                    if ui_kit::choice(
                        ui,
                        (scale - n).abs() < 1e-12,
                        curva_document::layouts::scale_text(n),
                    )
                    .clicked()
                    {
                        *out = Some(n);
                    }
                }
            },
        );
        typed_scale(ui, frame, scale, out);
    }
    ui.end_row();
}

/// The title, print and title-number rows of a selected detail. Returns whether the number's field lost focus.
fn title_rows(
    ui: &mut egui::Ui,
    say: &dyn Fn(&'static str) -> String,
    title_shown: &mut bool,
    print_frame: &mut bool,
    title_number: &mut String,
) -> bool {
    ui.label(say("ui.detail.title"));
    ui_kit::tick(ui, title_shown);
    ui.end_row();
    ui.label(say("ui.detail.print_frame"));
    ui_kit::tick(ui, print_frame);
    ui.end_row();
    ui.label(say("ui.detail.title_number"));
    let edit = ui.add(egui::TextEdit::singleline(title_number).desired_width(60.0));
    ui.end_row();
    edit.lost_focus()
}

/// The projection row of a selected detail: its view, which a locked detail shows but cannot change.
fn projection_row(
    ui: &mut egui::Ui,
    say: &dyn Fn(&'static str) -> String,
    locked: bool,
    projection: &mut String,
) {
    ui.label(say("ui.detail.projection"));
    // A locked detail keeps its view: its projection is shown, not changed.
    if locked {
        ui.label(projection.clone());
    } else {
        ui_kit::dropdown(ui, "detail projection", projection.clone(), |ui| {
            for key in DETAIL_VIEWS {
                ui_kit::pick(ui, projection, key.to_owned(), key);
            }
        });
    }
    ui.end_row();
}

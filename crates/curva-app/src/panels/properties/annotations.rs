//! A leader's, a dot's, a section line's, a hatch's, a dimension's and a text's own properties.

use crate::panels::setting_units::MeasureField;
use crate::*;
use curva_document::Measure;

impl Curva {
    /// A selected leader's note and landing, changed in place (spec `annotation.md` §4); each
    /// change is one undo step.
    pub(super) fn leader_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        leader: &curva_document::annotation::Leader,
    ) {
        use curva_document::annotation::Annotation;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut changed = leader.clone();
        ui.add(
            egui::TextEdit::multiline(&mut changed.content)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        self.switch_row(ui, &say("ui.leader.landing"), &mut changed.landing);
        if changed != *leader && !changed.content.trim().is_empty() {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Leader(changed)));
            });
        }
    }

    /// A selected dot's text, secondary text and height, as Rhino's Dot Properties; each change
    /// is one undo step.
    pub(super) fn dot_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        dot: &curva_document::annotation::Dot,
    ) {
        use curva_document::annotation::Annotation;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut changed = dot.clone();
        ui.add(
            egui::TextEdit::multiline(&mut changed.content)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui_kit::field_row(ui, &say("ui.dot.secondary"), |ui| {
            ui.add(ui_kit::value_field(&mut changed.secondary));
        });
        ui_kit::field_row(ui, &say("ui.dot.height"), |ui| {
            ui.add(egui::DragValue::new(&mut changed.height).range(4.0..=144.0));
        });
        if changed != *dot && !changed.content.trim().is_empty() {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Dot(changed)));
            });
        }
    }

    /// A selected section line's reference, depth and side; each change is one undo step.
    pub(super) fn section_line_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        line: &curva_document::section_line::SectionLine,
    ) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut reference = line.reference.clone();
        ui_kit::field_row(ui, &say("ui.sectionline.reference"), |ui| {
            ui.add(ui_kit::value_field(&mut reference));
        });
        // OPO's rows keep a length in metres; the record keeps it in the model's unit.
        let unit = self.doc.state().unit;
        let metres = unit.millimetres() / 1000.0;
        let key = egui::Id::unique(("section line depth", id));
        let depth = ui_kit::field_row(ui, &say("ui.sectionline.depth"), |ui| {
            let kept = Some(line.depth * metres);
            Measure::length(unit).edit(ui, key, kept, String::new(), &(0.001..=100.0), 0.1)
        });
        let mut flip = line.flip;
        self.switch_row(ui, &say("ui.sectionline.flip"), &mut flip);
        if flip != line.flip {
            self.undoable(|doc| {
                doc.flip_section_line(id);
            });
        }
        if let Some(depth) = depth {
            self.undoable(|doc| {
                doc.set_section_line_depth(id, depth / metres);
            });
        }
        if reference != line.reference && !reference.trim().is_empty() {
            self.undoable(|doc| {
                doc.set_section_line_reference(id, &reference);
            });
        }
    }

    /// A selected hatch's pattern, scale and rotation, as Rhino's Hatch properties; each change
    /// is one undo step.
    pub(super) fn hatch_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        hatch: &curva_document::annotation::Hatch,
    ) {
        use curva_document::annotation::Annotation;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut changed = hatch.clone();
        let patterns = self.doc.state().patterns();
        let shown = changed.pattern.clone();
        ui_kit::field_row(ui, &say("ui.hatch.pattern"), |ui| {
            ui_kit::dropdown(ui, ("hatch pattern", id), shown, |ui| {
                for pattern in &patterns {
                    let name = pattern.name.clone();
                    let row = ui_kit::pick(ui, &mut changed.pattern, name, &pattern.name);
                    ui_kit::described_beside(row, || pattern.description.clone().into());
                }
            });
        });
        ui_kit::field_row(ui, &say("ui.hatch.scale"), |ui| {
            ui.add(
                egui::DragValue::new(&mut changed.scale)
                    .range(1e-6..=1e6)
                    .speed(0.01 * hatch.scale),
            );
        });
        let mut degrees = changed.rotation.to_degrees();
        ui_kit::field_row(ui, &say("ui.hatch.rotation"), |ui| {
            ui.add(egui::DragValue::new(&mut degrees).speed(1.0).suffix("°"));
        });
        if (degrees - hatch.rotation.to_degrees()).abs() > 1e-9 {
            changed.rotation = degrees.to_radians();
        }
        if changed != *hatch {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Hatch(changed)));
            });
        }
    }

    /// A selected dimension's value and its text, which can replace the value with typed text
    /// where `<>` stands for it, as in Rhino (spec `annotation.md` §3).
    pub(super) fn dimension_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        dimension: &curva_document::annotation::Annotation,
    ) {
        use curva_document::annotation::Annotation;
        match dimension {
            Annotation::Leader(leader) => return self.leader_properties(ui, id, leader),
            Annotation::Dot(dot) => return self.dot_properties(ui, id, dot),
            Annotation::Hatch(hatch) => return self.hatch_properties(ui, id, hatch),
            // Worked out from the document; nothing of their own to edit here yet.
            Annotation::ScaleBar(_) | Annotation::Table(_) | Annotation::Level(_) => return,
            Annotation::Slope(_) => return,
            _ => {}
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let value = match dimension {
            Annotation::Text(_)
            | Annotation::Leader(_)
            | Annotation::Dot(_)
            | Annotation::Hatch(_)
            | Annotation::ScaleBar(_)
            | Annotation::NorthArrow(_)
            | Annotation::Table(_)
            | Annotation::Level(_)
            | Annotation::Slope(_) => {
                return;
            }
            Annotation::Dimension(d) => self.doc.length_text(d.value()),
            Annotation::Radial(r) => {
                let mark = if r.diameter { "Ø" } else { "R" };
                format!("{mark}{}", self.doc.length_text(r.value()))
            }
            Annotation::Angle(a) => format!("{:.2}°", a.value()),
            Annotation::Ordinate(o) => self.doc.length_text(o.value()),
            Annotation::ArcLength(a) => self.doc.length_text(a.value()),
        };
        ui_kit::fact_row(ui, &say("ui.dimension.value"), &value);
        let held = dimension.dimension_text().cloned().flatten();
        let mut typed = held.clone().unwrap_or_else(|| "<>".to_owned());
        ui_kit::field_row(ui, &say("ui.dimension.text"), |ui| {
            ui.add(ui_kit::value_field(&mut typed));
        });
        let text = (typed.trim() != "<>" && !typed.trim().is_empty()).then_some(typed);
        if text != held {
            let changed = dimension.with_dimension_text(text);
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(changed));
            });
        }
    }

    /// A selected text's words, height and alignment, changed in place (spec `annotation.md`
    /// §2); each change is one undo step.
    pub(super) fn text_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        text: &curva_document::annotation::Text,
    ) {
        use curva_document::annotation::{Annotation, TextAlign};
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let mut changed = text.clone();
        ui.add(
            egui::TextEdit::multiline(&mut changed.content)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui_kit::field_row(ui, &say("ui.text.height"), |ui| {
            ui.add(
                egui::DragValue::new(&mut changed.height)
                    .range(1e-6..=1e9)
                    .speed(0.05 * text.height.max(1e-3)),
            );
        });
        let aligns = [TextAlign::Left, TextAlign::Centre, TextAlign::Right];
        let words = ["ui.text.left", "ui.text.centre", "ui.text.right"].map(say);
        let at = aligns.iter().position(|a| *a == changed.align).unwrap_or(0);
        ui_kit::field_row(ui, &say("ui.text.align"), |ui| {
            ui_kit::dropdown(ui, ("text align", id), words[at].clone(), |ui| {
                for (align, word) in aligns.into_iter().zip(&words) {
                    ui_kit::pick(ui, &mut changed.align, align, word);
                }
            });
        });
        // A table's columns: each one's width, and how its cells line up.
        let column_label = say("ui.text.column");
        for (n, column) in changed.columns.iter_mut().enumerate() {
            ui_kit::field_row(ui, &format!("{column_label} {}", n + 1), |ui| {
                ui.add(
                    egui::DragValue::new(&mut column.width)
                        .range(1e-6..=1e9)
                        .speed(0.5),
                );
                let at = aligns.iter().position(|a| *a == column.align).unwrap_or(0);
                ui_kit::dropdown(ui, ("column align", id, n), words[at].clone(), |ui| {
                    for (align, word) in aligns.into_iter().zip(&words) {
                        ui_kit::pick(ui, &mut column.align, align, word);
                    }
                });
            });
        }
        if changed != *text && !changed.content.trim().is_empty() {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Text(changed)));
            });
        }
    }
}

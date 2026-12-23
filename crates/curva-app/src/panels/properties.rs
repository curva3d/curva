//! The Properties panel.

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

impl Curva {
    /// A selected detail's view, scale, display mode and lock (spec `layouts.md` §2).
    fn detail_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        let Some((_, detail)) = self.doc.detail_of(frame).map(|(l, d)| (l, d.clone())) else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.detail"));
        let mut changed = detail.clone();
        egui::Grid::new("detail properties").show(ui, |ui| {
            ui.label(say("ui.detail.projection"));
            ui_kit::dropdown(ui, "detail projection", changed.projection.clone(), |ui| {
                for key in DETAIL_VIEWS {
                    ui_kit::pick(ui, &mut changed.projection, key.to_owned(), key);
                }
            });
            ui.end_row();
            // Another standard view looks its own way; a turned flat view keeps its scale.
            if changed.projection != detail.projection {
                changed.look = None;
                changed.scale =
                    (changed.projection != "Perspective").then(|| changed.scale.unwrap_or(0.01));
            }
            if let Some(scale) = changed.scale {
                ui.label(say("ui.detail.scale"));
                ui_kit::dropdown(
                    ui,
                    "detail scale",
                    curva_document::layouts::scale_text(scale),
                    |ui| {
                        for n in [
                            1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 250.0, 500.0,
                            1000.0,
                        ] {
                            let value = 1.0 / n;
                            if ui_kit::choice(
                                ui,
                                (scale - value).abs() < 1e-12,
                                curva_document::layouts::scale_text(value),
                            )
                            .clicked()
                            {
                                changed.scale = Some(value);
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
                                changed.scale = Some(n);
                            }
                        }
                    },
                );
                ui.end_row();
            }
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
        });
        if changed != detail {
            self.undoable(|doc| doc.change_detail(frame, |d| *d = changed));
        }
    }

    /// A selected clipping plane's side, section fill and the viewports it cuts (spec
    /// `layouts.md` §3).
    fn clipping_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        use curva_document::clipping::{ClipView, SectionFill};
        let Some(plane) = self.doc.clipping_plane_of(frame).cloned() else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.clipping"));
        let mut changed = plane.clone();
        ui_kit::toggle(ui, &mut changed.flipped, say("ui.clipping.flipped"));
        ui.horizontal(|ui| {
            ui.label(say("ui.clipping.fill"));
            let mut filled = matches!(changed.section, SectionFill::Solid(_));
            ui_kit::either(
                ui,
                &mut filled,
                [say("ui.clipping.no_fill"), say("ui.clipping.solid_fill")],
            );
            let mut colour = match changed.section {
                SectionFill::Solid(colour) => colour,
                SectionFill::None => match SectionFill::default() {
                    SectionFill::Solid(colour) => colour,
                    SectionFill::None => [0.5; 3],
                },
            };
            if filled {
                ui.color_edit_button_rgb(&mut colour);
                changed.section = SectionFill::Solid(colour);
            } else {
                changed.section = SectionFill::None;
            }
        });
        ui.label(say("ui.clipping.views"));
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

    /// A selected leader's note and landing, changed in place (spec `annotation.md` §4); each
    /// change is one undo step.
    fn leader_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        leader: &curva_document::annotation::Leader,
    ) {
        use curva_document::annotation::Annotation;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.leader"));
        let mut changed = leader.clone();
        ui.add(
            egui::TextEdit::multiline(&mut changed.content)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui_kit::toggle(ui, &mut changed.landing, say("ui.leader.landing"));
        if changed != *leader && !changed.content.trim().is_empty() {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Leader(changed)));
            });
        }
    }

    /// A selected dot's text, secondary text and height, as Rhino's Dot Properties; each change
    /// is one undo step.
    fn dot_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        dot: &curva_document::annotation::Dot,
    ) {
        use curva_document::annotation::Annotation;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.dot"));
        let mut changed = dot.clone();
        ui.add(
            egui::TextEdit::multiline(&mut changed.content)
                .desired_rows(2)
                .desired_width(f32::INFINITY),
        );
        ui.label(say("ui.dot.secondary"));
        ui.add(ui_kit::field(&mut changed.secondary).desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            ui.label(say("ui.dot.height"));
            ui.add(egui::DragValue::new(&mut changed.height).range(4.0..=144.0));
        });
        if changed != *dot && !changed.content.trim().is_empty() {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Dot(changed)));
            });
        }
    }

    /// A selected hatch's pattern, scale and rotation, as Rhino's Hatch properties; each change
    /// is one undo step.
    fn hatch_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        hatch: &curva_document::annotation::Hatch,
    ) {
        use curva_document::annotation::Annotation;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.hatch"));
        let mut changed = hatch.clone();
        let patterns = self.doc.state().patterns();
        ui_kit::dropdown(ui, ("hatch pattern", id), changed.pattern.clone(), |ui| {
            for pattern in &patterns {
                let row = ui_kit::pick(
                    ui,
                    &mut changed.pattern,
                    pattern.name.clone(),
                    &pattern.name,
                );
                ui_kit::described_beside(row, || pattern.description.clone().into());
            }
        });
        ui.horizontal(|ui| {
            ui.label(say("ui.hatch.scale"));
            ui.add(
                egui::DragValue::new(&mut changed.scale)
                    .range(1e-6..=1e6)
                    .speed(0.01 * hatch.scale),
            );
        });
        let mut degrees = changed.rotation.to_degrees();
        ui.horizontal(|ui| {
            ui.label(say("ui.hatch.rotation"));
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
    fn dimension_properties(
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
            Annotation::ScaleBar(_) | Annotation::Table(_) => return,
            _ => {}
        }
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.dimension"));
        let value = match dimension {
            Annotation::Text(_)
            | Annotation::Leader(_)
            | Annotation::Dot(_)
            | Annotation::Hatch(_)
            | Annotation::ScaleBar(_)
            | Annotation::Table(_) => {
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
        ui.label(
            self.text
                .render(&Message::with("ui.dimension.value", vec![value])),
        );
        let held = dimension.dimension_text().cloned().flatten();
        let mut typed = held.clone().unwrap_or_else(|| "<>".to_owned());
        ui.horizontal(|ui| {
            ui.label(say("ui.dimension.text"));
            ui.add(ui_kit::field(&mut typed).desired_width(ui_kit::LONG_BOX));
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
    fn text_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        text: &curva_document::annotation::Text,
    ) {
        use curva_document::annotation::{Annotation, TextAlign};
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.text"));
        let mut changed = text.clone();
        ui.add(
            egui::TextEdit::multiline(&mut changed.content)
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            ui.label(say("ui.text.height"));
            ui.add(
                egui::DragValue::new(&mut changed.height)
                    .range(1e-6..=1e9)
                    .speed(0.05 * text.height.max(1e-3)),
            );
        });
        ui.horizontal(|ui| {
            let aligns = [TextAlign::Left, TextAlign::Centre, TextAlign::Right];
            let words = ["ui.text.left", "ui.text.centre", "ui.text.right"].map(say);
            let at = aligns.iter().position(|a| *a == changed.align).unwrap_or(0);
            if let Some(index) = ui_kit::segmented(ui, &words, at) {
                changed.align = aligns[index];
            }
        });
        if changed != *text && !changed.content.trim().is_empty() {
            self.undoable(|doc| {
                doc.replace_shape(id, Shape::Annotation(Annotation::Text(changed)));
            });
        }
    }

    pub(crate) fn properties_panel(&mut self, ui: &mut egui::Ui) {
        ui_kit::heading(ui, self.text.render(&Message::new("ui.properties")));
        let selection = self.doc.selection();
        if selection.is_empty() {
            ui.label(self.text.render(&Message::new("ui.properties.none")));
            return;
        }
        ui.label(self.text.render(&Message::with(
            "ui.properties.count",
            vec![selection.len().to_string()],
        )));
        if let [only] = selection.as_slice() {
            self.detail_properties(ui, *only);
            self.clipping_properties(ui, *only);
            self.shape_properties(ui, *only);
        }
        self.layer_property(ui, &selection);
        self.colour_property(ui, &selection);
        self.width_property(ui, &selection);
        self.linetype_property(ui, &selection);
    }

    /// What the one selected object `only` is, with its own properties: a text's or a
    /// dimension's, a block instance's definition, a curve's length, a solid's volume or a
    /// surface's area.
    fn shape_properties(&mut self, ui: &mut egui::Ui, only: u64) {
        let Some(object) = self.doc.state().objects.iter().find(|o| o.id == only) else {
            return;
        };
        let id = object.id;
        match &object.shape {
            Shape::Annotation(curva_document::annotation::Annotation::Text(text)) => {
                let (id, text) = (object.id, text.clone());
                self.text_properties(ui, id, &text);
            }
            Shape::Annotation(dimension) => {
                let (id, dimension) = (object.id, dimension.clone());
                self.dimension_properties(ui, id, &dimension);
            }
            // As `What` describes them (#414): closed or open, and how many points and faces.
            Shape::Mesh(mesh) => {
                let kind = if mesh.is_closed() {
                    "ui.properties.mesh_closed"
                } else {
                    "ui.properties.mesh_open"
                };
                let counts = vec![
                    mesh.vertices().len().to_string(),
                    mesh.faces().count().to_string(),
                ];
                ui.label(self.text.render(&Message::new(kind)));
                ui.label(
                    self.text
                        .render(&Message::with("ui.properties.mesh_counts", counts)),
                );
            }
            Shape::SubD(subd) => {
                let counts = vec![
                    subd.cage().vertices().len().to_string(),
                    subd.cage().faces().count().to_string(),
                ];
                ui.label(self.text.render(&Message::new("ui.properties.subd")));
                ui.label(
                    self.text
                        .render(&Message::with("ui.properties.subd_counts", counts)),
                );
            }
            Shape::Opo(opo) => {
                let (id, opo) = (object.id, opo.clone());
                let kind = opo.opo_type.clone();
                ui.label(
                    self.text
                        .render(&Message::with("ui.properties.opo", vec![kind])),
                );
                self.opo_properties(ui, id, &opo);
            }
            Shape::Instance(instance) => {
                let definition = instance.definition;
                self.instance_properties(ui, definition);
            }
            Shape::Curve(curve) => {
                ui.label(self.text.render(&Message::new(curve_kind(curve))));
                if let Ok(length) = curve.length() {
                    ui.label(self.text.render(&Message::with(
                        "ui.properties.length",
                        vec![format!("{length:.3}")],
                    )));
                }
                if let Some(line) = self.doc.section_line(id).cloned() {
                    self.section_line_properties(ui, id, &line);
                }
            }
            Shape::Body(_) => {
                self.body_properties(ui, id);
            }
        }
        self.made_from_property(ui, id);
    }

    /// An instance's block name, the definition it draws.
    fn instance_properties(&mut self, ui: &mut egui::Ui, definition: u64) {
        let name = self
            .doc
            .definitions()
            .iter()
            .find(|d| d.id == definition)
            .map_or_else(String::new, |d| d.name.clone());
        ui.label(
            self.text
                .render(&Message::with("ui.properties.instance", vec![name])),
        );
    }

    /// A selected section line's reference, depth and side; each change is one undo step.
    fn section_line_properties(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        line: &curva_document::section_line::SectionLine,
    ) {
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.sectionline"));
        let mut reference = line.reference.clone();
        ui.horizontal(|ui| {
            ui.label(say("ui.sectionline.reference"));
            ui.add(egui::TextEdit::singleline(&mut reference).desired_width(f32::INFINITY));
        });
        let per = self.doc.state().unit.millimetres();
        let mut depth_mm = line.depth * per;
        ui.horizontal(|ui| {
            ui.label(say("ui.sectionline.depth"));
            ui.add(egui::DragValue::new(&mut depth_mm).range(1.0..=100_000.0));
        });
        let mut flip = line.flip;
        ui_kit::toggle(ui, &mut flip, say("ui.sectionline.flip"));
        let depth = depth_mm / per;
        if flip != line.flip {
            self.undoable(|doc| {
                doc.flip_section_line(id);
            });
        }
        self.section_arrow_rows(ui, id, line);
        if (depth - line.depth).abs() > 1e-12 {
            self.undoable(|doc| {
                doc.set_section_line_depth(id, depth);
            });
        }
        if reference != line.reference && !reference.trim().is_empty() {
            self.undoable(|doc| {
                doc.set_section_line_reference(id, &reference);
            });
        }
    }

    /// A selected section line's arrow at each end of its mark: shape, size and offset; each
    /// change is one undo step.
    fn section_arrow_rows(
        &mut self,
        ui: &mut egui::Ui,
        id: u64,
        line: &curva_document::section_line::SectionLine,
    ) {
        use curva_document::section_line::ArrowShape;
        let say = |key: &'static str| self.text.render(&Message::new(key));
        let current = line
            .arrow
            .or(self.doc.state().section_line_arrow)
            .unwrap_or_default();
        let shapes = [
            (ArrowShape::Triangle, say("ui.arrow.triangle").to_string()),
            (ArrowShape::Arrow, say("ui.arrow.arrow").to_string()),
            (ArrowShape::Ribbon, say("ui.arrow.ribbon").to_string()),
            (ArrowShape::Line, say("ui.arrow.line").to_string()),
            (ArrowShape::Circle, say("ui.arrow.circle").to_string()),
        ];
        let (shape_label, size_label, offset_label) = (
            say("ui.sectionline.arrow").to_string(),
            say("ui.sectionline.arrow.size").to_string(),
            say("ui.sectionline.arrow.offset").to_string(),
        );
        let shown = shapes
            .iter()
            .find(|(shape, _)| *shape == current.shape)
            .map(|(_, text)| text.clone())
            .unwrap_or_default();
        let mut arrow = current;
        let (mut size, mut offset) = (current.size, current.offset);
        ui.horizontal(|ui| {
            ui.label(shape_label);
            ui_kit::dropdown(ui, ("section arrow shape", id), shown, |ui| {
                for (shape, text) in &shapes {
                    ui_kit::pick(ui, &mut arrow.shape, *shape, text.as_str());
                }
            });
        });
        ui.horizontal(|ui| {
            ui.label(size_label);
            ui.add(
                egui::DragValue::new(&mut size)
                    .range(0.1..=10.0)
                    .speed(0.05),
            );
        });
        ui.horizontal(|ui| {
            ui.label(offset_label);
            ui.add(
                egui::DragValue::new(&mut offset)
                    .range(-10.0..=10.0)
                    .speed(0.05),
            );
        });
        arrow.size = size;
        arrow.offset = offset;
        if arrow != current {
            self.undoable(|doc| {
                doc.set_section_arrow(id, arrow);
            });
        }
    }
    /// The row "Made from" for an object that remembers how it was made: a button for each curve
    /// still in the model, which selects it so that it can be edited, and how many curves the
    /// record keeps as copies (#loft memory).
    fn made_from_property(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some((linked, copies)) = self.doc.made_from_of(id) else {
            return;
        };
        ui.label(self.text.render(&Message::new("ui.properties.made_from")));
        ui.horizontal_wrapped(|ui| {
            for input in linked {
                let label = self.text.render(&Message::with(
                    "ui.properties.made_from_input",
                    vec![input.to_string()],
                ));
                if ui.button(label).clicked() {
                    self.doc.select(&[input]);
                }
            }
        });
        if copies > 0 {
            ui.weak(self.text.render(&Message::with(
                "ui.properties.made_from_copies",
                vec![copies.to_string()],
            )));
        }
    }

    /// Whether the body of object `id` is a solid or a surface, its volume or area, and, when
    /// it is live, how many objects it is made from.
    fn body_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some(object) = self
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .cloned()
        else {
            return;
        };
        // Measuring a large body takes a while, so it is done once per change, on its own thread;
        // meanwhile the panel says so and keeps answering (#475).
        let Some((kind, key, value)) = self.measured.reading(&object) else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.weak(self.text.render(&Message::new("ui.properties.measuring")));
            });
            ui.ctx().request_repaint_after(ui_kit::PROGRESS_EVERY);
            return;
        };
        ui.label(self.text.render(&Message::new(kind)));
        if object.live.is_some() {
            let inputs = self.doc.inputs_of(object.id).len();
            ui.label(self.text.render(&Message::with(
                "ui.properties.live",
                vec![inputs.to_string()],
            )));
        }
        ui.label(
            self.text
                .render(&Message::with(key, vec![format!("{value:.3}")])),
        );
    }

    /// The selected objects' layer, or "mixed", to move them to another.
    fn layer_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let layers = self.doc.layers().to_vec();
        let shared = self.doc.layer_of(selection[0]).filter(|first| {
            selection
                .iter()
                .all(|id| self.doc.layer_of(*id) == Some(*first))
        });
        let shown = shared
            .and_then(|id| layers.iter().find(|layer| layer.id == id))
            .map_or_else(
                || self.text.render(&Message::new("ui.properties.mixed")),
                |layer| layer.name.clone(),
            );
        let mut chosen = None;
        ui_kit::labelled_dropdown(
            ui,
            self.text.render(&Message::new("ui.properties.layer")),
            shown,
            |ui| {
                for layer in &layers {
                    if ui_kit::choice(ui, shared == Some(layer.id), &layer.name).clicked() {
                        chosen = Some(layer.id);
                    }
                }
            },
        );
        if let Some(layer) = chosen {
            self.undoable(|doc| doc.move_to_layer(selection, layer));
        }
    }

    /// Colour: the layer's, or one of the objects' own (Rhino's display colour).
    fn colour_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let (own, shown_colour) = {
            let state = self.doc.state();
            let chosen: Vec<&curva_document::Object> = state
                .objects
                .iter()
                .filter(|object| selection.contains(&object.id))
                .map(|object| &**object)
                .collect();
            let own: Vec<Option<[f32; 3]>> = chosen.iter().map(|o| o.colour).collect();
            let same = own
                .first()
                .copied()
                .filter(|first| own.iter().all(|c| c == first));
            let shown = chosen
                .first()
                .map_or(curva_document::STANDARD_COLOUR, |o| state.object_colour(o));
            (same, shown)
        };
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.properties.colour")));
            let by_layer = matches!(own, Some(None));
            if ui_kit::choice(
                ui,
                by_layer,
                self.text.render(&Message::new("ui.width.by_layer")),
            )
            .clicked()
                && !by_layer
            {
                self.undoable(|doc| doc.set_colour(selection, None));
            }
            let mut colour = shown_colour;
            if ui.color_edit_button_rgb(&mut colour).changed() {
                self.undoable(|doc| doc.set_colour(selection, Some(colour)));
            }
        });
    }

    /// The selected objects' print width, if they share one, to change it.
    fn width_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let widths: Vec<curva_document::PrintWidth> = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|object| selection.contains(&object.id))
            .map(|object| object.print_width)
            .collect();
        let shown = widths
            .first()
            .copied()
            .filter(|first| widths.iter().all(|width| width == first));
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.properties.width")));
            let id = ui.scope_id().with("object width");
            if let Some(width) = self.width_choice(ui, id, shown, true, 84.0) {
                self.undoable(|doc| doc.set_print_width(selection, width));
            }
        });
    }

    /// The selected objects' linetype, if they share one, to change it.
    fn linetype_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let linetypes: Vec<curva_document::Linetype> = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|object| selection.contains(&object.id))
            .map(|object| object.linetype)
            .collect();
        let shown = linetypes
            .first()
            .copied()
            .filter(|first| linetypes.iter().all(|l| l == first));
        ui.horizontal(|ui| {
            ui.label(self.text.render(&Message::new("ui.properties.linetype")));
            let id = ui.scope_id().with("object linetype");
            if let Some(linetype) = self.linetype_choice(ui, id, shown, true, 96.0) {
                self.undoable(|doc| doc.set_linetype(selection, linetype));
            }
        });
    }
}

//! The Properties panel.

use crate::*;
use curva_architecture::doors::is_opening;
use curva_architecture::kinds::is_offered;
use curva_document::Shape;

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
        if ui.add(edit).changed() {
            let mut sized = size;
            sized[axis] = mm / paper_mm;
            resized = Some(sized);
        }
        ui.end_row();
    }
    resized
}

/// The user value an object keeps for how it shows in plan. Absent is By style.
const PLAN_KEY: &str = "plan_visibility";
/// The In plan choice that follows the object's style.
const PLAN_STYLE: &str = "style";

/// The In plan choices that change something for every one of the given object types. Any object
/// can be hidden or follow its style; only what is not an opening can project above the cut or lie
/// overhead, since an opening is cut by it.
fn plan_choices(kinds: &[&str]) -> Vec<&'static str> {
    let mut choices = vec![PLAN_STYLE, "hidden"];
    if kinds.iter().all(|kind| !is_opening(kind)) {
        choices.extend(["projection", "overhead"]);
    }
    choices
}

/// Sets how an object shows in plan: by style removes the value, the others store their key.
fn set_plan(values: &mut serde_json::Map<String, Value>, choice: &str) {
    if choice == PLAN_STYLE {
        values.remove(PLAN_KEY);
    } else {
        values.insert(PLAN_KEY.to_owned(), Value::String(choice.to_owned()));
    }
}

/// The message key of an In plan choice.
fn plan_label(choice: &str) -> &'static str {
    match choice {
        "hidden" => "ui.properties.plan.hidden",
        "projection" => "ui.properties.plan.projection",
        "overhead" => "ui.properties.plan.overhead",
        _ => "ui.properties.plan.style",
    }
}

impl Curva {
    /// A selected detail's view, scale, display mode and lock (spec `layouts.md` §2).
    fn detail_properties(&mut self, ui: &mut egui::Ui, frame: u64) {
        let Some((layout, detail)) = self.doc.detail_of(frame).map(|(l, d)| (l, d.clone())) else {
            return;
        };
        let say = |key: &'static str| self.text.render(&Message::new(key));
        ui_kit::section(ui, say("ui.detail"));
        let mut changed = detail.clone();
        let mut resized: Option<[f64; 2]> = None;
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
            resized = size_rows(
                ui,
                [say("ui.detail.width"), say("ui.detail.height")],
                &self.doc,
                layout,
                frame,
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
        });
        self.commit_detail(frame, &detail, changed, resized);
    }

    /// Writes a selected detail's changes, its view and the size typed into its rows; each is one undo step.
    fn commit_detail(
        &mut self,
        frame: u64,
        detail: &curva_document::layouts::Detail,
        changed: curva_document::layouts::Detail,
        resized: Option<[f64; 2]>,
    ) {
        if changed != *detail {
            self.undoable(|doc| doc.change_detail(frame, |d| *d = changed));
        }
        if let Some([width, height]) = resized {
            self.undoable(|doc| {
                doc.resize_detail(frame, width, height);
            });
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
        self.plan_property(ui, &selection);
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
                let name = self
                    .doc
                    .definitions()
                    .iter()
                    .find(|d| d.id == instance.definition)
                    .map_or_else(String::new, |d| d.name.clone());
                ui.label(
                    self.text
                        .render(&Message::with("ui.properties.instance", vec![name])),
                );
            }
            Shape::Curve(curve) => {
                ui.label(self.text.render(&Message::new(curve_kind(curve))));
                if let Ok(length) = curve.length() {
                    ui.label(self.text.render(&Message::with(
                        "ui.properties.length",
                        vec![format!("{length:.3}")],
                    )));
                }
            }
            Shape::Body(_) => {
                self.body_properties(ui, id);
            }
        }
        self.made_from_property(ui, id);
    }

    /// The row "Made from" for an object that remembers how it was made: a button for each curve
    /// still in the model, which selects it so that it can be edited, and how many curves the
    /// record keeps as copies (#loft memory).
    fn made_from_property(&mut self, ui: &mut egui::Ui, id: u64) {
        let Some((linked, copies)) = self.doc.made_from_of(id) else {
            return;
        };
        ui.label(self.text.render(&Message::new("ui.properties.made_from")));
        let live = !linked.is_empty();
        let stale = self
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.live.as_ref())
            .is_some_and(|l| l.stale);
        if stale {
            ui.label(ui_kit::strong(
                self.text
                    .render(&Message::new("ui.properties.made_from_stale")),
            ));
        }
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
        if live
            && ui
                .button(self.text.render(&Message::new("ui.properties.break_link")))
                .clicked()
        {
            self.doc.select(&[id]);
            self.processor.submit(&mut self.doc, "BreakBoolean");
        }
        if copies > 0 {
            ui.weak(self.text.render(&Message::with(
                "ui.properties.made_from_copies",
                vec![copies.to_string()],
            )));
        }
    }

    /// Says, once for each live result that could not be remade from its inputs, that its last
    /// good shape is kept.
    pub(crate) fn report_remake_failures(&mut self) {
        for id in self.doc.take_remake_failures() {
            let line = self
                .text
                .render(&Message::with("error.remake_failed", vec![id.to_string()]));
            self.processor.note(line);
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
    /// In plan: how the selected architecture objects show in plan, by their style, hidden, or
    /// projected or overhead. A mixed selection shows Varies, and a choice applies to all of them in
    /// one undo step. Only the choices that change something for every selected object are offered.
    fn plan_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let found: Vec<(u64, String, Option<String>)> = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|object| selection.contains(&object.id))
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo) if is_offered(&opo.opo_type) => Some((
                    object.id,
                    opo.opo_type.clone(),
                    opo.values
                        .get(PLAN_KEY)
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                )),
                _ => None,
            })
            .collect();
        if found.is_empty() {
            return;
        }
        let kinds: Vec<&str> = found.iter().map(|(_, kind, _)| kind.as_str()).collect();
        let choices = plan_choices(&kinds);
        let keys: Vec<&str> = found
            .iter()
            .map(|(_, _, value)| value.as_deref().unwrap_or(PLAN_STYLE))
            .collect();
        let shared = keys
            .first()
            .copied()
            .filter(|first| keys.iter().all(|key| key == first));
        let shown = shared.map_or_else(
            || self.text.render(&Message::new("ui.properties.varies")),
            |key| self.text.render(&Message::new(plan_label(key))),
        );
        let mut chosen = None;
        ui_kit::labelled_dropdown(
            ui,
            self.text.render(&Message::new("ui.properties.plan")),
            shown,
            |ui| {
                for choice in &choices {
                    let label = self.text.render(&Message::new(plan_label(choice)));
                    if ui_kit::choice(ui, shared == Some(*choice), &label).clicked() {
                        chosen = Some(*choice);
                    }
                }
            },
        );
        if let Some(choice) = chosen {
            let ids: Vec<u64> = found.iter().map(|(id, _, _)| *id).collect();
            self.undoable(|doc| {
                for id in &ids {
                    doc.edit_opo(*id, |object| set_plan(&mut object.values, choice));
                }
            });
        }
    }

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

#[cfg(test)]
mod in_plan_tests {
    use super::{PLAN_KEY, PLAN_STYLE, plan_choices, set_plan};
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use serde_json::{Map, json};

    #[test]
    fn an_opening_offers_only_by_style_and_hidden() {
        assert_eq!(plan_choices(&[DOOR_TYPE]), [PLAN_STYLE, "hidden"]);
        assert_eq!(
            plan_choices(&[WALL_TYPE]),
            [PLAN_STYLE, "hidden", "projection", "overhead"]
        );
        assert_eq!(
            plan_choices(&[WALL_TYPE, DOOR_TYPE]),
            [PLAN_STYLE, "hidden"]
        );
    }

    #[test]
    fn by_style_removes_the_choice_and_the_others_store_it() {
        let mut values = Map::new();
        set_plan(&mut values, "projection");
        assert_eq!(values.get(PLAN_KEY), Some(&json!("projection")));
        set_plan(&mut values, PLAN_STYLE);
        assert!(values.get(PLAN_KEY).is_none());
    }
}

//! What the one selected object is, and its own properties.

use crate::panels::opo_properties::Part;
use crate::*;
use curva_document::annotation::Annotation;
use curva_document::units;

impl Curva {
    /// The icon of what the object is, beside its name in a list.
    pub(super) fn object_icon(&self, id: u64) -> &'static str {
        let objects = &self.doc.state().objects;
        match objects.iter().find(|o| o.id == id).map(|o| &o.shape) {
            Some(Shape::Curve(_)) | None => "curve",
            Some(Shape::Annotation(_)) => "dim",
            Some(Shape::Opo(opo)) => match opo.opo_type.as_str() {
                curva_architecture::slabs::SLAB_TYPE => "slab",
                curva_architecture::doors::DOOR_TYPE => "door",
                curva_architecture::windows::WINDOW_TYPE => "window",
                _ => "wall",
            },
            Some(_) => "cube",
        }
    }

    /// What the object is, with its name if it has one: "Closed curve", "Wall · Party wall".
    pub(super) fn object_title(&self, id: u64) -> String {
        let Some(object) = self.doc.state().objects.iter().find(|o| o.id == id) else {
            return String::new();
        };
        let key = match &object.shape {
            Shape::Curve(curve) => curve_kind(curve),
            Shape::Body(body) if body.is_solid() => "ui.kind.solid",
            Shape::Body(_) => "ui.kind.surface",
            // As `What` describes them (#414): closed or open.
            Shape::Mesh(mesh) if mesh.is_closed() => "ui.properties.mesh_closed",
            Shape::Mesh(_) => "ui.properties.mesh_open",
            Shape::SubD(_) => "ui.properties.subd",
            Shape::Instance(_) => "ui.properties.instance",
            Shape::Annotation(annotation) => annotation_kind(annotation),
            Shape::Opo(opo) => match opo.opo_type.as_str() {
                curva_architecture::walls::WALL_TYPE => "ui.kind.wall",
                curva_architecture::slabs::SLAB_TYPE => "ui.kind.slab",
                curva_architecture::doors::DOOR_TYPE => "ui.kind.door",
                curva_architecture::windows::WINDOW_TYPE => "ui.kind.window",
                _ => "ui.kind.opo",
            },
        };
        // A detail and a clipping plane are frames of their own kind; a section line is a curve
        // with settings.
        let key = if self.doc.detail_of(id).is_some() {
            "ui.detail"
        } else if self.doc.clipping_plane_of(id).is_some() {
            "ui.clipping"
        } else if self.doc.section_line_settings(id).is_some() {
            "ui.sectionline"
        } else {
            key
        };
        let kind = self.text.render(&Message::new(key));
        if object.name.is_empty() {
            kind
        } else {
            format!("{kind} · {}", object.name)
        }
    }

    /// One row that only tells, by the key of its name.
    fn fact(&self, ui: &mut egui::Ui, key: &'static str, value: &str) {
        ui_kit::fact_row(ui, &self.text.render(&Message::new(key)), value);
    }

    /// The rows of the meshes among `ids`: their points and faces, summed, and whether they are
    /// closed (Yes or No, or Varies when some are and some are not). Nothing when none is a mesh.
    pub(super) fn mesh_rows(&self, ui: &mut egui::Ui, ids: &[u64]) {
        let meshes: Vec<_> = ids
            .iter()
            .filter_map(|id| self.doc.state().objects.iter().find(|o| o.id == *id))
            .filter_map(|object| match &object.shape {
                Shape::Mesh(mesh) => Some(mesh),
                _ => None,
            })
            .collect();
        if meshes.is_empty() {
            return;
        }
        let points: usize = meshes.iter().map(|mesh| mesh.vertices().len()).sum();
        let faces: usize = meshes.iter().map(|mesh| mesh.faces().count()).sum();
        let closed = if meshes.iter().all(|mesh| mesh.is_closed()) {
            self.text.render(&Message::new("ui.yes"))
        } else if meshes.iter().all(|mesh| !mesh.is_closed()) {
            self.text.render(&Message::new("ui.no"))
        } else {
            self.varies()
        };
        self.fact(ui, "ui.properties.points", &points.to_string());
        self.fact(ui, "ui.properties.faces", &faces.to_string());
        self.fact(ui, "ui.properties.closed", &closed);
    }

    /// The properties only the one selected object `only` has: a text's or a dimension's, a
    /// block instance's definition, a curve's length, a solid's volume or a surface's area.
    pub(super) fn shape_properties(&mut self, ui: &mut egui::Ui, only: u64) {
        let Some(object) = self.doc.state().objects.iter().find(|o| o.id == only) else {
            return;
        };
        match &object.shape {
            Shape::Annotation(Annotation::Text(text)) => {
                let text = text.clone();
                self.text_properties(ui, only, &text);
            }
            Shape::Annotation(dimension) => {
                let dimension = dimension.clone();
                self.dimension_properties(ui, only, &dimension);
            }
            Shape::Mesh(_) => self.mesh_rows(ui, &[only]),
            Shape::SubD(subd) => {
                let counts = [subd.cage().vertices().len(), subd.cage().faces().count()];
                self.fact(ui, "ui.properties.cage_points", &counts[0].to_string());
                self.fact(ui, "ui.properties.faces", &counts[1].to_string());
            }
            Shape::Opo(opo) => {
                if curva_architecture::settings::parameters(&opo.opo_type).is_empty() {
                    let kind = opo.opo_type.clone();
                    self.fact(ui, "ui.properties.opo", &kind);
                }
                self.opo_properties(ui, &[only], Part::Shapes);
            }
            Shape::Instance(instance) => {
                let definitions = self.doc.definitions();
                let name = definitions
                    .iter()
                    .find(|d| d.id == instance.definition)
                    .map_or("", |d| d.name.as_str());
                self.fact(ui, "ui.properties.definition", name);
            }
            Shape::Curve(curve) => {
                if let Ok(length) = curve.length() {
                    self.fact(ui, "ui.properties.length", &self.doc.length_text(length));
                }
                if let Some(line) = self.doc.section_line_settings(only) {
                    self.section_line_properties(ui, only, &line);
                }
            }
            Shape::Body(_) => self.body_properties(ui, only),
        }
    }

    /// The volume or area of the body of object `id`, and, when it is live, how many objects it
    /// is made from.
    fn body_properties(&mut self, ui: &mut egui::Ui, id: u64) {
        let objects = &self.doc.state().objects;
        let Some(object) = objects.iter().find(|o| o.id == id).cloned() else {
            return;
        };
        if object.live.is_some() {
            let inputs = self.doc.inputs_of(object.id).len();
            self.fact(ui, "ui.properties.live", &inputs.to_string());
        }
        // Measuring a large body takes a while, so it is done once per change, on its own thread;
        // meanwhile the panel says so and keeps answering (#475).
        let Some((_, key, value)) = self.measured.reading(&object) else {
            let measuring = self.text.render(&Message::new("ui.properties.measuring"));
            let key = if matches!(&object.shape, Shape::Body(body) if body.is_solid()) {
                "ui.properties.volume"
            } else {
                "ui.properties.area"
            };
            self.fact(ui, key, &measuring);
            ui.ctx().request_repaint_after(ui_kit::PROGRESS_EVERY);
            return;
        };
        let unit = self.doc.state().unit;
        let value = if key == "ui.properties.volume" {
            units::format_volume(value, unit)
        } else {
            units::format_area(value, unit)
        };
        self.fact(ui, key, &value);
    }
}

/// The key of what an annotation is called.
fn annotation_kind(annotation: &Annotation) -> &'static str {
    match annotation {
        Annotation::Text(_) => "ui.text",
        Annotation::Leader(_) => "ui.leader",
        Annotation::Dot(_) => "ui.dot",
        Annotation::Hatch(_) => "ui.hatch",
        Annotation::ScaleBar(_) => "ui.kind.scale_bar",
        Annotation::Table(_) => "ui.kind.table",
        _ => "ui.dimension",
    }
}

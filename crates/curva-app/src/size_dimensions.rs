//! The sizes of a selected object, drawn over the view as dimensions, each clicked to type a new
//! value. An object type says which sizes it has: a line from one point to another, its value in
//! millimetres, and how a typed value sets it. This module draws them and takes the typed value, so
//! a new object type needs only its list in [`size_lines`].

use crate::dimension_edit::{Typing, typed_value, typing_field};
use crate::dimension_layout;
use crate::grips;
use crate::*;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;

/// A typed size for one dimension of a selected object, in the pane it was clicked in.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SizeEdit {
    pub(crate) pane: usize,
    pub(crate) object: u64,
    pub(crate) index: usize,
    pub(crate) text: String,
}

/// One size of an object: the line it is drawn along, its value in millimetres, and the setter
/// that a typed value calls.
pub(crate) struct SizeLine {
    pub(crate) name: &'static str,
    pub(crate) from: Point,
    pub(crate) to: Point,
    pub(crate) mm: f64,
    pub(crate) set: fn(&mut Document, u64, f64) -> bool,
}

/// The sizes an object has, in the order they are numbered. Empty for an object with none.
pub(crate) fn size_lines(doc: &Document, id: u64) -> Vec<SizeLine> {
    let Some(object) = doc.opo_object(id) else {
        return Vec::new();
    };
    match object.opo_type.as_str() {
        COLUMN_TYPE => column_lines(doc, object),
        BEAM_TYPE => beam_lines(doc, object),
        _ => Vec::new(),
    }
}

/// A column's width and depth, across its foot, and its height from the foot to its top.
fn column_lines(doc: &Document, column: &OpoObject) -> Vec<SizeLine> {
    let (Some(size), Some(path)) = (
        crate::panels::column_rows::column_size(doc, column),
        column.inputs.get(PATH),
    ) else {
        return Vec::new();
    };
    let (Some(&foot), Some(&top)) = (path.first(), path.last()) else {
        return Vec::new();
    };
    // Model units per millimetre, so a line of the size's length in mm starts and ends at its place.
    let per_mm = 1.0 / doc.state().unit.millimetres();
    let half = |mm: f64| mm * per_mm / 2.0;
    vec![
        SizeLine {
            name: "Width",
            from: [foot[0] - half(size.width_mm), foot[1], foot[2]],
            to: [foot[0] + half(size.width_mm), foot[1], foot[2]],
            mm: size.width_mm,
            set: crate::panels::column_rows::set_column_width,
        },
        SizeLine {
            name: "Depth",
            from: [foot[0], foot[1] - half(size.depth_mm), foot[2]],
            to: [foot[0], foot[1] + half(size.depth_mm), foot[2]],
            mm: size.depth_mm,
            set: crate::panels::column_rows::set_column_depth,
        },
        SizeLine {
            name: "Height",
            from: foot,
            to: top,
            mm: size.height_mm,
            set: crate::panels::column_rows::set_column_height,
        },
    ]
}

/// A beam's length, along its path from its first end to its last.
fn beam_lines(doc: &Document, beam: &OpoObject) -> Vec<SizeLine> {
    let Some(size) = crate::panels::beam_rows::beam_size(doc, beam) else {
        return Vec::new();
    };
    let Some(path) = beam.inputs.get(PATH) else {
        return Vec::new();
    };
    let (Some(&first), Some(&last)) = (path.first(), path.last()) else {
        return Vec::new();
    };
    vec![SizeLine {
        name: "Length",
        from: first,
        to: last,
        mm: size.length_mm,
        set: crate::panels::beam_rows::set_beam_length,
    }]
}

impl crate::Curva {
    /// Draws the sizes of the one selected object over the view, each a clickable number that
    /// takes a typed value. Nothing for no selection, several objects, or an object with no sizes.
    pub(crate) fn paint_size_lines(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            self.frames.size_edit = None;
            return;
        };
        let id = *id;
        let lines = size_lines(&self.doc, id);
        if lines.is_empty() {
            return;
        }
        // Each line's ends on screen, measured before anything is changed.
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let ends: Vec<Option<(egui::Pos2, egui::Pos2)>> = lines
            .iter()
            .map(|line| Some((screen(line.from)?, screen(line.to)?)))
            .collect();
        let painter = grips::handle_painter(ui, rect);
        let colour = grips::dimension_colour(ui);
        let font = grips::dimension_font();
        let panel = crate::ui_kit::colours::panel();
        for (index, (line, ends)) in lines.iter().zip(ends).enumerate() {
            let Some((start, end)) = ends else {
                continue;
            };
            if !dimension_layout::shows_handles(dimension_layout::screen_extent(&[start, end])) {
                continue;
            }
            let Some(place) = dimension_layout::place_dimension(start, end, egui::vec2(0.0, 1.0))
            else {
                continue;
            };
            grips::dimension_marks(&painter, &place, colour);
            let editing = self
                .frames
                .size_edit
                .as_ref()
                .is_some_and(|e| e.pane == pane && e.object == id && e.index == index);
            if editing {
                let field = egui::Rect::from_min_size(
                    place.label - egui::vec2(50.0, 9.0),
                    egui::vec2(100.0, 18.0),
                );
                let key = ui.make_persistent_id(("size edit", id, index));
                let Some(edit) = self.frames.size_edit.as_mut() else {
                    continue;
                };
                match typing_field(ui, key, &mut edit.text, field) {
                    Typing::Pending => {}
                    Typing::Cancel => self.frames.size_edit = None,
                    Typing::Apply => {
                        if let Some(edit) = self.frames.size_edit.take()
                            && let Some(mm) = typed_value(&edit.text)
                        {
                            self.apply_size(edit.object, edit.index, mm);
                        }
                    }
                }
                continue;
            }
            let label_rect = grips::number_label(
                &painter,
                place.label,
                egui::Align2::CENTER_CENTER,
                &format!("{:.0}", line.mm),
                &font,
                colour,
                panel,
            );
            let response = ui
                .interact(
                    label_rect,
                    ui.scope_id().with(("size dimension", id, index)),
                    egui::Sense::click(),
                )
                .on_hover_text(format!("{} {:.0} mm", line.name, line.mm));
            if response.clicked() {
                self.frames.size_edit = Some(SizeEdit {
                    pane,
                    object: id,
                    index,
                    text: format!("{:.0}", line.mm),
                });
            }
        }
    }

    /// Sets one size of an object to a typed value, as one undo step.
    fn apply_size(&mut self, id: u64, index: usize, mm: f64) {
        let lines = size_lines(&self.doc, id);
        if let Some(line) = lines.get(index) {
            (line.set)(&mut self.doc, id, mm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    fn column(doc: &mut Document) -> u64 {
        let column =
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3.0]]);
        doc.add_opo(column)
    }

    #[test]
    fn a_column_has_width_depth_and_height_and_a_typed_height_sets_it() {
        let mut doc = Document::default();
        let id = column(&mut doc);
        let lines = size_lines(&doc, id);
        let names: Vec<&str> = lines.iter().map(|l| l.name).collect();
        assert_eq!(names, ["Width", "Depth", "Height"]);
        let set = lines[2].set;
        assert!(set(&mut doc, id, 2500.0));
        let height = size_lines(&doc, id)[2].mm;
        assert!((height - 2500.0).abs() < 1e-6);
    }

    #[test]
    fn an_object_without_sizes_has_no_lines() {
        let mut doc = Document::default();
        let id = doc.add_opo(OpoObject::new("IfcSlab"));
        assert!(size_lines(&doc, id).is_empty());
    }
}

//! A layout as sheet data for the DXF and DWG writers (`curva_dxf::sheet`): the layout's page as the
//! PDF prints it, in millimetres at the sheet's size, in the plain form the writers take. Each mark
//! goes on the layer of the object it was drawn from. Part A of the sheet-as-lines plan: lines keep
//! their width and dashes, fills keep their loops; hatches and text are not yet marks on a page.

// Nothing calls this module yet: the export command is wired in by a later step of part A.
#![allow(dead_code)]

use curva_document::drawing::{Colour, Mark, Page};
use curva_document::fields::FieldContext;
use curva_document::{Document, State};
use curva_dxf::sheet::{FillPattern, Sheet, SheetFill, SheetLine, SheetMark};
use curva_viewport::print::{PrintColour, layout_page};

/// The layer for a mark with no object, as Rhino's default layer is named.
const DEFAULT_LAYER: &str = "Default";

/// The sheet of layout `layout`, as the PDF prints it; `None` when there is no such layout.
pub(crate) fn sheet_of_layout(
    doc: &Document,
    layout: u64,
    fields: &FieldContext,
    colour: PrintColour,
) -> Option<Sheet> {
    let page = layout_page(doc, layout, fields, colour)?;
    let state = doc.state();
    Some(sheet_of_page(&page, |source| layer_of(state, source)))
}

/// The sheet form of a page: its name and size, and each mark, with the layer `layer_of` gives its
/// source object.
pub(crate) fn sheet_of_page(page: &Page, layer_of: impl Fn(Option<u64>) -> String) -> Sheet {
    Sheet {
        name: page.name.clone(),
        width_mm: page.size[0],
        height_mm: page.size[1],
        marks: page
            .marks
            .iter()
            .map(|mark| sheet_mark(mark, &layer_of))
            .collect(),
    }
}

fn sheet_mark(mark: &Mark, layer_of: &impl Fn(Option<u64>) -> String) -> SheetMark {
    match mark {
        Mark::Line {
            points,
            closed,
            colour,
            width,
            dashes,
            source,
        } => SheetMark::Line(SheetLine {
            points: points.clone(),
            closed: *closed,
            width_mm: *width,
            dashes_mm: dashes.clone(),
            colour: rgb(*colour),
            layer: layer_of(*source),
        }),
        Mark::Fill {
            contours,
            colour,
            source,
        } => SheetMark::Fill(SheetFill {
            loops: contours.clone(),
            colour: rgb(*colour),
            pattern: FillPattern::Solid,
            layer: layer_of(*source),
        }),
    }
}

/// A colour from 0 to 1 per channel, as the 8-bit colour DXF stores.
fn rgb(colour: Colour) -> [u8; 3] {
    colour.map(|channel| (channel.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The path of the layer the object `source` is on, or the default layer when there is no object.
fn layer_of(state: &State, source: Option<u64>) -> String {
    source
        .and_then(|id| state.objects.iter().find(|object| object.id == id))
        .map_or_else(
            || DEFAULT_LAYER.to_owned(),
            |object| state.layer_path(object.layer),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Shape;
    use curva_kernel::Curve;

    fn line_mark(source: Option<u64>) -> Mark {
        Mark::Line {
            points: vec![[0.0, 0.0], [10.0, 0.0]],
            closed: false,
            colour: [1.0, 0.0, 0.5],
            width: 0.35,
            dashes: vec![3.0, -1.0],
            source,
        }
    }

    #[test]
    fn a_page_keeps_its_name_its_size_and_its_marks_in_order() {
        let page = Page {
            name: "A3".to_owned(),
            size: [420.0, 297.0],
            marks: vec![line_mark(None)],
        };
        let sheet = sheet_of_page(&page, |_| "Walls".to_owned());
        assert_eq!(sheet.name, "A3");
        assert_eq!((sheet.width_mm, sheet.height_mm), (420.0, 297.0));
        assert_eq!(sheet.marks.len(), 1);
    }

    #[test]
    fn a_line_keeps_its_points_width_and_dashes() {
        let page = Page {
            name: String::new(),
            size: [1.0, 1.0],
            marks: vec![line_mark(Some(7))],
        };
        let sheet = sheet_of_page(&page, |_| "L".to_owned());
        let SheetMark::Line(line) = &sheet.marks[0] else {
            panic!("a line");
        };
        assert_eq!(line.points, vec![[0.0, 0.0], [10.0, 0.0]]);
        assert!(!line.closed);
        assert_eq!(line.width_mm, 0.35);
        assert_eq!(line.dashes_mm, vec![3.0, -1.0]);
        assert_eq!(line.colour, [255, 0, 128]);
        assert_eq!(line.layer, "L");
    }

    #[test]
    fn a_fill_keeps_its_loops_and_is_solid() {
        let page = Page {
            name: String::new(),
            size: [1.0, 1.0],
            marks: vec![Mark::Fill {
                contours: vec![
                    vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]],
                    vec![[1.0, 1.0], [2.0, 1.0], [2.0, 2.0]],
                ],
                colour: [0.0, 1.0, 0.0],
                source: None,
            }],
        };
        let sheet = sheet_of_page(&page, |_| "F".to_owned());
        let SheetMark::Fill(fill) = &sheet.marks[0] else {
            panic!("a fill");
        };
        assert_eq!(fill.loops.len(), 2, "the outer loop and its hole");
        assert_eq!(fill.colour, [0, 255, 0]);
        assert_eq!(fill.pattern, FillPattern::Solid);
    }

    #[test]
    fn colours_outside_zero_to_one_are_clamped() {
        assert_eq!(rgb([-0.5, 0.5, 2.0]), [0, 128, 255]);
    }

    #[test]
    fn a_mark_takes_the_layer_path_of_its_object() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let doors = doc.add_sublayer(walls, "Doors".to_owned());
        let door = doc.add_shape_on(
            Shape::Curve(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap()),
            Some(doors),
        );
        let state = doc.state();
        assert_eq!(layer_of(state, Some(door)), "Walls::Doors");
        assert_eq!(layer_of(state, None), DEFAULT_LAYER);
    }
}

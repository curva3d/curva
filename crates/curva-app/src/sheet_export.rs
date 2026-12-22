//! A layout as sheet data for the DXF and DWG writers (`curva_dxf::sheet`): the layout's page as the
//! PDF prints it, in millimetres at the sheet's size, in the plain form the writers take. Each mark
//! goes on the layer of the object it was drawn from. Part A of the sheet-as-lines plan: lines keep
//! their width and dashes, fills keep their loops, and the sheet's text objects are carried as
//! editable text, and dimensions and other annotations as their lines, arrowheads and value text, with
//! the outlines from the page left out. Hatches stay as the page draws them, as lines.

use curva_document::annotation::{Annotation, DimensionParts, LINE_SPACING, Text, TextAlign};
use curva_document::drawing::{Colour, Mark, Page, PageArc};
use curva_document::fields::FieldContext;
use curva_document::shape::annotation_parts;
use curva_document::{Document, Shape, State};
use curva_dxf::sheet::{
    FillPattern, Sheet, SheetArc, SheetCircle, SheetFill, SheetLine, SheetMark, SheetText,
    TextAlign as SheetAlign,
};
use curva_viewport::print::{PrintColour, layout_page};
use std::collections::HashMap;
use std::path::Path;

/// The layer for a mark with no object, as Rhino's default layer is named.
const DEFAULT_LAYER: &str = "Default";

/// The sheet of layout `layout`, as the PDF prints it; `None` when there is no such layout. The text
/// objects on the sheet are carried as editable text, so the page's outlines of them are left out.
pub(crate) fn sheet_of_layout(
    doc: &Document,
    layout: u64,
    fields: &FieldContext,
    colour: PrintColour,
) -> Option<Sheet> {
    let mut page = layout_page(doc, layout, fields, colour)?;
    let state = doc.state();
    let mm = state
        .layouts
        .iter()
        .find(|l| l.id == layout)?
        .unit
        .millimetres();
    let looks = annotation_looks(&page);
    let annotations = sheet_annotations(state, layout, mm, &looks);
    let carried: Vec<u64> = annotations.iter().map(|(id, _)| *id).collect();
    page.marks
        .retain(|mark| !source_of(mark).is_some_and(|id| carried.contains(&id)));
    let mut sheet = sheet_of_page(&page, |source| layer_of(state, source));
    sheet
        .marks
        .extend(annotations.into_iter().flat_map(|(_, marks)| marks));
    Some(sheet)
}

/// Writes the sheets to `path`, as DWG when the extension says so and as DXF otherwise. A DWG is
/// written as `version`, the one the Export command remembered.
pub(crate) fn write_sheets(
    sheets: &[Sheet],
    path: &Path,
    version: curva_dxf::DwgVersion,
) -> Result<(), String> {
    let dwg = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dwg"));
    let bytes = if dwg {
        curva_dxf::sheet::write_dwg(sheets, version)?
    } else {
        curva_dxf::sheet::write_dxf(sheets)?
    };
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

/// The object a mark was drawn from, if any.
fn source_of(mark: &Mark) -> Option<u64> {
    match mark {
        Mark::Line { source, .. } | Mark::Fill { source, .. } => *source,
    }
}

/// The annotations on layout `layout` as sheet marks, in millimetres: a text as editable text, one
/// line per row; any other annotation as the lines, arrowheads and value text it is drawn with, the
/// value shown as the page shows it. An annotation with no parts (a hatch, a dot) stays on the page.
fn sheet_annotations(
    state: &State,
    layout: u64,
    mm: f64,
    looks: &HashMap<u64, (f64, [u8; 3])>,
) -> Vec<(u64, Vec<SheetMark>)> {
    state
        .objects
        .iter()
        .filter(|object| object.space == Some(layout))
        .filter_map(|object| {
            let Shape::Annotation(annotation) = &object.shape else {
                return None;
            };
            let layer = layer_of(state, Some(object.id));
            let look = looks.get(&object.id).copied().unwrap_or((0.0, [0, 0, 0]));
            let marks = match annotation {
                Annotation::Text(text) => text_rows(text, mm, layer)
                    .into_iter()
                    .map(SheetMark::Text)
                    .collect(),
                _ => {
                    let parts = annotation_parts(annotation, state, Some(layout))?;
                    parts_marks(&parts, mm, &layer, look)
                }
            };
            Some((object.id, marks))
        })
        .collect()
}

/// The width and colour each object's page lines are drawn with, by the object they come from. A
/// dimension's lines and arrowheads take them on the sheet, as the page draws them: the page's
/// width in millimetres, and the colour it prints.
fn annotation_looks(page: &Page) -> HashMap<u64, (f64, [u8; 3])> {
    let mut looks = HashMap::new();
    for mark in &page.marks {
        if let Mark::Line {
            source: Some(id),
            width,
            colour,
            ..
        } = mark
        {
            looks.entry(*id).or_insert((*width, rgb(*colour)));
        }
    }
    looks
}

/// The lines, arrowheads and value text of a dimension or other annotation, in millimetres, on
/// `layer`, drawn at the page's `look` (width and colour).
fn parts_marks(
    parts: &DimensionParts,
    mm: f64,
    layer: &str,
    look: (f64, [u8; 3]),
) -> Vec<SheetMark> {
    let mut marks: Vec<SheetMark> = parts
        .lines
        .iter()
        .map(|(from, to)| {
            SheetMark::Line(SheetLine {
                points: vec![paper(*from, mm), paper(*to, mm)],
                closed: false,
                width_mm: look.0,
                dashes_mm: Vec::new(),
                colour: look.1,
                layer: layer.to_owned(),
            })
        })
        .collect();
    marks.extend(parts.arrows.iter().map(|arrow| {
        SheetMark::Fill(SheetFill {
            loops: vec![arrow.iter().map(|p| paper(*p, mm)).collect()],
            colour: look.1,
            pattern: FillPattern::Solid,
            layer: layer.to_owned(),
        })
    }));
    marks.extend(
        text_rows(&parts.text, mm, layer.to_owned())
            .into_iter()
            .map(SheetMark::Text),
    );
    marks
}

/// A model point's place on the paper, in millimetres.
fn paper(at: [f64; 3], mm: f64) -> [f64; 2] {
    [at[0] * mm, at[1] * mm]
}

/// A text as one editable line per row, as its drawing sets them: each row steps down from the
/// first by the line spacing, and each keeps the text's direction, alignment and font.
fn text_rows(text: &Text, mm: f64, layer: String) -> Vec<SheetText> {
    let rotation_deg = text.x[1].atan2(text.x[0]).to_degrees();
    text.content
        .lines()
        .enumerate()
        .map(|(row, line)| {
            let down = row as f64 * text.height * LINE_SPACING;
            SheetText {
                at: [
                    (text.origin[0] - text.y[0] * down) * mm,
                    (text.origin[1] - text.y[1] * down) * mm,
                ],
                height_mm: text.height * mm,
                rotation_deg,
                alignment: sheet_alignment(text.align),
                font: text.font.clone(),
                text: line.to_owned(),
                layer: layer.clone(),
            }
        })
        .collect()
}

fn sheet_alignment(align: TextAlign) -> SheetAlign {
    match align {
        TextAlign::Left => SheetAlign::Left,
        TextAlign::Centre => SheetAlign::Centre,
        TextAlign::Right => SheetAlign::Right,
    }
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
            .flat_map(|mark| sheet_marks(mark, &layer_of))
            .collect(),
    }
}

/// The sheet marks a page mark makes: an arc or circle the page carries whole is one ARC or CIRCLE,
/// and any other mark is as it always was.
fn sheet_marks(mark: &Mark, layer_of: &impl Fn(Option<u64>) -> String) -> Vec<SheetMark> {
    if let Mark::Line {
        colour,
        width,
        dashes,
        source,
        arc: Some(arc),
        ..
    } = mark
    {
        let (colour, width_mm, dashes_mm, layer) =
            (rgb(*colour), *width, dashes.clone(), layer_of(*source));
        return vec![match *arc {
            PageArc::Arc {
                centre,
                radius,
                start_deg,
                sweep_deg,
            } => SheetMark::Arc(SheetArc {
                centre,
                radius_mm: radius,
                start_deg,
                sweep_deg,
                width_mm,
                dashes_mm,
                colour,
                layer,
            }),
            PageArc::Circle { centre, radius } => SheetMark::Circle(SheetCircle {
                centre,
                radius_mm: radius,
                width_mm,
                dashes_mm,
                colour,
                layer,
            }),
        }];
    }
    vec![sheet_mark(mark, layer_of)]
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
            ..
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
            arc: None,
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

    fn note(content: &str, x: [f64; 3]) -> Text {
        Text {
            content: content.to_owned(),
            origin: [100.0, 200.0, 0.0],
            x,
            y: [-x[1], x[0], 0.0],
            height: 4.0,
            font: None,
            align: TextAlign::Centre,
            style: 0,
        }
    }

    #[test]
    fn a_two_line_text_steps_down_in_millimetres_and_keeps_its_alignment() {
        let rows = text_rows(
            &note("Kitchen\nOak floor", [1.0, 0.0, 0.0]),
            2.0,
            "Notes".to_owned(),
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].text, "Kitchen");
        assert_eq!(rows[1].text, "Oak floor");
        assert_eq!(rows[0].at, [200.0, 400.0]);
        // The second row steps down by the height times the line spacing, 4 mm times 1.6, scaled
        // from model units to millimetres by 2.
        assert!((rows[1].at[1] - (200.0 - 4.0 * LINE_SPACING) * 2.0).abs() < 1e-9);
        assert_eq!(rows[0].height_mm, 8.0);
        assert_eq!(rows[0].alignment, SheetAlign::Centre);
        assert_eq!(rows[1].layer, "Notes");
        assert_eq!(rows[0].rotation_deg, 0.0);
    }

    #[test]
    fn vertical_text_is_rotated_a_quarter_turn() {
        let rows = text_rows(&note("Stair", [0.0, 1.0, 0.0]), 1.0, "Notes".to_owned());
        assert!((rows[0].rotation_deg - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_carried_circle_goes_out_as_a_circle_and_a_plain_line_stays_a_line() {
        let layer_of = |_: Option<u64>| "Walls".to_owned();
        let line = |arc: Option<PageArc>| Mark::Line {
            points: vec![[0.0, 0.0], [1.0, 1.0]],
            closed: false,
            colour: [0.0; 3],
            width: 0.25,
            dashes: Vec::new(),
            source: Some(3),
            arc,
        };
        let carried = sheet_marks(
            &line(Some(PageArc::Circle {
                centre: [5.0, 6.0],
                radius: 2.0,
            })),
            &layer_of,
        );
        match carried.as_slice() {
            [SheetMark::Circle(circle)] => {
                assert_eq!(circle.centre, [5.0, 6.0]);
                assert!((circle.radius_mm - 2.0).abs() < 1e-9);
                assert_eq!(circle.layer, "Walls");
            }
            other => panic!("a circle, not {other:?}"),
        }
        let plain = sheet_marks(&line(None), &layer_of);
        assert!(matches!(plain.as_slice(), [SheetMark::Line(_)]));
    }
}

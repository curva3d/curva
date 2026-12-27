//! A layout as sheet data for the DXF and DWG writers (`curva_dxf::sheet`): the layout's page as the
//! PDF prints it, in millimetres at the sheet's size, in the plain form the writers take. Each mark
//! goes on the layer of the object it was drawn from. Part A of the sheet-as-lines plan: lines keep
//! their width and dashes, fills keep their loops, and the sheet's text objects are carried as
//! editable text, and dimensions and other annotations as their lines, arrowheads and value text, with
//! the outlines from the page left out. A hatch with a line pattern is one HATCH with its pattern's own
//! lines, from the page or from the layout; solid fills and hatches with dots stay as the page draws them.

use curva_document::annotation::{Annotation, DimensionParts, LINE_SPACING, Text, TextAlign};
use curva_document::drawing::{Colour, Mark, Page, PageArc};
use curva_document::fields::FieldContext;
use curva_document::shape::annotation_parts;
use curva_document::{Document, Shape, State};
use curva_formats::sheet::{
    FillPattern, Sheet, SheetArc, SheetCircle, SheetFill, SheetLine, SheetMark, SheetPatternLine,
    SheetText, TextAlign as SheetAlign,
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

/// Writes the sheets to `path`, as DWG when the extension says so and as DXF otherwise, as
/// the version the Export command remembered.
pub(crate) fn write_sheets(
    sheets: &[Sheet],
    path: &Path,
    version: curva_formats::DwgVersion,
) -> Result<(), String> {
    curva_formats::write_sheets(sheets, path, version)
}

/// The object a mark was drawn from, if any.
fn source_of(mark: &Mark) -> Option<u64> {
    match mark {
        Mark::Line { source, .. }
        | Mark::Fill { source, .. }
        | Mark::Text { source, .. }
        | Mark::Hatch { source, .. } => *source,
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
                Annotation::Text(text) => text_rows(text, mm, layer, look.1)
                    .into_iter()
                    .map(SheetMark::Text)
                    .collect(),
                // A patterned hatch is one HATCH; where it is not, the page's own lines stay.
                Annotation::Hatch(hatch) => {
                    vec![SheetMark::Fill(hatch_fill(state, hatch, mm, &layer, look)?)]
                }
                _ => {
                    let parts = annotation_parts(annotation, state, Some(layout))?;
                    parts_marks(&parts, mm, &layer, look)
                }
            };
            Some((object.id, marks))
        })
        .collect()
}

/// A hatch annotation with a line pattern, as one fill for the DXF HATCH: its loops in millimetres
/// on the paper, and its pattern's line families at the hatch's scale and angle, in `colour`. `None`
/// where the page keeps the hatch's own lines: a solid pattern (the page's fill is already right),
/// a pattern with dots (which the page draws as points, not lines), or a name no pattern has.
fn hatch_fill(
    state: &State,
    hatch: &curva_document::annotation::Hatch,
    mm: f64,
    layer: &str,
    look: (f64, [u8; 3]),
) -> Option<SheetFill> {
    let pattern = state
        .patterns()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(&hatch.pattern))?;
    if pattern.is_solid() || pattern.lines.iter().any(|line| line.dashes.contains(&0.0)) {
        return None;
    }
    let loops: Vec<Vec<[f64; 2]>> = hatch
        .loops
        .iter()
        .filter_map(|curve| curve.sample().ok())
        .map(|points| points.into_iter().map(|p| paper(p, mm)).collect())
        .collect();
    pattern_fill(
        loops,
        &pattern,
        (hatch.scale, hatch.rotation),
        paper(hatch.base, mm),
        look.1,
        look.0,
        layer,
    )
}

/// A hatch as one fill for the DXF HATCH: its loops in paper millimetres, and its pattern's line
/// families in the pattern's own sizes. `scale` is paper millimetres per pattern millimetre, and
/// `rotation` (radians) turns the pattern about `base`, as the page draws it: each family starts
/// at `base + R(rotation) · origin · scale`. A HATCH turns and scales its pattern about the sheet's
/// origin, so each family's base point is taken back into pattern millimetres from `base`.
/// `None` where there is no line to draw.
fn pattern_fill(
    loops: Vec<Vec<[f64; 2]>>,
    pattern: &curva_document::hatch::Pattern,
    (scale, rotation): (f64, f64),
    base: [f64; 2],
    colour: [u8; 3],
    width_mm: f64,
    layer: &str,
) -> Option<SheetFill> {
    if pattern.lines.is_empty() || loops.is_empty() || !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    // R(-rotation) · base, in pattern millimetres.
    let (sin, cos) = (-rotation).sin_cos();
    let back = [
        (cos * base[0] - sin * base[1]) / scale,
        (sin * base[0] + cos * base[1]) / scale,
    ];
    let lines = pattern
        .lines
        .iter()
        .map(|line| SheetPatternLine {
            angle_deg: line.angle,
            origin_mm: [line.origin[0] + back[0], line.origin[1] + back[1]],
            // Each next line moves across by the spacing, and along by the shift on its own side.
            shift_mm: line.shift * line.spacing.signum(),
            spacing_mm: line.spacing.abs(),
            dashes_mm: line.dashes.clone(),
        })
        .collect();
    Some(SheetFill {
        loops,
        colour,
        pattern: FillPattern::Hatch {
            name: pattern.name.clone(),
            scale,
            angle_deg: rotation.to_degrees(),
            lines,
            width_mm,
        },
        layer: layer.to_owned(),
    })
}

/// The width and colour each object's page lines are drawn with, by the object they come from. A
/// dimension's lines and arrowheads take them on the sheet, as the page draws them: the page's
/// width in millimetres, and the colour it prints.
fn annotation_looks(page: &Page) -> HashMap<u64, (f64, [u8; 3])> {
    let mut looks = HashMap::new();
    // A line or a hatch gives the width and colour its object draws with.
    for mark in &page.marks {
        match mark {
            Mark::Line {
                source: Some(id),
                width,
                colour,
                ..
            }
            | Mark::Hatch {
                source: Some(id),
                width,
                colour,
                ..
            } => {
                looks.entry(*id).or_insert((*width, rgb(*colour)));
            }
            _ => {}
        }
    }
    // An object with no line or hatch, such as a text, takes its colour from its filled outlines.
    for mark in &page.marks {
        if let Mark::Fill {
            source: Some(id),
            colour,
            ..
        } = mark
        {
            looks.entry(*id).or_insert((0.0, rgb(*colour)));
        }
    }
    looks
}

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn a_text_takes_its_colour_from_its_letters_and_a_line_its_width() {
        let page = Page {
            name: "Plan".to_owned(),
            size: [297.0, 210.0],
            marks: vec![
                Mark::Fill {
                    contours: Vec::new(),
                    colour: [1.0, 0.0, 0.0],
                    source: Some(7),
                },
                Mark::Line {
                    points: Vec::new(),
                    closed: false,
                    colour: [0.0, 0.0, 1.0],
                    width: 0.25,
                    dashes: Vec::new(),
                    source: Some(8),
                    arc: None,
                },
            ],
        };
        let looks = annotation_looks(&page);
        assert_eq!(looks[&7], (0.0, [255, 0, 0]), "the letters' colour");
        assert_eq!(
            looks[&8],
            (0.25, [0, 0, 255]),
            "the line's width and colour"
        );
    }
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
        text_rows(&parts.text, mm, layer.to_owned(), look.1)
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
fn text_rows(text: &Text, mm: f64, layer: String, colour: [u8; 3]) -> Vec<SheetText> {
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
                colour,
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

/// The sheet marks a page mark makes: a hatch is one HATCH with its pattern's lines, an arc or
/// circle the page carries whole is one ARC or CIRCLE, and any other mark is as it always was.
fn sheet_marks(mark: &Mark, layer_of: &impl Fn(Option<u64>) -> String) -> Vec<SheetMark> {
    if let Mark::Hatch {
        rings,
        pattern,
        scale,
        base,
        colour,
        width,
        source,
        ..
    } = mark
    {
        return pattern_fill(
            rings.clone(),
            pattern,
            (*scale, 0.0),
            *base,
            rgb(*colour),
            *width,
            &layer_of(*source),
        )
        .map(SheetMark::Fill)
        .into_iter()
        .collect();
    }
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
    sheet_mark(mark, layer_of).into_iter().collect()
}

/// A page mark as a sheet mark. A page's invisible text (for search) has no sheet mark: the text
/// itself is written as editable text from its annotation.
fn sheet_mark(mark: &Mark, layer_of: &impl Fn(Option<u64>) -> String) -> Option<SheetMark> {
    Some(match mark {
        Mark::Text { .. } => return None,
        // Hatches are written as their lines, by `sheet_marks`' caller.
        Mark::Hatch { .. } => return None,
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
    })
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
            [0, 0, 0],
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
        let rows = text_rows(
            &note("Stair", [0.0, 1.0, 0.0]),
            1.0,
            "Notes".to_owned(),
            [0, 0, 0],
        );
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

    /// A sheet of two details, one of each scale, each showing the same 4 m wall through the origin, in a
    /// model of `unit`. The first detail's frame is at the left of the paper, the second's to its right.
    fn sheet_with_walls(unit: curva_document::Unit, scales: [f64; 2]) -> (Document, u64) {
        let mut doc = Document::default();
        let metres = unit == curva_document::Unit::Metres;
        if metres {
            doc.set_unit(unit, false);
        }
        let half = if metres { 2.0 } else { 2000.0 };
        doc.add(Curve::line([-half, 0.0, 0.0], [half, 0.0, 0.0]).unwrap());
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        for (i, scale) in scales.into_iter().enumerate() {
            let x = 50.0 + 150.0 * i as f64;
            let frame = doc.add(
                Curve::polyline(
                    vec![
                        [x, 50.0, 0.0],
                        [x + 100.0, 50.0, 0.0],
                        [x + 100.0, 150.0, 0.0],
                        [x, 150.0, 0.0],
                    ],
                    true,
                )
                .unwrap(),
            );
            doc.add_detail(
                sheet,
                curva_document::layouts::Detail {
                    frame,
                    projection: "Top".to_owned(),
                    target: [0.0; 3],
                    distance: 1.0,
                    scale: Some(scale),
                    display: "Wireframe".to_owned(),
                    locked: false,
                    hidden_layers: Vec::new(),
                    look: None,
                },
            );
        }
        (doc, sheet)
    }

    /// The lengths, in millimetres on the paper, of the wall lines: the horizontal lines through the
    /// middle of the frames that are longer than the frames' own edges.
    fn wall_lengths(sheet: &Sheet) -> Vec<f64> {
        let mut lengths: Vec<f64> = sheet
            .marks
            .iter()
            .filter_map(|mark| match mark {
                SheetMark::Line(line)
                    if line.points.len() == 2
                        && line.points.iter().all(|p| (p[1] - 100.0).abs() < 1e-6) =>
                {
                    Some((line.points[1][0] - line.points[0][0]).abs())
                }
                _ => None,
            })
            .filter(|length| *length > 10.0)
            .collect();
        lengths.sort_by(f64::total_cmp);
        lengths
    }

    #[test]
    fn a_wall_at_1_50_and_at_1_200_is_80_and_20_mm_on_paper_in_millimetres_and_in_metres() {
        for unit in [
            curva_document::Unit::Millimetres,
            curva_document::Unit::Metres,
        ] {
            let (doc, sheet) = sheet_with_walls(unit, [0.02, 0.005]);
            let page = sheet_of_layout(&doc, sheet, &FieldContext::default(), PrintColour::Display)
                .expect("the sheet");
            let lengths = wall_lengths(&page);
            assert_eq!(lengths.len(), 2, "{unit:?}: one wall line per detail");
            assert!(
                (lengths[0] - 20.0).abs() < 1e-6 && (lengths[1] - 80.0).abs() < 1e-6,
                "{unit:?}: a 4 m wall is 20 mm at 1:200 and 80 mm at 1:50, got {lengths:?}"
            );
        }
    }

    #[test]
    fn a_patterned_hatch_is_one_fill_with_its_lines_and_a_solid_one_stays_on_the_page() {
        let mut doc = Document::default();
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        let square = Curve::polyline(
            vec![
                [20.0, 20.0, 0.0],
                [80.0, 20.0, 0.0],
                [80.0, 60.0, 0.0],
                [20.0, 60.0, 0.0],
            ],
            true,
        )
        .unwrap();
        let hatch = |pattern: &str| curva_document::annotation::Hatch {
            loops: vec![square.clone()],
            pattern: pattern.to_owned(),
            scale: 2.0,
            rotation: 0.0,
            base: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        };
        let fill = hatch_fill(
            doc.state(),
            &hatch("ANSI31"),
            1.0,
            "Hatch",
            (0.1, [0, 0, 0]),
        )
        .expect("a patterned hatch is one fill");
        let FillPattern::Hatch {
            name, scale, lines, ..
        } = fill.pattern
        else {
            panic!("the fill keeps its pattern");
        };
        assert_eq!(name, "ANSI31");
        assert_eq!(scale, 2.0);
        assert!(
            !lines.is_empty(),
            "the pattern's line families go out with it"
        );
        assert_eq!(fill.loops.len(), 1, "one loop for the region");
        assert!(
            hatch_fill(doc.state(), &hatch("Solid"), 1.0, "Hatch", (0.1, [0, 0, 0])).is_none(),
            "a solid pattern stays with the page's fill"
        );
    }

    #[test]
    fn a_page_hatch_is_one_fill_whose_lines_sit_where_the_page_draws_them_at_1_50_and_1_100() {
        let pattern = curva_document::hatch::Pattern {
            name: "Brick".to_owned(),
            description: String::new(),
            lines: vec![curva_document::hatch::PatternLine {
                angle: 0.0,
                origin: [0.0, 0.0],
                shift: 0.0,
                spacing: 3.0,
                dashes: Vec::new(),
            }],
        };
        let rings = vec![vec![[20.0, 20.0], [80.0, 20.0], [80.0, 60.0], [20.0, 60.0]]];
        // The page's factor is paper millimetres per pattern millimetre: half as big at 1:100.
        for (scale, name) in [(1.0, "1:50"), (0.5, "1:100")] {
            let mark = Mark::Hatch {
                rings: rings.clone(),
                pattern: pattern.clone(),
                scale,
                base: [10.0, 20.0],
                colour: [0.0; 3],
                width: 0.1,
                source: None,
            };
            let page = Page {
                name: "Plan".to_owned(),
                size: [297.0, 210.0],
                marks: vec![mark],
            };
            let sheet = sheet_of_page(&page, |_| "Hatch".to_owned());
            let [SheetMark::Fill(fill)] = sheet.marks.as_slice() else {
                panic!("{name}: the hatch is one fill");
            };
            let FillPattern::Hatch {
                scale: sheet_scale,
                lines,
                width_mm,
                ..
            } = &fill.pattern
            else {
                panic!("{name}: the fill keeps its pattern");
            };
            assert_eq!(*sheet_scale, scale, "{name}: the scale is the page's");
            assert_eq!(*width_mm, 0.1, "{name}: the page's hatch weight is kept");
            assert_eq!(fill.loops.len(), 1, "{name}: one region");
            let line = &lines[0];
            assert!(
                (line.spacing_mm * sheet_scale - 3.0 * scale).abs() < 1e-9,
                "{name}: 3 pattern millimetres between lines, scaled to paper"
            );
            assert!(
                (line.origin_mm[0] * sheet_scale - 10.0).abs() < 1e-9
                    && (line.origin_mm[1] * sheet_scale - 20.0).abs() < 1e-9,
                "{name}: the first line starts at the page's base point"
            );
        }
    }

    #[test]
    fn a_sheet_text_stays_text_at_its_height_whatever_the_scales_of_the_details_on_it() {
        let (mut doc, sheet) = sheet_with_walls(curva_document::Unit::Millimetres, [0.02, 0.005]);
        doc.set_space(Some(sheet));
        doc.add_annotation(Annotation::Text(Text {
            content: "Oak floor".to_owned(),
            origin: [20.0, 20.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        }));
        let page = sheet_of_layout(&doc, sheet, &FieldContext::default(), PrintColour::Display)
            .expect("the sheet");
        let texts: Vec<&SheetText> = page
            .marks
            .iter()
            .filter_map(|mark| match mark {
                SheetMark::Text(text) => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(texts.len(), 1, "the sheet's text is one editable text");
        assert_eq!(texts[0].text, "Oak floor");
        assert!(
            (texts[0].height_mm - 3.5).abs() < 1e-6,
            "the text keeps its 3.5 mm height, got {}",
            texts[0].height_mm
        );
    }
}

//! A sheet as plain data, for the DXF and DWG writers to draw on paper: a layout's name and paper
//! size, and its marks. Nothing here knows of pages, documents or the viewport; whatever makes a
//! sheet fills these in. Every length is in millimetres on the paper, and every point is on the
//! paper's plane, with the origin at its lower left corner.

/// A sheet: a DXF layout of `width_mm` by `height_mm`, drawn with `marks` in the order given.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    /// The layout's name, as the drawing's layout tab shows it.
    pub name: String,
    /// The paper's width and height, in millimetres.
    pub width_mm: f64,
    /// The paper's height, in millimetres.
    pub height_mm: f64,
    /// What is drawn, in order.
    pub marks: Vec<SheetMark>,
}

/// One thing drawn on a sheet.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetMark {
    /// A line through `points`, closed back to its first point when `closed`.
    Line(SheetLine),
    /// A filled area: its loops, with holes inside the outer loop.
    Fill(SheetFill),
    /// A line of text.
    Text(SheetText),
    /// An arc, written as an ARC entity and not as short lines.
    Arc(SheetArc),
    /// A whole circle, written as a CIRCLE entity and not as short lines.
    Circle(SheetCircle),
}

/// An arc: part of a circle, starting `start_deg` counter-clockwise from the paper's horizontal and
/// turning `sweep_deg` counter-clockwise; a negative sweep turns clockwise.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetArc {
    /// The centre, in millimetres on the paper.
    pub centre: [f64; 2],
    /// The radius, in millimetres.
    pub radius_mm: f64,
    /// Where it starts, in degrees counter-clockwise from the paper's horizontal.
    pub start_deg: f64,
    /// How far it turns, in degrees; negative turns clockwise.
    pub sweep_deg: f64,
    /// The width in millimetres; `0.0` is a hairline.
    pub width_mm: f64,
    /// The dash pattern in millimetres, as for a [`SheetLine`]; empty is solid.
    pub dashes_mm: Vec<f64>,
    /// The colour, red, green and blue from 0 to 255.
    pub colour: [u8; 3],
    /// The layer it is drawn on.
    pub layer: String,
}

/// A whole circle, styled as a [`SheetArc`] is.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetCircle {
    /// The centre, in millimetres on the paper.
    pub centre: [f64; 2],
    /// The radius, in millimetres.
    pub radius_mm: f64,
    /// The width in millimetres; `0.0` is a hairline.
    pub width_mm: f64,
    /// The dash pattern in millimetres; empty is solid.
    pub dashes_mm: Vec<f64>,
    /// The colour, red, green and blue from 0 to 255.
    pub colour: [u8; 3],
    /// The layer it is drawn on.
    pub layer: String,
}

/// A line: its points in millimetres, its width and dash pattern in millimetres, its colour, and
/// the layer it is drawn on.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetLine {
    /// The points, in millimetres on the paper.
    pub points: Vec<[f64; 2]>,
    /// Whether the line closes back to its first point.
    pub closed: bool,
    /// The line's width in millimetres; `0.0` is a hairline, the thinnest the device can draw.
    pub width_mm: f64,
    /// The dash pattern in millimetres, dashes positive and gaps negative; empty is solid.
    pub dashes_mm: Vec<f64>,
    /// The colour, red, green and blue from 0 to 255.
    pub colour: [u8; 3],
    /// The layer it is drawn on.
    pub layer: String,
}

/// A filled area: the loops of its outline, the first the outer edge and the rest holes, its
/// colour, how it is filled, and the layer it is drawn on.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetFill {
    /// The loops of the outline, in millimetres on the paper.
    pub loops: Vec<Vec<[f64; 2]>>,
    /// The colour, red, green and blue from 0 to 255.
    pub colour: [u8; 3],
    /// How it is filled.
    pub pattern: FillPattern,
    /// The layer it is drawn on.
    pub layer: String,
}

/// One family of parallel lines of a pattern, in the pattern's own millimetres (before its scale).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetPatternLine {
    /// Their direction, in degrees counter-clockwise from the pattern's X.
    pub angle_deg: f64,
    /// A point the first line passes through.
    pub origin_mm: [f64; 2],
    /// How far each next line's dashes move along it.
    pub shift_mm: f64,
    /// How far apart the lines are, across them.
    pub spacing_mm: f64,
    /// Dash lengths: pen down when positive, a gap when negative; solid when empty.
    pub dashes_mm: Vec<f64>,
}

/// How a fill is filled.
#[derive(Clone, Debug, PartialEq)]
pub enum FillPattern {
    /// Solid, in the fill's colour.
    Solid,
    /// A named line pattern at `scale` times its own size and turned `angle_deg` degrees
    /// counter-clockwise. Its line families go out with it, so the hatch draws the same in any
    /// program; `lines` may be empty, which leaves only the name.
    Hatch {
        /// The pattern's name.
        name: String,
        /// The pattern's scale.
        scale: f64,
        /// The pattern's angle, in degrees counter-clockwise.
        angle_deg: f64,
        /// The pattern's line families.
        lines: Vec<SheetPatternLine>,
        /// The width of the hatch's lines in millimetres; zero is a hairline.
        width_mm: f64,
    },
}

/// A line of text: its position on the paper, its height, its rotation, where it hangs from, its
/// font, the words, and the layer it is drawn on.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetText {
    /// The anchor on the paper, in millimetres.
    pub at: [f64; 2],
    /// The height of its capitals, in millimetres.
    pub height_mm: f64,
    /// The rotation in degrees counter-clockwise from the paper's horizontal.
    pub rotation_deg: f64,
    /// Where the anchor sits along the text.
    pub alignment: TextAlign,
    /// The font's name, or `None` for the drawing's default.
    pub font: Option<String>,
    /// The words.
    pub text: String,
    /// The layer it is drawn on.
    pub layer: String,
    /// Its colour, red, green and blue from 0 to 255.
    pub colour: [u8; 3],
}

/// Where a text's anchor sits along the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    /// The anchor is at the text's start.
    #[default]
    Left,
    /// The anchor is at the text's middle.
    Centre,
    /// The anchor is at the text's end.
    Right,
}

/// A sheet written to a DXF file: one layout per sheet, in order, each on paper of its size in
/// millimetres, with its marks drawn in its paper space. The lines keep their widths and dashes,
/// the fills their colours and patterns, the texts their words, as the sheet has them, so the
/// receiver sees the sheet and not a viewport of the model.
///
/// # Errors
/// A message when the file cannot be written.
pub fn write_dxf(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    let cad = build(sheets, acadrust::types::DxfVersion::AC1015)?;
    acadrust::DxfWriter::new(&cad)
        .write_to_vec()
        .map_err(|e| e.to_string())
}

/// The same sheets as a DWG file, written as `version` (the versions the DWG export offers).
///
/// # Errors
/// A message when the file cannot be written.
pub fn write_dwg(sheets: &[Sheet], version: crate::DwgVersion) -> Result<Vec<u8>, String> {
    let cad = build(sheets, version.drawing_version())?;
    acadrust::DwgWriter::write_to_vec(&cad).map_err(|e| e.to_string())
}

fn build(
    sheets: &[Sheet],
    version: acadrust::types::DxfVersion,
) -> Result<acadrust::CadDocument, String> {
    use acadrust::CadDocument;

    let mut cad = CadDocument::with_version(version);
    let mut dash_types: std::collections::BTreeMap<String, String> =
        std::collections::BTreeMap::new();
    for (index, sheet) in sheets.iter().enumerate() {
        let name = crate::layouts::layout_out(
            &mut cad,
            &sheet.name,
            index == 0,
            [sheet.width_mm, sheet.height_mm],
        );
        for mark in &sheet.marks {
            let entity = match mark {
                SheetMark::Line(line) => line_entity(&mut cad, &mut dash_types, line),
                SheetMark::Fill(fill) => fill_entity(&mut cad, fill),
                SheetMark::Text(text) => Some(text_entity(&mut cad, text)),
                SheetMark::Arc(arc) => {
                    let layer = layer_name(&mut cad, &arc.layer);
                    let entity =
                        arc_entity(arc.centre, arc.radius_mm, arc.start_deg, arc.sweep_deg);
                    Some(styled(
                        &mut cad,
                        &mut dash_types,
                        entity,
                        &layer,
                        arc.colour,
                        arc.width_mm,
                        &arc.dashes_mm,
                    ))
                }
                SheetMark::Circle(circle) => {
                    let layer = layer_name(&mut cad, &circle.layer);
                    let entity = circle_entity(circle.centre, circle.radius_mm);
                    Some(styled(
                        &mut cad,
                        &mut dash_types,
                        entity,
                        &layer,
                        circle.colour,
                        circle.width_mm,
                        &circle.dashes_mm,
                    ))
                }
            };
            if let Some(entity) = entity {
                cad.add_entity_to_layout(entity, &name)
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(cad)
}

/// A sheet line as a polyline on its layer, in its colour, weight and dashes; `None` when it has
/// fewer than two points.
fn line_entity(
    cad: &mut acadrust::CadDocument,
    dash_types: &mut std::collections::BTreeMap<String, String>,
    line: &SheetLine,
) -> Option<acadrust::entities::EntityType> {
    if line.points.len() < 2 {
        return None;
    }
    let points: Vec<[f64; 3]> = line.points.iter().map(|p| [p[0], p[1], 0.0]).collect();
    let entity = crate::export::polyline_entity(&points, line.closed);
    let layer = layer_name(cad, &line.layer);
    Some(styled(
        cad,
        dash_types,
        entity,
        &layer,
        line.colour,
        line.width_mm,
        &line.dashes_mm,
    ))
}

/// Gives an entity its layer, colour, width and dash pattern.
fn styled(
    cad: &mut acadrust::CadDocument,
    dash_types: &mut std::collections::BTreeMap<String, String>,
    mut entity: acadrust::entities::EntityType,
    layer: &str,
    colour: [u8; 3],
    width_mm: f64,
    dashes_mm: &[f64],
) -> acadrust::entities::EntityType {
    use acadrust::types::Color;

    let linetype = (!dashes_mm.is_empty()).then(|| dash_linetype(cad, dash_types, dashes_mm));
    let common = entity.common_mut();
    layer.clone_into(&mut common.layer);
    common.color = Color::Rgb {
        r: colour[0],
        g: colour[1],
        b: colour[2],
    };
    common.line_weight = crate::units::line_weight(width_mm);
    if let Some(linetype) = linetype {
        common.linetype = linetype;
    }
    entity
}

/// An ARC entity on the paper's plane: `start_deg` counter-clockwise, through `sweep_deg`.
fn arc_entity(
    centre: [f64; 2],
    radius_mm: f64,
    start_deg: f64,
    sweep_deg: f64,
) -> acadrust::entities::EntityType {
    use acadrust::entities::Arc;
    use acadrust::types::Vector3;

    // An ARC always turns counter-clockwise from its start, so a clockwise one starts where it ends.
    let (start_deg, sweep_deg) = if sweep_deg < 0.0 {
        (start_deg + sweep_deg, -sweep_deg)
    } else {
        (start_deg, sweep_deg)
    };
    let mut arc = Arc::new();
    arc.center = Vector3::new(centre[0], centre[1], 0.0);
    arc.radius = radius_mm;
    arc.start_angle = start_deg.to_radians();
    arc.end_angle = (start_deg + sweep_deg).to_radians();
    arc.normal = Vector3::new(0.0, 0.0, 1.0);
    acadrust::entities::EntityType::Arc(arc)
}

/// A CIRCLE entity on the paper's plane.
fn circle_entity(centre: [f64; 2], radius_mm: f64) -> acadrust::entities::EntityType {
    use acadrust::entities::Circle;
    use acadrust::types::Vector3;

    let circle = Circle::from_center_radius(Vector3::new(centre[0], centre[1], 0.0), radius_mm);
    acadrust::entities::EntityType::Circle(circle)
}

/// The name of the dash line type for `dashes_mm`, made in the drawing on first use.
fn dash_linetype(
    cad: &mut acadrust::CadDocument,
    dash_types: &mut std::collections::BTreeMap<String, String>,
    dashes_mm: &[f64],
) -> String {
    use acadrust::tables::{LineType, LineTypeElement};

    let next = dash_types.len();
    let linetype = dash_types
        .entry(format!("{dashes_mm:?}"))
        .or_insert_with(|| format!("CURVA_SHEET_{next}"))
        .clone();
    if cad.line_types.get(&linetype).is_none() {
        let mut dashes = LineType::new(linetype.clone());
        for length in dashes_mm {
            dashes.add_element(if *length >= 0.0 {
                LineTypeElement::dash(*length)
            } else {
                LineTypeElement::space(-*length)
            });
        }
        dashes.pattern_length = dashes_mm.iter().map(|l| l.abs()).sum();
        let _ = cad.line_types.add(dashes);
    }
    linetype
}

/// A sheet fill as a hatch on its layer, solid or patterned; `None` when no loop has three points.
fn fill_entity(
    cad: &mut acadrust::CadDocument,
    fill: &SheetFill,
) -> Option<acadrust::entities::EntityType> {
    use acadrust::entities::Hatch as CadHatch;
    use acadrust::entities::hatch::{
        BoundaryEdge, BoundaryPath, HatchPattern, HatchPatternLine, PolylineEdge,
    };
    use acadrust::types::{Color, Vector2};

    let mut entity = if let FillPattern::Hatch {
        name,
        scale,
        angle_deg,
        lines,
        width_mm,
    } = &fill.pattern
    {
        // The pattern is written as its own line families, so any program draws it the same way
        // without knowing the name; the name is kept beside them.
        let mut pattern = HatchPattern::new(name.clone());
        for line in lines {
            pattern.add_line(HatchPatternLine {
                angle: line.angle_deg.to_radians(),
                base_point: Vector2::new(line.origin_mm[0], line.origin_mm[1]),
                offset: Vector2::new(line.shift_mm, line.spacing_mm),
                dash_lengths: line.dashes_mm.clone(),
            });
        }
        let mut hatch = CadHatch::with_pattern(pattern);
        hatch.pattern_scale = *scale;
        hatch.pattern_angle = angle_deg.to_radians();
        hatch.common.line_weight = crate::units::line_weight(*width_mm);
        hatch
    } else {
        CadHatch::solid()
    };
    for loop_points in &fill.loops {
        if loop_points.len() < 3 {
            continue;
        }
        let flat: Vec<Vector2> = loop_points
            .iter()
            .map(|p| Vector2::new(p[0], p[1]))
            .collect();
        let mut path = BoundaryPath::new();
        path.flags.set_polyline(true);
        path.add_edge(BoundaryEdge::Polyline(PolylineEdge::new(flat, true)));
        entity.paths.push(path);
    }
    if entity.paths.is_empty() {
        return None;
    }
    let layer = layer_name(cad, &fill.layer);
    entity.common.layer.clone_from(&layer);
    entity.common.color = Color::Rgb {
        r: fill.colour[0],
        g: fill.colour[1],
        b: fill.colour[2],
    };
    Some(acadrust::entities::EntityType::Hatch(Box::new(entity)))
}

/// A sheet text as an editable text entity, with its font as a text style when it names one.
fn text_entity(
    cad: &mut acadrust::CadDocument,
    text: &SheetText,
) -> acadrust::entities::EntityType {
    use acadrust::entities::{Text as CadText, TextHorizontalAlignment};
    use acadrust::tables::TextStyle;
    use acadrust::types::Vector3;

    let mut entity = CadText::new();
    entity.value = text.text.clone();
    entity.insertion_point = Vector3::new(text.at[0], text.at[1], 0.0);
    entity.height = text.height_mm;
    entity.rotation = text.rotation_deg.to_radians();
    entity.horizontal_alignment = match text.alignment {
        TextAlign::Left => TextHorizontalAlignment::Left,
        TextAlign::Centre => TextHorizontalAlignment::Center,
        TextAlign::Right => TextHorizontalAlignment::Right,
    };
    if !matches!(text.alignment, TextAlign::Left) {
        entity.alignment_point = Some(Vector3::new(text.at[0], text.at[1], 0.0));
    }
    if let Some(font) = &text.font {
        if cad.text_styles.get(font).is_none() {
            let mut style = TextStyle::new(font.clone());
            style.handle = cad.allocate_handle();
            style.true_type_font.clone_from(font);
            let _ = cad.text_styles.add(style);
        }
        entity.style.clone_from(font);
    }
    let layer = layer_name(cad, &text.layer);
    entity.common.layer.clone_from(&layer);
    entity.common.color = acadrust::types::Color::Rgb {
        r: text.colour[0],
        g: text.colour[1],
        b: text.colour[2],
    };
    acadrust::entities::EntityType::Text(entity)
}

/// The DXF layer a sheet's layer is written as: its name with `::` as the file names sublayers,
/// made once.
fn layer_name(cad: &mut acadrust::CadDocument, name: &str) -> String {
    let dxf = crate::export::dxf_name(&name.replace("::", "$"));
    if cad.layers.get(&dxf).is_none() {
        let mut layer = acadrust::Layer::new(dxf.clone());
        layer.handle = cad.allocate_handle();
        let _ = cad.layers.add(layer);
    }
    dxf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DwgVersion, Format, read};
    use acadrust::entities::EntityType;

    fn sheet() -> Sheet {
        Sheet {
            name: "Plan".to_owned(),
            width_mm: 297.0,
            height_mm: 210.0,
            marks: vec![
                SheetMark::Line(SheetLine {
                    points: vec![[10.0, 10.0], [200.0, 10.0], [200.0, 150.0]],
                    closed: false,
                    width_mm: 0.5,
                    dashes_mm: vec![5.0, -2.0],
                    colour: [255, 0, 0],
                    layer: "Walls::Ext".to_owned(),
                }),
                SheetMark::Fill(SheetFill {
                    loops: vec![vec![[20.0, 20.0], [80.0, 20.0], [80.0, 60.0], [20.0, 60.0]]],
                    colour: [0, 0, 0],
                    pattern: FillPattern::Hatch {
                        name: "ANSI31".to_owned(),
                        scale: 2.0,
                        angle_deg: 30.0,
                        lines: Vec::new(),
                        width_mm: 0.25,
                    },
                    layer: "Hatch".to_owned(),
                }),
                SheetMark::Text(SheetText {
                    at: [100.0, 100.0],
                    height_mm: 3.5,
                    rotation_deg: 0.0,
                    alignment: TextAlign::Left,
                    font: None,
                    text: "Oak floor".to_owned(),
                    layer: "Notes".to_owned(),
                    colour: [0, 0, 0],
                }),
            ],
        }
    }

    /// The entities of a layout's paper space, read back from the file.
    fn paper(bytes: &[u8], format: Format, layout: &str) -> Vec<EntityType> {
        let cad = read(bytes, format).unwrap();
        let block = cad
            .objects
            .values()
            .find_map(|o| match o {
                acadrust::objects::ObjectType::Layout(l) if l.name == layout => {
                    Some(l.block_record)
                }
                _ => None,
            })
            .expect("the layout is there");
        let record = cad
            .block_records
            .iter()
            .find(|b| b.handle == block)
            .expect("its paper space");
        record
            .entity_handles
            .iter()
            .filter_map(|h| cad.get_entity(*h).cloned())
            .collect()
    }

    #[test]
    fn a_text_keeps_its_colour_in_dxf_and_dwg() {
        let sheet = Sheet {
            name: "Plan".to_owned(),
            width_mm: 297.0,
            height_mm: 210.0,
            marks: vec![SheetMark::Text(SheetText {
                at: [10.0, 10.0],
                height_mm: 3.5,
                rotation_deg: 0.0,
                alignment: TextAlign::Left,
                font: None,
                text: "Red note".to_owned(),
                layer: "Notes".to_owned(),
                colour: [255, 0, 0],
            })],
        };
        let files = [
            (
                write_dxf(std::slice::from_ref(&sheet)).unwrap(),
                Format::Dxf,
            ),
            (
                write_dwg(std::slice::from_ref(&sheet), DwgVersion::Acad2013).unwrap(),
                Format::Dwg,
            ),
        ];
        for (bytes, format) in files {
            let texts: Vec<_> = paper(&bytes, format, "Plan")
                .into_iter()
                .filter_map(|e| match e {
                    EntityType::Text(t) => Some(t),
                    _ => None,
                })
                .collect();
            assert_eq!(texts.len(), 1, "{format:?}: one text");
            assert_eq!(
                texts[0].common.color,
                acadrust::types::Color::Rgb { r: 255, g: 0, b: 0 },
                "{format:?}: the text keeps its colour"
            );
        }
    }

    /// A sheet with one patterned region: a square with one family of lines at 45 degrees, 3 mm
    /// apart across, dashed.
    fn one_hatch() -> Sheet {
        Sheet {
            name: "Plan".to_owned(),
            width_mm: 297.0,
            height_mm: 210.0,
            marks: vec![SheetMark::Fill(SheetFill {
                loops: vec![vec![[20.0, 20.0], [80.0, 20.0], [80.0, 60.0], [20.0, 60.0]]],
                colour: [0, 0, 0],
                pattern: FillPattern::Hatch {
                    name: "Brick".to_owned(),
                    scale: 2.0,
                    angle_deg: 30.0,
                    lines: vec![SheetPatternLine {
                        angle_deg: 45.0,
                        origin_mm: [0.0, 0.0],
                        shift_mm: 0.0,
                        spacing_mm: 3.0,
                        dashes_mm: vec![4.0, -1.0],
                    }],
                    width_mm: 0.25,
                },
                layer: "Hatch".to_owned(),
            })],
        }
    }

    #[test]
    fn a_patterned_region_is_one_hatch_with_its_own_lines_in_dxf_and_dwg() {
        let sheet = one_hatch();
        let files = [
            (
                write_dxf(std::slice::from_ref(&sheet)).unwrap(),
                Format::Dxf,
            ),
            (
                write_dwg(std::slice::from_ref(&sheet), DwgVersion::Acad2013).unwrap(),
                Format::Dwg,
            ),
        ];
        for (bytes, format) in files {
            let hatches: Vec<_> = paper(&bytes, format, "Plan")
                .into_iter()
                .filter_map(|e| match e {
                    EntityType::Hatch(h) => Some(h),
                    _ => None,
                })
                .collect();
            assert_eq!(hatches.len(), 1, "{format:?}: one HATCH per region");
            let hatch = &hatches[0];
            assert_eq!(hatch.pattern.name, "Brick", "{format:?}: the name is kept");
            assert_eq!(hatch.pattern_scale, 2.0, "{format:?}: the scale is kept");
            assert_eq!(
                hatch.paths.len(),
                1,
                "{format:?}: one boundary for the region"
            );
            assert_eq!(
                hatch.pattern.lines.len(),
                1,
                "{format:?}: its one family of lines"
            );
            let line = &hatch.pattern.lines[0];
            assert!(
                (line.angle - 45f64.to_radians()).abs() < 1e-9,
                "{format:?}: angle"
            );
            assert!(
                (line.offset.y - 3.0).abs() < 1e-9,
                "{format:?}: 3 mm between lines, in pattern units"
            );
            assert_eq!(line.dash_lengths, vec![4.0, -1.0], "{format:?}: dashes");
            assert_eq!(
                hatch.common.line_weight,
                crate::units::line_weight(0.25),
                "{format:?}: the hatch keeps its line weight"
            );
        }
    }

    #[test]
    fn a_sheet_keeps_its_widths_dashes_hatches_and_texts_in_dxf_and_dwg() {
        let files = [
            (write_dxf(&[sheet()]).unwrap(), Format::Dxf),
            (
                write_dwg(&[sheet()], DwgVersion::Acad2013).unwrap(),
                Format::Dwg,
            ),
        ];
        for (bytes, format) in files {
            let entities = paper(&bytes, format, "Plan");
            let lines: Vec<_> = entities
                .iter()
                .filter_map(|e| match e {
                    EntityType::LwPolyline(p) => Some(p),
                    _ => None,
                })
                .collect();
            assert_eq!(lines.len(), 1, "{format:?}: the line");
            assert_eq!(
                lines[0].common.line_weight,
                crate::units::line_weight(0.5),
                "{format:?}: its width"
            );
            assert_eq!(lines[0].common.layer, "Walls$Ext", "{format:?}: its layer");
            assert!(
                lines[0].common.linetype.starts_with("CURVA_SHEET_"),
                "{format:?}: its dashes are a linetype of its own"
            );
            let cad = read(&bytes, format).unwrap();
            let dashes = cad
                .line_types
                .get(&lines[0].common.linetype)
                .expect("the dash linetype is in the file");
            let lengths: Vec<f64> = dashes.elements.iter().map(|e| e.length).collect();
            assert_eq!(lengths, [5.0, -2.0], "{format:?}: dash 5 mm, gap 2 mm");
            let texts: Vec<&str> = entities
                .iter()
                .filter_map(|e| match e {
                    EntityType::Text(t) => Some(t.value.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(texts, ["Oak floor"], "{format:?}: the text");
            let hatches = entities
                .iter()
                .filter(|e| matches!(e, EntityType::Hatch(h) if h.pattern.name == "ANSI31"))
                .count();
            assert_eq!(hatches, 1, "{format:?}: the hatch");
        }
    }

    /// A sheet with one arc and one circle, for the read-back test.
    fn arc_and_circle_sheet() -> Sheet {
        Sheet {
            name: "Plan".to_owned(),
            width_mm: 297.0,
            height_mm: 210.0,
            marks: vec![
                SheetMark::Arc(SheetArc {
                    centre: [10.0, 20.0],
                    radius_mm: 5.0,
                    start_deg: 30.0,
                    sweep_deg: 90.0,
                    width_mm: 0.25,
                    dashes_mm: Vec::new(),
                    colour: [255, 0, 0],
                    layer: "Swings".to_owned(),
                }),
                SheetMark::Circle(SheetCircle {
                    centre: [40.0, 50.0],
                    radius_mm: 7.0,
                    width_mm: 0.0,
                    dashes_mm: Vec::new(),
                    colour: [0, 0, 0],
                    layer: "Marks".to_owned(),
                }),
            ],
        }
    }

    #[test]
    fn arcs_and_circles_go_out_as_arcs_and_circles_and_read_back_in_dxf_and_dwg() {
        let sheet = arc_and_circle_sheet();
        let files = [
            (
                write_dxf(std::slice::from_ref(&sheet)).unwrap(),
                Format::Dxf,
            ),
            (
                write_dwg(std::slice::from_ref(&sheet), DwgVersion::Acad2013).unwrap(),
                Format::Dwg,
            ),
        ];
        for (bytes, format) in files {
            let entities = paper(&bytes, format, "Plan");
            let arcs: Vec<_> = entities
                .iter()
                .filter_map(|e| match e {
                    EntityType::Arc(a) => Some(a),
                    _ => None,
                })
                .collect();
            let circles: Vec<_> = entities
                .iter()
                .filter_map(|e| match e {
                    EntityType::Circle(c) => Some(c),
                    _ => None,
                })
                .collect();
            assert_eq!(arcs.len(), 1, "{format:?}: arcs");
            assert_eq!(circles.len(), 1, "{format:?}: circles");

            let arc = arcs[0];
            assert!(
                (arc.center.x - 10.0).abs() < 1e-6 && (arc.center.y - 20.0).abs() < 1e-6,
                "{format:?}: arc centre {:?}",
                arc.center
            );
            assert!(
                (arc.radius - 5.0).abs() < 1e-6,
                "{format:?}: arc radius {}",
                arc.radius
            );
            assert!(
                (arc.start_angle.to_degrees() - 30.0).abs() < 1e-6,
                "{format:?}: arc start {}",
                arc.start_angle.to_degrees()
            );
            assert!(
                (arc.end_angle.to_degrees() - 120.0).abs() < 1e-6,
                "{format:?}: arc end {}",
                arc.end_angle.to_degrees()
            );
            assert_eq!(arc.common.layer, "Swings", "{format:?}: arc layer");

            let circle = circles[0];
            assert!(
                (circle.center.x - 40.0).abs() < 1e-6 && (circle.center.y - 50.0).abs() < 1e-6,
                "{format:?}: circle centre {:?}",
                circle.center
            );
            assert!(
                (circle.radius - 7.0).abs() < 1e-6,
                "{format:?}: circle radius {}",
                circle.radius
            );
            assert_eq!(circle.common.layer, "Marks", "{format:?}: circle layer");
        }
    }

    #[test]
    fn a_sheet_keeps_its_paper_size_line_points_and_text_height_in_dxf_and_dwg() {
        let files = [
            (write_dxf(&[sheet()]).unwrap(), Format::Dxf),
            (
                write_dwg(&[sheet()], DwgVersion::Acad2013).unwrap(),
                Format::Dwg,
            ),
        ];
        for (bytes, format) in files {
            let cad = read(&bytes, format).unwrap();
            let layout = cad
                .objects
                .values()
                .find_map(|o| match o {
                    acadrust::objects::ObjectType::Layout(l) if l.name == "Plan" => Some(l),
                    _ => None,
                })
                .expect("the layout is there");
            assert_eq!(
                (layout.paper_width, layout.paper_height),
                (297.0, 210.0),
                "{format:?}: the page's size in millimetres"
            );
            let entities = paper(&bytes, format, "Plan");
            let line = entities
                .iter()
                .find_map(|e| match e {
                    EntityType::LwPolyline(p) => Some(p),
                    _ => None,
                })
                .expect("the line");
            let points: Vec<[f64; 2]> = line
                .vertices
                .iter()
                .map(|v| [v.location.x, v.location.y])
                .collect();
            assert_eq!(
                points,
                [[10.0, 10.0], [200.0, 10.0], [200.0, 150.0]],
                "{format:?}: the line's points in paper millimetres"
            );
            let height = entities
                .iter()
                .find_map(|e| match e {
                    EntityType::Text(t) => Some(t.height),
                    _ => None,
                })
                .expect("the text");
            assert!(
                (height - 3.5).abs() < 1e-9,
                "{format:?}: the text is 3.5 mm high, got {height}"
            );
        }
    }
}

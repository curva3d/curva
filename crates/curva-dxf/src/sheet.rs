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

/// How a fill is filled.
#[derive(Clone, Debug, PartialEq)]
pub enum FillPattern {
    /// Solid, in the fill's colour.
    Solid,
    /// A named line pattern, such as a hatch from a style, at `scale` times its own size and turned
    /// `angle_deg` degrees counter-clockwise.
    Hatch {
        /// The pattern's name.
        name: String,
        /// The pattern's scale.
        scale: f64,
        /// The pattern's angle, in degrees counter-clockwise.
        angle_deg: f64,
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
    use acadrust::entities::hatch::HatchPattern;
    use acadrust::entities::hatch::{BoundaryEdge, BoundaryPath, PolylineEdge};
    use acadrust::entities::{
        EntityType, Hatch as CadHatch, Text as CadText, TextHorizontalAlignment,
    };
    use acadrust::tables::{LineType, LineTypeElement, TextStyle};
    use acadrust::types::{Color, Vector2, Vector3};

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
            let (entity, layer) = match mark {
                SheetMark::Line(line) => {
                    if line.points.len() < 2 {
                        continue;
                    }
                    let points: Vec<[f64; 3]> =
                        line.points.iter().map(|p| [p[0], p[1], 0.0]).collect();
                    let mut entity = crate::export::polyline_entity(&points, line.closed);
                    let layer = layer_name(&mut cad, &line.layer);
                    let common = entity.common_mut();
                    common.layer.clone_from(&layer);
                    common.color = Color::Rgb {
                        r: line.colour[0],
                        g: line.colour[1],
                        b: line.colour[2],
                    };
                    common.line_weight = crate::units::line_weight(line.width_mm);
                    if !line.dashes_mm.is_empty() {
                        let key = format!("{:?}", line.dashes_mm);
                        let next = dash_types.len();
                        let linetype = dash_types
                            .entry(key.clone())
                            .or_insert_with(|| format!("CURVA_SHEET_{next}"))
                            .clone();
                        if cad.line_types.get(&linetype).is_none() {
                            let mut dashes = LineType::new(linetype.clone());
                            for length in &line.dashes_mm {
                                dashes.add_element(if *length >= 0.0 {
                                    LineTypeElement::dash(*length)
                                } else {
                                    LineTypeElement::space(-*length)
                                });
                            }
                            dashes.pattern_length = line.dashes_mm.iter().map(|l| l.abs()).sum();
                            let _ = cad.line_types.add(dashes);
                        }
                        common.linetype = linetype;
                    }
                    (entity, layer)
                }
                SheetMark::Fill(fill) => {
                    let mut entity = if let FillPattern::Hatch {
                        name,
                        scale,
                        angle_deg,
                    } = &fill.pattern
                    {
                        let mut hatch = CadHatch::with_pattern(HatchPattern::new(name.clone()));
                        hatch.pattern_scale = *scale;
                        hatch.pattern_angle = angle_deg.to_radians();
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
                        continue;
                    }
                    let layer = layer_name(&mut cad, &fill.layer);
                    entity.common.layer.clone_from(&layer);
                    entity.common.color = Color::Rgb {
                        r: fill.colour[0],
                        g: fill.colour[1],
                        b: fill.colour[2],
                    };
                    (EntityType::Hatch(Box::new(entity)), layer)
                }
                SheetMark::Text(text) => {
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
                    let layer = layer_name(&mut cad, &text.layer);
                    entity.common.layer.clone_from(&layer);
                    (EntityType::Text(entity), layer)
                }
            };
            let _ = layer;
            cad.add_entity_to_layout(entity, &name)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(cad)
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

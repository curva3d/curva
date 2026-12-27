//! The types a legend lists: each OPO type and name in use among the objects of the model, or among
//! those of one sheet's views, with the objects that have it. A type's name is the name the schedules
//! show for an object; an object with no name has the empty name.

use crate::opo::OpoObject;
use crate::schedule::{NUMBER_KEY, main_sizes, prefix_of, schedule_of_type};
use crate::annotation::{Annotation, Hatch, Text, TextAlign};
use crate::plan::{HatchDef, HatchSpec};
use crate::PrintWidth;
use crate::schedule::columns;
use curva_kernel::Point;
use crate::{Document, Shape};
use curva_kernel::Curve;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// One type in use: its OPO type, its name, and the objects that have it, in the document's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeUse {
    /// The OPO type, such as `IfcWall`.
    pub opo_type: String,
    /// The name the objects have; empty for those with none.
    pub name: String,
    /// The ids of the objects that have this type.
    pub objects: Vec<u64>,
}

/// The types in use among the objects of the document, or among the objects `only` names when it is
/// given (a sheet's views). Sorted by OPO type, then by name.
#[must_use]
pub fn types_in_use(doc: &Document, only: Option<&[u64]>) -> Vec<TypeUse> {
    let mut found: BTreeMap<(String, String), Vec<u64>> = BTreeMap::new();
    for object in &doc.state().objects {
        if only.is_some_and(|ids| !ids.contains(&object.id)) {
            continue;
        }
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        found
            .entry((opo.opo_type.clone(), object.name.clone()))
            .or_default()
            .push(object.id);
    }
    found
        .into_iter()
        .map(|((opo_type, name), objects)| TypeUse {
            opo_type,
            name,
            objects,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::types_in_use;
    use crate::Document;
    use crate::opo::OpoObject;

    fn object(doc: &mut Document, opo_type: &str, name: &str) -> u64 {
        let id = doc.add_opo(OpoObject::new(opo_type));
        doc.set_object_name(id, name);
        id
    }

    #[test]
    fn a_legend_lists_each_type_in_use_with_its_objects_and_only_a_sheets_views() {
        let mut doc = Document::default();
        let plain = object(&mut doc, "IfcWall", "");
        let also_plain = object(&mut doc, "IfcWall", "");
        let party = object(&mut doc, "IfcWall", "Party");
        let door = object(&mut doc, "door-single-swing", "");
        let all = types_in_use(&doc, None);
        let shown: Vec<(&str, &str, usize)> = all
            .iter()
            .map(|t| (t.opo_type.as_str(), t.name.as_str(), t.objects.len()))
            .collect();
        assert_eq!(
            shown,
            vec![
                ("IfcWall", "", 2),
                ("IfcWall", "Party", 1),
                ("door-single-swing", "", 1),
            ]
        );
        assert_eq!(all[0].objects, vec![plain, also_plain]);
        assert_eq!(all[2].objects, vec![door]);
        // On a sheet whose views show only one plain wall and the party wall.
        let views = types_in_use(&doc, Some(&[plain, party]));
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].objects, vec![plain]);
        assert_eq!(views[1].objects, vec![party]);
    }
}

/// One line of a legend: a type with its mark, its name, its count and its main sizes.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendRow {
    /// The mark: the schedule's prefix and a number, in the order the types come (`WL1`, `D1`).
    pub mark: String,
    /// The OPO type.
    pub opo_type: String,
    /// The name the objects have; empty for those with none.
    pub name: String,
    /// How many objects have this type.
    pub count: usize,
    /// The main sizes, as (schedule key, cell), taken from the type's first object.
    pub sizes: Vec<(&'static str, String)>,
    /// A wall's layers from outside to inside, as (thickness in millimetres, material); empty for others.
    pub layers: Vec<(f64, String)>,
}

/// The legend's rows: the walls, doors and windows in use (see `types_in_use`), each with its mark and
/// its sizes. Other types are left out.
#[must_use]
pub fn rows(doc: &Document, only: Option<&[u64]>) -> Vec<LegendRow> {
    let mut numbers: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for found in types_in_use(doc, only) {
        let Some(schedule) = schedule_of_type(&found.opo_type) else {
            continue;
        };
        let prefix = prefix_of(schedule);
        let number = numbers.entry(prefix).or_insert(0);
        *number += 1;
        let first = doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == found.objects[0]);
        let sizes = first
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => Some(main_sizes(doc, object, opo)),
                _ => None,
            })
            .unwrap_or_default();
        let layers = first
            .and_then(|object| match &object.shape {
                Shape::Opo(opo) => Some(layers_of(opo)),
                _ => None,
            })
            .unwrap_or_default();
        // The mark the type's first object has, when one is set; otherwise the number in its order.
        let mark = first
            .and_then(|object| object.user_text.get(NUMBER_KEY))
            .filter(|mark| !mark.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("{prefix}{number}"));
        out.push(LegendRow {
            mark,
            opo_type: found.opo_type,
            name: found.name,
            count: found.objects.len(),
            sizes,
            layers,
        });
    }
    out
}

#[cfg(test)]
mod row_tests {
    use super::rows;
    use crate::Document;
    use crate::opo::{OpoObject, PATH};

    fn wall(length: f64) -> OpoObject {
        let mut wall = OpoObject::new("IfcWall");
        wall.values
            .insert("unconnected_height".to_owned(), serde_json::json!(3.0));
        wall.inputs
            .insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]);
        wall
    }

    #[test]
    fn a_row_has_its_mark_its_count_and_its_height_in_millimetres() {
        let mut doc = Document::default();
        doc.add_opo(wall(3000.0));
        doc.add_opo(wall(2000.0));
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        let listed = rows(&doc, None);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].mark, "WL1");
        assert_eq!(listed[0].count, 2);
        assert_eq!(listed[0].sizes[0], ("height", "3000".to_owned()));
        assert_eq!(listed[1].mark, "D1");
        assert_eq!(listed[1].count, 1);
        assert_eq!(listed[1].sizes.len(), 2);
        // A type whose object has a mark set shows that mark instead.
        doc.set_user_text(&[door], crate::schedule::NUMBER_KEY, "D7");
        assert_eq!(rows(&doc, None)[1].mark, "D7");
    }
}

/// The layers of a wall as (thickness in millimetres, material), from its values; the stored
/// thicknesses are in metres.
fn layers_of(opo: &OpoObject) -> Vec<(f64, String)> {
    opo.values
        .get("layers")
        .and_then(serde_json::Value::as_array)
        .map_or_else(Vec::new, |layers| {
            layers
                .iter()
                .filter_map(|layer| {
                    let metres = layer.get("thickness")?.as_f64()?;
                    let material = layer
                        .get("material")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or_default();
                    Some((metres * 1000.0, material.to_owned()))
                })
                .collect()
        })
}


/// Draws a legend row's sketch: its curves in the model's units, each with its material's hatch. Set
/// once at start by curva-architecture, which owns the hatch lookup, as the builder is.
pub type Sketcher = fn(&LegendRow, f64) -> Vec<(Curve, HatchDef)>;

static SKETCHER: OnceLock<Sketcher> = OnceLock::new();

/// Sets the sketcher every document uses. Only the first call counts; returns whether this one did.
pub fn set_sketcher(sketcher: Sketcher) -> bool {
    SKETCHER.set(sketcher).is_ok()
}

/// Marks a legend's text object. The sketch curves a legend draws carry the legend's id under
/// `LEGEND_SKETCH_KEY`, so they are found and replaced with it.
pub const LEGEND_KEY: &str = ".curva.va.legend";
pub const LEGEND_SKETCH_KEY: &str = ".curva.va.legend.of";

/// A legend's text: one line for each row, its cells tab-separated: mark, type, name, count, sizes.
#[must_use]
pub fn rows_text(rows: &[LegendRow]) -> String {
    rows.iter()
        .map(|row| {
            let sizes: Vec<String> = row
                .sizes
                .iter()
                .map(|(key, cell)| format!("{key} {cell}"))
                .collect();
            format!(
                "{}  {}  {}  {}  {}",
                row.mark,
                row.opo_type,
                row.name,
                row.count,
                sizes.join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Set on a legend's anchor text: the rows it was last laid out from, so a refresh with the same
/// rows does nothing.
pub const LEGEND_SIGNATURE_KEY: &str = ".curva.va.legend.rows";
/// Set on a legend's anchor: the scale it was chosen at (`Auto` or `1:n`).
pub const LEGEND_SCALE_KEY: &str = ".curva.va.legend.scale";

/// The sketch scale of a row's type: 1:20 for walls, 1:50 for doors and windows (the drawing's
/// size on paper is its size in the model divided by this).
#[must_use]
pub fn scale_denominator(opo_type: &str) -> f64 {
    if opo_type == "IfcWall" { 20.0 } else { 50.0 }
}

/// A legend laid out at a point: its text cells, its sketch curves and the hatches over them, all
/// in the model.
#[derive(Debug, Default)]
pub struct Layout {
    /// Each text cell's point and content.
    pub text: Vec<(Point, String)>,
    /// The sketch outlines, placed in their rows.
    pub curves: Vec<Curve>,
    /// Each hatch: its outline (a closed curve in its row), its pattern name and its rotation.
    pub hatches: Vec<(Curve, String, f64)>,
    /// The bottom of each row, from the top of the legend down.
    pub row_bottoms: Vec<f64>,
    /// The height of each row.
    pub row_heights: Vec<f64>,
    /// The left edge of each text column (mark, type, name, count, sizes), after the sketch column.
    pub column_lefts: Vec<f64>,
}

/// Each text column's cells, in the order the legend shows them.
fn cells_of(row: &LegendRow) -> [String; 5] {
    let sizes: Vec<String> = row
        .sizes
        .iter()
        .map(|(key, cell)| format!("{key} {cell}"))
        .collect();
    [
        row.mark.clone(),
        row.opo_type.clone(),
        row.name.clone(),
        row.count.to_string(),
        sizes.join(", "),
    ]
}

/// The extent of curves in the model: lower corner and upper corner, `None` when there are no points.
fn extent(curves: &[Curve]) -> Option<([f64; 2], [f64; 2])> {
    let mut lo = [f64::MAX; 2];
    let mut hi = [f64::MIN; 2];
    let mut any = false;
    for curve in curves {
        for p in curve.control_points().ok()? {
            any = true;
            for axis in 0..2 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
    }
    any.then_some((lo, hi))
}

/// The matrix that scales by `k` and then moves the model by `(dx, dy)`.
fn scale_then_move(k: f64, dx: f64, dy: f64) -> [[f64; 4]; 4] {
    [
        [k, 0.0, 0.0, 0.0],
        [0.0, k, 0.0, 0.0],
        [0.0, 0.0, k, 0.0],
        [dx, dy, 0.0, 1.0],
    ]
}

/// The denominator of a legend's scale: the chosen one when it gives one (`Some`), else the type's.
fn denominator_of(row: &LegendRow, chosen: Option<f64>) -> f64 {
    chosen.unwrap_or_else(|| scale_denominator(&row.opo_type))
}

/// Lays a legend out at `origin`: one row per type, a sketch column first (scaled by the chosen
/// scale, or by the type's own when none is chosen), then the mark, type, name, count and sizes in
/// columns whose widths the table gives (`schedule::columns`). A row is as high as its sketch and a
/// margin, at least two text heights. `sketch` gives each row's outlines, with the pattern name of
/// a solid hatch over one (or `None`). Nothing is placed at the origin unless the legend is.
#[must_use]
pub fn layout(
    rows: &[LegendRow],
    origin: Point,
    height: f64,
    font: Option<&str>,
    per_unit: f64,
    chosen: Option<f64>,
    sketch: &dyn Fn(&LegendRow, f64) -> Vec<(Curve, Option<(String, f64)>)>,
) -> Layout {
    let cells: Vec<[String; 5]> = rows.iter().map(cells_of).collect();
    let words = cells
        .iter()
        .map(|cell| cell.join("\t"))
        .collect::<Vec<_>>()
        .join("\n");
    let aligns = [TextAlign::Left; 5];
    let widths: Vec<f64> = columns(&words, &aligns, font, height)
        .iter()
        .map(|column| column.width)
        .collect();
    let scaled: Vec<(Vec<(Curve, Option<(String, f64)>)>, ([f64; 2], [f64; 2]))> = rows
        .iter()
        .map(|row| {
            let k = 1.0 / denominator_of(row, chosen);
            let items: Vec<(Curve, Option<(String, f64)>)> = sketch(row, per_unit)
                .into_iter()
                .filter_map(|(c, hatch)| {
                    c.mapped_affine(scale_then_move(k, 0.0, 0.0))
                        .ok()
                        .map(|c| (c, hatch))
                })
                .collect();
            let curves: Vec<Curve> = items.iter().map(|(c, _)| c.clone()).collect();
            let bounds = extent(&curves).unwrap_or(([0.0, 0.0], [0.0, 0.0]));
            (items, bounds)
        })
        .collect();
    let sketch_width = scaled
        .iter()
        .map(|(_, (lo, hi))| hi[0] - lo[0])
        .fold(0.0_f64, f64::max);
    let sketch_column = sketch_width + height;
    let mut column_lefts = Vec::new();
    let mut left = origin[0] + sketch_column;
    for width in &widths {
        column_lefts.push(left);
        left += width;
    }
    let mut out = Layout {
        column_lefts: column_lefts.clone(),
        ..Layout::default()
    };
    let mut top = origin[1];
    for (row_cells, (items, (lo, hi))) in cells.iter().zip(&scaled) {
        let sketch_height = hi[1] - lo[1];
        let row_height = (sketch_height + height).max(2.0 * height);
        let bottom = top - row_height;
        let text_y = bottom + (row_height - height) / 2.0;
        for (column, content) in row_cells.iter().enumerate() {
            if content.is_empty() {
                continue;
            }
            out.text.push(([column_lefts[column], text_y, origin[2]], content.clone()));
        }
        // The sketch's left edge sits one text height in from the sketch column's left edge, and the
        // sketch is centred in its row.
        let dx = origin[0] + height - lo[0];
        let dy = bottom + (row_height - sketch_height) / 2.0 - lo[1];
        for (curve, hatch) in items {
            if let Ok(moved) = curve.mapped_affine(scale_then_move(1.0, dx, dy)) {
                if let Some((pattern, rotation)) = hatch {
                    out.hatches.push((moved.clone(), pattern.clone(), *rotation));
                }
                out.curves.push(moved);
            }
        }
        out.row_bottoms.push(bottom);
        out.row_heights.push(row_height);
        top = bottom;
    }
    out
}

/// The scale a legend's anchor chose, as its denominator: `1:50` gives 50, `Auto` or nothing `None`.
#[must_use]
pub fn chosen_scale(text: &str) -> Option<f64> {
    text.strip_prefix("1:").and_then(|n| n.parse::<f64>().ok())
}

/// The pattern a material's plan hatch becomes in a legend, with its rotation in radians. A solid
/// fill is "Solid". Line patterns map to the built-in "Hatch1" (lines at 45 degrees), or "Hatch3"
/// (crossed) for two or more families, turned from 45 degrees to the first family's angle. The
/// families' spacing and dashes are not carried over yet.
#[must_use]
pub fn pattern_of(spec: Option<&HatchSpec>) -> Option<(String, f64)> {
    match spec? {
        HatchSpec::Solid { .. } => Some(("Solid".to_owned(), 0.0)),
        HatchSpec::Lines { families, .. } => {
            let name = if families.len() >= 2 { "Hatch3" } else { "Hatch1" };
            let angle = families.first().map_or(0.0, |family| family.angle);
            Some((name.to_owned(), angle - std::f64::consts::FRAC_PI_4))
        }
    }
}

/// The outline line weight of a legend's sketches, in millimetres.
pub const OUTLINE_WIDTH_MM: f64 = 0.25;

impl Document {
    /// Brings each legend up to date with the model, after the walls are rebuilt. A legend is its
    /// anchor text at the picked point and its members, grouped with it: the sketch outlines (with
    /// their line weight), the solid hatches over them and the text cells, laid out by `layout`. The
    /// members are laid out again only when the rows or the chosen scale changed.
    pub(crate) fn refresh_legends(&mut self) {
        let anchors: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| object.user_text.contains_key(LEGEND_KEY))
            .map(|object| object.id)
            .collect();
        for anchor in anchors {
            let Some(object) = self.state.objects.iter().find(|o| o.id == anchor) else {
                continue;
            };
            let Shape::Annotation(Annotation::Text(text)) = &object.shape else {
                continue;
            };
            let (origin, x, y, height, font, style) = (
                text.origin,
                text.x,
                text.y,
                text.height,
                text.font.clone(),
                text.style,
            );
            let chosen = object
                .user_text
                .get(LEGEND_SCALE_KEY)
                .and_then(|text| chosen_scale(text));
            let rows = rows(self, None);
            let signature = format!(
                "{}\u{1}{}",
                rows_text(&rows),
                object.user_text.get(LEGEND_SCALE_KEY).map_or("", String::as_str)
            );
            if object.user_text.get(LEGEND_SIGNATURE_KEY) == Some(&signature) {
                continue;
            }
            let owner = anchor.to_string();
            let old: Vec<u64> = self
                .state
                .objects
                .iter()
                .filter(|o| o.user_text.get(LEGEND_SKETCH_KEY) == Some(&owner))
                .map(|o| o.id)
                .collect();
            self.remove(&old);
            let per_unit = self.state.unit.millimetres();
            let sketcher = SKETCHER.get().copied();
            let drawn = layout(
                &rows,
                origin,
                height,
                font.as_deref(),
                per_unit,
                chosen,
                &|row, unit| {
                    sketcher
                        .map(|sketch| {
                            sketch(row, unit)
                                .into_iter()
                                .map(|(curve, hatch)| (curve, pattern_of(hatch.spec.as_ref())))
                                .collect()
                        })
                        .unwrap_or_default()
                },
            );
            let mut members = Vec::new();
            for (at, content) in drawn.text {
                members.push(self.add_annotation(Annotation::Text(Text {
                    content,
                    origin: at,
                    x,
                    y,
                    height,
                    font: font.clone(),
                    align: TextAlign::Left,
                    style,
                    columns: Vec::new(),
                    heading_rows: 0,
                    total_rows: 0,
                })));
            }
            let mut outlines = Vec::new();
            for curve in drawn.curves {
                outlines.push(self.add_shape(Shape::Curve(curve)));
            }
            self.set_print_width(&outlines, PrintWidth::Millimetres(OUTLINE_WIDTH_MM));
            members.extend(outlines);
            for (curve, pattern, rotation) in drawn.hatches {
                let base = curve
                    .control_points()
                    .ok()
                    .and_then(|points| points.first().copied())
                    .unwrap_or([0.0; 3]);
                members.push(self.add_annotation(Annotation::Hatch(Hatch {
                    loops: vec![curve],
                    pattern,
                    scale: 1.0,
                    rotation,
                    base,
                    x: [1.0, 0.0, 0.0],
                    y: [0.0, 1.0, 0.0],
                })));
            }
            self.set_user_text(&members, LEGEND_SKETCH_KEY, &owner);
            self.set_user_text(&[anchor], LEGEND_SIGNATURE_KEY, &signature);
            let mut grouped = members.clone();
            grouped.push(anchor);
            self.add_to_group(&grouped, &format!("legend {owner}"));
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    use crate::opo::OpoObject;

    fn row(opo_type: &str, name: &str, mark: &str) -> LegendRow {
        LegendRow {
            mark: mark.to_owned(),
            opo_type: opo_type.to_owned(),
            name: name.to_owned(),
            count: 1,
            sizes: Vec::new(),
            layers: Vec::new(),
        }
    }

    /// A rectangle the size of a wall or a door, in model units of `per_unit` millimetres to one.
    fn rectangle(row: &LegendRow, per_unit: f64) -> Vec<(Curve, Option<(String, f64)>)> {
        let (w, h) = if row.opo_type == "IfcWall" {
            (1000.0, 200.0)
        } else {
            (900.0, 2100.0)
        };
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [w / per_unit, 0.0, 0.0],
                [w / per_unit, h / per_unit, 0.0],
                [0.0, h / per_unit, 0.0],
            ],
            true,
        )
        .into_iter()
        .map(|curve| (curve, Some(("Solid".to_owned(), 0.0))))
        .collect()
    }

    fn three_rows() -> Vec<LegendRow> {
        vec![
            row("IfcWall", "A", "WL1"),
            row("IfcWall", "B", "WL2"),
            row("door-single-swing", "", "D1"),
        ]
    }

    #[test]
    fn three_rows_share_their_columns_and_their_sketches_stand_inside_their_rows() {
        let at = [100.0, 200.0, 0.0];
        let out = layout(&three_rows(), at, 10.0, None, 1.0, None, &rectangle);
        assert_eq!(out.row_bottoms.len(), 3);
        assert_eq!(out.column_lefts.len(), 5);
        assert!(out.column_lefts[0] > at[0], "the columns start after the sketch column");
        let marks: Vec<&(Point, String)> = out
            .text
            .iter()
            .filter(|(_, content)| content.starts_with("WL") || content.starts_with('D'))
            .collect();
        assert_eq!(marks.len(), 3);
        assert!(marks.iter().all(|(p, _)| (p[0] - out.column_lefts[0]).abs() < 1e-9));
        assert_eq!(out.curves.len(), 3);
        assert_eq!(out.hatches.len(), 3, "each solid sketch gets its hatch");
        for (curve, (bottom, height)) in out.curves.iter().zip(out.row_bottoms.iter().zip(&out.row_heights)) {
            let (lo, hi) = extent(std::slice::from_ref(curve)).expect("a sketch has points");
            assert!(lo[1] >= *bottom - 1e-9 && hi[1] <= bottom + height + 1e-9, "sketch outside its row");
            assert!(hi[0] <= out.column_lefts[0] + 1e-9, "sketch outside the sketch column");
        }
    }

    #[test]
    fn a_wall_sketch_is_one_twentieth_of_its_size_in_a_millimetre_and_a_metre_model() {
        let wall = row("IfcWall", "A", "WL1");
        let mm = layout(std::slice::from_ref(&wall), [0.0, 0.0, 0.0], 10.0, None, 1.0, None, &rectangle);
        let (lo, hi) = extent(&mm.curves[..1]).expect("a sketch");
        assert!((hi[0] - lo[0] - 50.0).abs() < 1e-9);
        let m = layout(std::slice::from_ref(&wall), [0.0, 0.0, 0.0], 10.0, None, 1000.0, None, &rectangle);
        let (lo, hi) = extent(&m.curves[..1]).expect("a sketch");
        assert!((hi[0] - lo[0] - 0.05).abs() < 1e-9);
    }

    #[test]
    fn a_chosen_scale_replaces_the_types_own() {
        let wall = row("IfcWall", "A", "WL1");
        // 1:50 chosen for a wall: 1000 mm at 1:50 is 20 units in a millimetre model.
        let out = layout(std::slice::from_ref(&wall), [0.0, 0.0, 0.0], 10.0, None, 1.0, chosen_scale("1:50"), &rectangle);
        let (lo, hi) = extent(&out.curves[..1]).expect("a sketch");
        assert!((hi[0] - lo[0] - 20.0).abs() < 1e-9);
        assert_eq!(chosen_scale("Auto"), None);
    }

    #[test]
    fn a_refresh_adds_a_row_for_a_new_type_and_keeps_the_legend_where_it_was() {
        let mut doc = Document::default();
        doc.add_opo(OpoObject::new("IfcWall"));
        let anchor = doc.add_annotation(Annotation::Text(Text {
            content: String::new(),
            origin: [500.0, 700.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 10.0,
            font: None,
            align: TextAlign::Left,
            style: 0,
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
        }));
        doc.set_user_text(&[anchor], LEGEND_KEY, "1");
        doc.refresh_legends();
        let key = anchor.to_string();
        let members = |doc: &Document| -> Vec<u64> {
            doc.state()
                .objects
                .iter()
                .filter(|o| o.user_text.get(LEGEND_SKETCH_KEY) == Some(&key))
                .map(|o| o.id)
                .collect()
        };
        let before = members(&doc).len();
        assert!(before > 0, "the first refresh lays the legend out");
        doc.add_opo(OpoObject::new("door-single-swing"));
        doc.refresh_legends();
        assert!(members(&doc).len() > before, "a new type adds its row");
        let placed = doc.state().objects.iter().find(|o| o.id == anchor).expect("the anchor");
        assert!(matches!(&placed.shape, Shape::Annotation(Annotation::Text(t)) if t.origin == [500.0, 700.0, 0.0]));
        assert!(members(&doc)
            .iter()
            .all(|id| doc.state().objects.iter().any(|o| o.id == *id && o.group.is_some())));
    }
}

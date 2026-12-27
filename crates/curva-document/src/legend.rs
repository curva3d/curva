//! The types a legend lists: each OPO type and name in use among the objects of the model, or among
//! those of one sheet's views, with the objects that have it. A type's name is the name the schedules
//! show for an object; an object with no name has the empty name.

use crate::opo::OpoObject;
use crate::schedule::{NUMBER_KEY, main_sizes, prefix_of, schedule_of_type};
use curva_kernel::Curve;
use crate::{Document, Shape};
use std::collections::BTreeMap;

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

/// The sketch's wall piece, in millimetres: a metre long, with the type's thickness across, or 200 mm
/// when the type has no layers to give one.
const SKETCH_WALL_LENGTH_MM: f64 = 1000.0;
const SKETCH_WALL_THICKNESS_MM: f64 = 200.0;
/// The door and window sketches' sizes when neither the type nor the object gives one: 900 by 2100,
/// and 1200 by 1200 (mm).
const SKETCH_DOOR_MM: [f64; 2] = [900.0, 2100.0];
const SKETCH_WINDOW_MM: [f64; 2] = [1200.0, 1200.0];

/// A size of a row as its schedule cell gives it, in millimetres, or the default when the cell is
/// empty; in the model's units, by `per_unit` millimetres to one unit.
fn size_of(row: &LegendRow, key: &str, default: f64, per_unit: f64) -> f64 {
    let mm = row
        .sizes
        .iter()
        .find(|(name, _)| *name == key)
        .and_then(|(_, cell)| cell.parse::<f64>().ok())
        .unwrap_or(default);
    mm / per_unit
}

/// A closed rectangle with its lower corner at (`x`, `y`), `width` along x and `height` up y.
fn rectangle_at(x: f64, y: f64, width: f64, height: f64) -> Option<Curve> {
    Curve::polyline(
        vec![
            [x, y, 0.0],
            [x + width, y, 0.0],
            [x + width, y + height, 0.0],
            [x, y + height, 0.0],
        ],
        true,
    )
    .ok()
}

/// The sketch of a legend row in the model's units, with the material of each piece (empty for a
/// piece with none). A wall is a piece of its type in plan: one rectangle a metre long for each layer,
/// from outside to inside, stacked up y; a wall with no layers is one piece of its thickness. A door
/// is its elevation with a line down its middle for the leaf; a window its elevation with a line across
/// its middle. The materials are for the caller to give each piece its hatch.
#[must_use]
pub fn sketch_layers(row: &LegendRow, per_unit: f64) -> Vec<(Curve, String)> {
    if row.opo_type == "IfcWall" {
        let length = SKETCH_WALL_LENGTH_MM / per_unit;
        if row.layers.is_empty() {
            let thickness = size_of(row, "thickness", SKETCH_WALL_THICKNESS_MM, per_unit);
            return rectangle_at(0.0, 0.0, length, thickness)
                .map(|curve| (curve, String::new()))
                .into_iter()
                .collect();
        }
        let mut y = 0.0;
        let mut pieces = Vec::new();
        for (mm, material) in &row.layers {
            let thickness = mm / per_unit;
            if let Some(curve) = rectangle_at(0.0, y, length, thickness) {
                pieces.push((curve, material.clone()));
            }
            y += thickness;
        }
        return pieces;
    }
    sketch(row, per_unit)
        .into_iter()
        .map(|curve| (curve, String::new()))
        .collect()
}

/// The sketch's curves alone, as `sketch_layers` draws them.
#[must_use]
pub fn sketch(row: &LegendRow, per_unit: f64) -> Vec<Curve> {
    if row.opo_type == "IfcWall" {
        return sketch_layers(row, per_unit)
            .into_iter()
            .map(|(curve, _)| curve)
            .collect();
    }
    let (default, is_door) = match schedule_of_type(&row.opo_type) {
        Some("doors") => (SKETCH_DOOR_MM, true),
        Some("windows") => (SKETCH_WINDOW_MM, false),
        _ => return Vec::new(),
    };
    let width = size_of(row, "width", default[0], per_unit);
    let height = size_of(row, "height", default[1], per_unit);
    let mut lines: Vec<Curve> = rectangle_at(0.0, 0.0, width, height).into_iter().collect();
    let divider = if is_door {
        vec![[width / 2.0, 0.0, 0.0], [width / 2.0, height, 0.0]]
    } else {
        vec![[0.0, height / 2.0, 0.0], [width, height / 2.0, 0.0]]
    };
    lines.extend(Curve::polyline(divider, false).ok());
    lines
}

#[cfg(test)]
mod sketch_tests {
    use super::{LegendRow, sketch, sketch_layers};
    use curva_kernel::Point;

    fn row(opo_type: &str, sizes: Vec<(&'static str, String)>) -> LegendRow {
        LegendRow {
            mark: String::new(),
            opo_type: opo_type.to_owned(),
            name: String::new(),
            count: 1,
            sizes,
            layers: Vec::new(),
        }
    }

    #[test]
    fn a_wall_sketch_is_a_metre_piece_of_its_thickness_in_millimetres_and_in_metres() {
        // 1000 mm long; a thickness of 240 mm in a millimetre model, 0.24 m in a metre model.
        let wall = row("IfcWall", vec![("thickness", "240".to_owned())]);
        let mm: Vec<Point> = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 240.0, 0.0], [0.0, 240.0, 0.0]];
        let drawn = sketch(&wall, 1.0);
        assert_eq!(drawn.len(), 1);
        assert!(drawn[0].control_points().is_ok_and(|points| points.starts_with(&mm)));
        let metres: Vec<Point> = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.24, 0.0], [0.0, 0.24, 0.0]];
        let drawn = sketch(&wall, 1000.0);
        assert!(drawn[0].control_points().is_ok_and(|points| points.starts_with(&metres)));
    }

    #[test]
    fn a_layered_wall_is_one_piece_per_layer_from_outside_in_with_its_material() {
        // Plaster 100 mm, then brick 140 mm: stacked up y, 1000 mm long, the plaster first.
        let mut wall = row("IfcWall", Vec::new());
        wall.layers = vec![(100.0, "plaster".to_owned()), (140.0, "brick".to_owned())];
        let pieces = sketch_layers(&wall, 1.0);
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].1, "plaster");
        assert_eq!(pieces[1].1, "brick");
        let brick: Vec<Point> = vec![[0.0, 100.0, 0.0], [1000.0, 100.0, 0.0], [1000.0, 240.0, 0.0], [0.0, 240.0, 0.0]];
        assert!(pieces[1].0.control_points().is_ok_and(|points| points.starts_with(&brick)));
    }

    #[test]
    fn a_door_and_a_window_sketch_are_their_outline_and_a_line() {
        let door = row("door-single-swing", vec![("width", "900".to_owned()), ("height", "2100".to_owned())]);
        assert_eq!(sketch(&door, 1.0).len(), 2);
        let window = row("window-casement", vec![]);
        // With no sizes, the default 1200 by 1200 window: its outline and a line across its middle.
        let drawn = sketch(&window, 1.0);
        assert_eq!(drawn.len(), 2);
        let across: Vec<Point> = vec![[0.0, 600.0, 0.0], [1200.0, 600.0, 0.0]];
        assert!(drawn[1].control_points().is_ok_and(|points| points.starts_with(&across)));
    }
}

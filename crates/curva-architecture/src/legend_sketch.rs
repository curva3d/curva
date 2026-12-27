//! The legend's sketch of a row (`curva_document::legend`): a wall as one piece per layer in plan, a
//! door or window as its elevation. Each piece is given its material's hatch from the same lookup as
//! the plan (`hatch_defs`), so a legend matches the drawing.

use crate::hatch_defs::materials;
use curva_document::legend::LegendRow;
use curva_document::plan::HatchDef;
use curva_document::schedule::schedule_of_type;
use curva_kernel::Curve;

/// The hatch of a material, as the plan gives it; a material with no definition has no spec.
fn hatch_of(material: &str) -> HatchDef {
    materials()
        .get(material)
        .cloned()
        .unwrap_or_else(|| HatchDef {
            material: material.to_owned(),
            spec: None,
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
pub fn sketch_layers(row: &LegendRow, per_unit: f64) -> Vec<(Curve, HatchDef)> {
    if row.opo_type == "IfcWall" {
        let length = SKETCH_WALL_LENGTH_MM / per_unit;
        if row.layers.is_empty() {
            let thickness = size_of(row, "thickness", SKETCH_WALL_THICKNESS_MM, per_unit);
            return rectangle_at(0.0, 0.0, length, thickness)
                .map(|curve| (curve, hatch_of("")))
                .into_iter()
                .collect();
        }
        let mut y = 0.0;
        let mut pieces = Vec::new();
        for (mm, material) in &row.layers {
            let thickness = mm / per_unit;
            if let Some(curve) = rectangle_at(0.0, y, length, thickness) {
                pieces.push((curve, hatch_of(material)));
            }
            y += thickness;
        }
        return pieces;
    }
    sketch(row, per_unit)
        .into_iter()
        .map(|curve| (curve, hatch_of("")))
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
    use super::{sketch, sketch_layers};
    use curva_document::legend::LegendRow;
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
        assert_eq!(pieces[0].1.material, "plaster");
        assert_eq!(pieces[1].1.material, "brick");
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

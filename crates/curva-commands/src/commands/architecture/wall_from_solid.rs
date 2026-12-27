//! `WallFromSolid` (VisualARQ's "Wall from solid", without a base curve): pick solids, and each
//! straight box among them becomes a wall. The path runs along the longer horizontal side, through
//! the middle of the shorter one, which is the thickness; the wall stands on the box's bottom and is
//! as high as the box. A solid that is not a straight box is left as it is, and the command line
//! says how many.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::walls::{Alignment, WALL_TYPE, WallSettings};
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Point;
use serde_json::{Map, Value, json};

/// The option that takes the solids away once they are walls.
const DELETE_INPUT: &str = "DeleteInput";

/// The recipe.
#[derive(Default)]
pub struct WallFromSolid;

impl Recipe for WallFromSolid {
    const NAME: &'static str = "WallFromSolid";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::toggle(DELETE_INPUT, true)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallfromsolid.solids")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0);
        if picked.is_empty() {
            return Ok(Made::default());
        }
        // OPO and the building model work in millimetres; the model may not.
        let unit = cx.doc.state().unit.millimetres();
        let level = cx.doc.state().levels.current().map(|level| OnLevel {
            id: level.id,
            reaches_above: false,
        });
        let mut add = Vec::new();
        let mut used = Vec::new();
        for &id in picked {
            let corners = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.body())
                .and_then(|body| body.corner_points().ok());
            let Some(boxed) = corners.and_then(|c| box_wall(&c)) else {
                continue;
            };
            // The wall keeps its own layer, of the box's thickness, so it does not depend on a
            // wall type of that thickness being there. The thickness is in metres, as a type keeps it.
            let mut values: Map<String, Value> = Map::new();
            values.insert(
                "layers".into(),
                json!([{
                    "thickness": boxed.thickness * unit / 1000.0,
                    "function": "structure",
                    "core": true,
                }]),
            );
            values.extend(
                WallSettings {
                    height: boxed.height * unit,
                    alignment: Alignment::default(),
                    flip: false,
                }
                .values(),
            );
            values.insert("base_offset".into(), json!(0.0));
            let mut wall = OpoObject::new(WALL_TYPE).with_input(PATH, boxed.path.to_vec());
            wall.values = values;
            wall.level = level;
            add.push(Shape::Opo(wall));
            used.push(id);
        }
        if add.is_empty() {
            return Err(Message::new("error.wallfromsolid.notbox"));
        }
        let skipped = picked.len() - used.len();
        let message = (skipped > 0)
            .then(|| Message::with("done.wallfromsolid.skipped", vec![skipped.to_string()]));
        let remove = if cx.toggle(DELETE_INPUT) {
            used
        } else {
            Vec::new()
        };
        Ok(Made {
            add,
            remove,
            message,
            ..Made::default()
        })
    }
}

/// A box's wall, in the model's unit: its path, its thickness and its height.
#[derive(Debug, PartialEq)]
struct BoxWall {
    path: [Point; 2],
    thickness: f64,
    height: f64,
}

/// The wall a solid makes, when it is a straight box: eight corners, four on the bottom and four on
/// the top, each top corner straight above a bottom one. None for any other solid, a tilted box
/// included.
fn box_wall(corners: &[Point]) -> Option<BoxWall> {
    if corners.len() != 8 {
        return None;
    }
    let low = corners.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let high = corners
        .iter()
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    let height = high - low;
    let scale = corners
        .iter()
        .flatten()
        .fold(1.0_f64, |m, v| m.max(v.abs()));
    let tol = 1e-6 * scale;
    if height <= tol {
        return None;
    }
    let bottom: Vec<Point> = corners
        .iter()
        .copied()
        .filter(|p| (p[2] - low).abs() <= tol)
        .collect();
    let top: Vec<Point> = corners
        .iter()
        .copied()
        .filter(|p| (p[2] - high).abs() <= tol)
        .collect();
    if bottom.len() != 4 || top.len() != 4 {
        return None;
    }
    let plan = |a: &Point, b: &Point| (a[0] - b[0]).hypot(a[1] - b[1]);
    // Every top corner stands straight above a bottom one: a tilted box fails here.
    if !top.iter().all(|t| bottom.iter().any(|b| plan(t, b) <= tol)) {
        return None;
    }
    // The bottom is a rectangle: from its first corner, two sides at a right angle, and the far
    // corner is their sum.
    let p0 = bottom[0];
    let mut others = bottom[1..].to_vec();
    others.sort_by(|a, b| plan(a, &p0).total_cmp(&plan(b, &p0)));
    let (a, b, far) = (others[0], others[1], others[2]);
    let u = [a[0] - p0[0], a[1] - p0[1]];
    let v = [b[0] - p0[0], b[1] - p0[1]];
    let (len_u, len_v) = (plan(&a, &p0), plan(&b, &p0));
    if len_u <= tol || len_v <= tol || (u[0] * v[0] + u[1] * v[1]).abs() > 1e-6 * len_u * len_v {
        return None;
    }
    let opposite = [a[0] + b[0] - p0[0], a[1] + b[1] - p0[1], low];
    if plan(&far, &opposite) > tol {
        return None;
    }
    // The wall runs along the longer side, through the middle of the shorter one.
    let (long, short, thickness) = if len_u >= len_v {
        (u, v, len_v)
    } else {
        (v, u, len_u)
    };
    let start = [p0[0] + short[0] / 2.0, p0[1] + short[1] / 2.0, low];
    let end = [start[0] + long[0], start[1] + long[1], low];
    Some(BoxWall {
        path: [start, end],
        thickness,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// The eight corners of a box `length` by `width` by `height`, turned by `angle` in plan.
    fn corners(length: f64, width: f64, height: f64, angle: f64) -> Vec<Point> {
        let (s, c) = angle.sin_cos();
        let mut out = Vec::new();
        for z in [0.0, height] {
            for (x, y) in [(0.0, 0.0), (length, 0.0), (length, width), (0.0, width)] {
                out.push([x * c - y * s, x * s + y * c, z]);
            }
        }
        out
    }

    #[test]
    fn a_straight_box_gives_its_path_along_the_long_side_through_the_middle() {
        let wall = box_wall(&corners(4000.0, 240.0, 3000.0, 0.0)).expect("a box");
        assert!(close(wall.path[0][0], 0.0) && close(wall.path[0][1], 120.0));
        assert!(close(wall.path[1][0], 4000.0) && close(wall.path[1][1], 120.0));
        assert!(close(wall.thickness, 240.0));
        assert!(close(wall.height, 3000.0));
        assert!(close(wall.path[0][2], 0.0));
    }

    #[test]
    fn a_turned_box_gives_the_same_wall_turned() {
        let wall = box_wall(&corners(4000.0, 240.0, 3000.0, std::f64::consts::FRAC_PI_2))
            .expect("a turned box");
        let [a, b] = wall.path;
        assert!(close((b[0] - a[0]).hypot(b[1] - a[1]), 4000.0));
        assert!(close(wall.thickness, 240.0));
    }

    #[test]
    fn a_tilted_box_is_refused() {
        let mut tilted = corners(4000.0, 240.0, 3000.0, 0.0);
        for corner in tilted.iter_mut().skip(4) {
            corner[0] += 500.0;
        }
        assert_eq!(box_wall(&tilted), None);
    }

    #[test]
    fn a_solid_that_is_not_eight_corners_is_refused() {
        let all = corners(4000.0, 240.0, 3000.0, 0.0);
        assert_eq!(box_wall(&all[..7]), None);
    }

    /// Volume of a wall's built solids, in mm³.
    fn built_volume(doc: &curva_document::Document, wall: u64) -> f64 {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == wall)
            .and_then(|o| o.shape.as_instance())
            .map(|i| {
                doc.instance_shapes(&i)
                    .iter()
                    .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
                    .sum()
            })
            .unwrap_or(0.0)
    }

    /// A box 4 m long, 0.3 m thick and 3 m high, made in a metre model and picked: it becomes a
    /// wall of the same volume, thickness and height, and one undo brings the box back.
    #[test]
    fn a_box_in_a_metre_model_becomes_a_wall_and_one_undo_brings_it_back() {
        let mut doc = curva_document::Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        crate::commands::run(&mut doc, &["box", "0,0", "4,0.3", "3"]);
        let solid = doc.state().objects[0].id;
        doc.select(&[solid]);
        crate::commands::run(&mut doc, &["wallfromsolid"]);
        let walls: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|o| {
                doc.opo_object(o.id)
                    .is_some_and(|w| w.opo_type == WALL_TYPE)
            })
            .map(|o| o.id)
            .collect();
        assert_eq!(walls.len(), 1, "the box should become one wall");
        let wall = walls[0];
        // The model is in metres: the box is 4 m x 0.3 m x 3 m, and the wall is built in metres.
        let expected = 4.0 * 0.3 * 3.0;
        let volume = built_volume(&doc, wall);
        assert!(
            (volume - expected).abs() <= expected * 1e-6,
            "wall volume {volume} m³, box volume {expected} m³"
        );
        let object = doc.opo_object(wall).expect("the wall");
        let thickness = object.values["layers"][0]["thickness"]
            .as_f64()
            .expect("a thickness");
        assert!((thickness - 0.3).abs() < 1e-9, "thickness {thickness} m");
        let height = WallSettings::from_values(&object.values).height;
        assert!((height - 3000.0).abs() < 1e-6, "height {height} mm");
        assert!(doc.undo(), "the command should be one undo step");
        assert!(
            doc.state().objects.iter().all(|o| o.id != wall),
            "the wall is still there after undo"
        );
        let box_back = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == solid)
            .and_then(|o| o.shape.body())
            .map(|b| b.volume().unwrap());
        let box_back = box_back.expect("the box is back after undo");
        assert!(
            (box_back - expected).abs() <= expected * 1e-6,
            "box volume {box_back}"
        );
    }
}

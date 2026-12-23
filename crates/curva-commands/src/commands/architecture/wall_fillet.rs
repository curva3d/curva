//! `WallFillet`: pick two straight walls that do not meet, and each is trimmed or extended to where
//! their lines cross. Of the two parts a wall has on either side of that point, the longer one stays,
//! so a wall that reaches past the crossing is trimmed and one that stops short is extended. Parallel
//! walls never cross, so they are refused. The two walls change in one undo step.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::walls::WALL_TYPE;
use curva_document::opo::PATH;
use curva_kernel::Point;

/// The recipe.
#[derive(Default)]
pub struct WallFillet;

impl Recipe for WallFillet {
    const NAME: &'static str = "wallfillet";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallfillet.walls").at_least(2)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let chosen = objects(cx, 0);
        if chosen.len() < 2 {
            return Ok(Made::default());
        }
        if chosen.len() > 2 {
            return Err(Message::new("error.wallfillet.two"));
        }
        let (x, y) = (chosen[0], chosen[1]);
        let (Some(ox), Some(oy)) = (cx.doc.opo_object(x), cx.doc.opo_object(y)) else {
            return Err(Message::new("error.wallfillet.not_wall"));
        };
        if ox.opo_type != WALL_TYPE || oy.opo_type != WALL_TYPE {
            return Err(Message::new("error.wallfillet.not_wall"));
        }
        let (Some(px), Some(py)) = (ox.inputs.get(PATH), oy.inputs.get(PATH)) else {
            return Err(Message::new("error.wallfillet.not_wall"));
        };
        let (Ok(a), Ok(b)) = (
            <[Point; 2]>::try_from(px.as_slice()),
            <[Point; 2]>::try_from(py.as_slice()),
        ) else {
            return Err(Message::new("error.wallfillet.straight"));
        };
        let (new_a, new_b) = fillet(a, b).map_err(Message::new)?;
        Ok(Made {
            edits: vec![Edit::WallPath(x, new_a), Edit::WallPath(y, new_b)],
            message: Some(Message::new("done.wallfillet")),
            ..Made::default()
        })
    }
}

/// Where the lines through two straight walls cross, in plan, at the height of the first wall's
/// start. None when the walls are parallel.
fn crossing(a: [Point; 2], b: [Point; 2]) -> Option<Point> {
    let d1 = [a[1][0] - a[0][0], a[1][1] - a[0][1]];
    let d2 = [b[1][0] - b[0][0], b[1][1] - b[0][1]];
    let denom = d1[0] * d2[1] - d1[1] * d2[0];
    let scale = (d1[0].hypot(d1[1]) * d2[0].hypot(d2[1])).max(f64::EPSILON);
    if denom.abs() <= 1e-9 * scale {
        return None;
    }
    let w = [b[0][0] - a[0][0], b[0][1] - a[0][1]];
    let t = (w[0] * d2[1] - w[1] * d2[0]) / denom;
    Some([a[0][0] + t * d1[0], a[0][1] + t * d1[1], a[0][2]])
}

/// The path of one wall trimmed or extended to `at`: the longer of its two parts stays, so the new
/// path runs from the far end to the crossing, in the wall's own direction.
fn trimmed(path: [Point; 2], at: Point) -> [Point; 2] {
    let dist = |p: Point| (p[0] - at[0]).hypot(p[1] - at[1]);
    let (near_start, near_end) = (dist(path[0]), dist(path[1]));
    if near_start >= near_end {
        // The start is the far end: keep it, and the crossing takes the end's place.
        [path[0], at]
    } else {
        [at, path[1]]
    }
}

/// The two new paths of two walls that meet at the point where their lines cross. The reason for a
/// refusal is a message key.
fn fillet(a: [Point; 2], b: [Point; 2]) -> Result<([Point; 2], [Point; 2]), &'static str> {
    let at = crossing(a, b).ok_or("error.wallfillet.parallel")?;
    let (a_new, b_new) = (trimmed(a, at), trimmed(b, at));
    if a_new[0] == a_new[1] || b_new[0] == b_new[1] {
        return Err("error.wallfillet.short");
    }
    Ok((a_new, b_new))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn a_wall_short_of_the_other_is_extended_to_the_crossing() {
        // A stops at x = 4; B is the line x = 5. They cross at (5, 0): A reaches it.
        let a = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let b = [[5.0, -2.0, 0.0], [5.0, 2.0, 0.0]];
        let (a_new, _) = fillet(a, b).expect("they cross");
        assert!(close(a_new[1], [5.0, 0.0, 0.0]), "{:?}", a_new[1]);
        assert!(close(a_new[0], [0.0, 0.0, 0.0]));
    }

    #[test]
    fn a_wall_past_the_crossing_is_trimmed_and_the_longer_part_stays() {
        // A runs from x = -3 to x = 8, past the line x = 5 at its middle: the longer part, from -3
        // to 5, stays.
        let a = [[-3.0, 0.0, 0.0], [8.0, 0.0, 0.0]];
        let b = [[5.0, -2.0, 0.0], [5.0, 2.0, 0.0]];
        let (a_new, _) = fillet(a, b).expect("they cross");
        assert!(close(a_new[0], [-3.0, 0.0, 0.0]));
        assert!(close(a_new[1], [5.0, 0.0, 0.0]), "{:?}", a_new[1]);
    }

    #[test]
    fn parallel_walls_are_refused_in_plain_words() {
        let a = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let b = [[0.0, 1.0, 0.0], [4.0, 1.0, 0.0]];
        assert_eq!(fillet(a, b), Err("error.wallfillet.parallel"));
    }

    #[test]
    fn metre_coordinates_cross_at_the_same_point() {
        // The same walls in a metre model: the crossing is computed in the document's own units.
        let a = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let b = [[5.0, -2.0, 0.0], [5.0, 2.0, 0.0]];
        let (a_new, _) = fillet(a, b).expect("they cross");
        assert!((a_new[1][0] - 5.0).abs() < 1e-9);
    }
}

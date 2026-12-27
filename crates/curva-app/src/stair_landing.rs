//! A stair's landing moved along the flight that arrives at it (item three of `check/stair-edit`). The landing slides
//! along that flight; the flights after it move with it, so their directions, and the stair's kind, stay as they were.
//! A flight that would be shorter than one tread is refused, and the stair keeps its landing.

use curva_architecture::stairs::{self, PATH};
use curva_commands::Message;
use curva_document::Document;
use curva_kernel::Point;

/// The shortest a flight may be left, in millimetres: one tread of the stair's default going.
pub(crate) const MIN_FLIGHT_MM: f64 = 250.0;

/// The points of a stair that are landings: the ones the flights meet at. A straight stair and a spiral have none.
pub(crate) fn landing_indices(opo_type: &str, path: &[Point]) -> Vec<usize> {
    if opo_type == stairs::STRAIGHT || opo_type == stairs::SPIRAL {
        return Vec::new();
    }
    (1..path.len().saturating_sub(1)).collect()
}

/// The path with the landing at `index` moved along the flight that arrives at it, as far as the pointer's projection
/// on that flight. The points after the landing move by the same amount. `None` when the flight would be shorter than
/// `min_len`, or when the flight has no length to slide along.
pub(crate) fn move_landing(path: &[Point], index: usize, to: Point, min_len: f64) -> Option<Vec<Point>> {
    if index == 0 || index >= path.len() {
        return None;
    }
    let (a, b) = (path[index - 1], path[index]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if len < 1e-9 {
        return None;
    }
    let along = ((to[0] - b[0]) * dx + (to[1] - b[1]) * dy) / len;
    if len + along < min_len {
        return None;
    }
    let delta = [dx / len * along, dy / len * along];
    Some(
        path.iter()
            .enumerate()
            .map(|(i, p)| {
                if i >= index {
                    [p[0] + delta[0], p[1] + delta[1], p[2]]
                } else {
                    *p
                }
            })
            .collect(),
    )
}

/// Moves a stair's landing along its arriving flight, as one undo step. `Ok(false)` when `id` is not a stair or
/// `index` is not one of its landings. `Err` when the flight would be too short, or the stair could not be built with
/// its new path, and the stair stays as it was.
pub(crate) fn move_landing_in_doc(
    doc: &mut Document,
    id: u64,
    index: usize,
    to: Point,
) -> Result<bool, Message> {
    let Some(stair) = doc
        .opo_object(id)
        .filter(|o| stairs::is_stair(&o.opo_type))
    else {
        return Ok(false);
    };
    let Some(path) = stair.inputs.get(PATH).cloned() else {
        return Ok(false);
    };
    if !landing_indices(&stair.opo_type, &path).contains(&index) {
        return Ok(false);
    }
    let unit = doc.state().unit.millimetres();
    let refusal = || Message::with("warn.stair.landing", vec![format!("{MIN_FLIGHT_MM:.0}")]);
    let new_path = move_landing(&path, index, to, MIN_FLIGHT_MM / unit).ok_or_else(refusal)?;
    stairs::solids(&stair.opo_type, &new_path, &stair.values, unit).map_err(|_| refusal())?;
    doc.edit_opo(id, |stair| {
        stair.inputs.insert(PATH.to_owned(), new_path);
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An L-shaped stair in millimetres: 3 m along x to its landing, then 3 m along y.
    fn l_path() -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]]
    }

    #[test]
    fn an_l_stairs_landing_is_its_corner_and_a_straight_stair_has_none() {
        assert_eq!(landing_indices(stairs::L_SHAPED, &l_path()), vec![1]);
        assert!(landing_indices(stairs::STRAIGHT, &[[0.0; 3], [4000.0, 0.0, 0.0]]).is_empty());
    }

    #[test]
    fn in_millimetres_the_landing_slides_along_its_flight_and_the_flight_after_moves_with_it() {
        // The pointer is at (2000, 400): its projection on the first flight is x = 2000. The landing goes to
        // (2000, 0), the flight after it moves 1000 mm back, and stays along y.
        let moved = move_landing(&l_path(), 1, [2000.0, 400.0, 0.0], 250.0).expect("a landing");
        assert_eq!(moved[1], [2000.0, 0.0, 0.0]);
        assert_eq!(moved[2], [2000.0, 3000.0, 0.0]);
        assert_eq!(moved[0], [0.0, 0.0, 0.0]);
    }

    #[test]
    fn in_metres_the_same_slide_gives_the_same_stair() {
        let path = vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 3.0, 0.0]];
        let moved = move_landing(&path, 1, [2.0, 0.4, 0.0], 0.25).expect("a landing");
        assert!((moved[1][0] - 2.0).abs() < 1e-9 && moved[1][1].abs() < 1e-9);
        assert!((moved[2][0] - 2.0).abs() < 1e-9 && (moved[2][1] - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_flight_shorter_than_one_tread_is_refused_in_both_units() {
        // 100 mm: under the 250 mm tread, so the slide is refused.
        assert!(move_landing(&l_path(), 1, [100.0, 0.0, 0.0], 250.0).is_none());
        let metres = vec![[0.0, 0.0, 0.0], [3.0, 0.0, 0.0], [3.0, 3.0, 0.0]];
        assert!(move_landing(&metres, 1, [0.1, 0.0, 0.0], 0.25).is_none());
    }

    #[test]
    fn the_landing_must_be_one_of_the_stairs_landings() {
        assert!(move_landing(&l_path(), 0, [1000.0, 0.0, 0.0], 250.0).is_none());
        assert!(move_landing(&l_path(), 3, [1000.0, 0.0, 0.0], 250.0).is_none());
    }
}

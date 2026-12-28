//! A wall's length, gross area and net area, worked out in one place so that the schedules and
//! Properties show the same numbers.

use crate::Document;
use crate::opo::OpoObject;
use curva_kernel::Point;

/// A wall's length in metres, and its gross and net areas in square metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallFigures {
    /// The length of its path, in metres.
    pub length_m: f64,
    /// Its length times its height, in square metres.
    pub gross_m2: f64,
    /// Its gross area less the openings in it, in square metres, never below zero.
    pub net_m2: f64,
}

/// The length of a path in the document's units: the sum of its segments.
#[must_use]
pub fn path_length_units(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
        .sum()
}

/// A wall's length, gross area and net area. `height_m` is the wall's height in metres,
/// `openings_m2` the area of the openings in it, and `millimetres` the document's unit in
/// millimetres.
#[must_use]
pub fn wall_figures(
    path: &[Point],
    height_m: f64,
    millimetres: f64,
    openings_m2: f64,
) -> WallFigures {
    let length_m = path_length_units(path) * millimetres / 1000.0;
    let gross_m2 = length_m * height_m;
    WallFigures {
        length_m,
        gross_m2,
        net_m2: (gross_m2 - openings_m2).max(0.0),
    }
}

/// The first of an object's numbers that is set, under any of `names`.
fn number_of(opo: &OpoObject, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| opo.values.get(*name)?.as_f64())
}

/// An opening's area in square metres, from its width and height in metres, when both are given.
#[must_use]
pub fn opening_area_m2(opening: &OpoObject) -> Option<f64> {
    let width = number_of(opening, &["nominal_width", "width"])?;
    let height = number_of(opening, &["nominal_height", "height"])?;
    Some(width * height)
}

/// The area in square metres of the openings a wall hosts that have both sizes given: what its net
/// area takes away.
#[must_use]
pub fn openings_area_m2(doc: &Document, wall: u64) -> f64 {
    doc.hosted_by(wall)
        .into_iter()
        .filter_map(|id| doc.opo_object(id))
        .filter_map(opening_area_m2)
        .sum()
}

#[cfg(test)]
mod tests {
    use super::wall_figures;

    #[test]
    fn a_metre_wall_of_four_metres_three_high_with_two_square_metres_of_openings() {
        let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
        let figures = wall_figures(&path, 3.0, 1.0, 2.0);
        assert!((figures.length_m - 4.0).abs() < 1e-9);
        assert!((figures.gross_m2 - 12.0).abs() < 1e-9);
        assert!((figures.net_m2 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_wall_of_four_metres_in_a_metre_model_is_four_metres_long() {
        let path = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let figures = wall_figures(&path, 3.0, 1000.0, 2.0);
        assert!(
            (figures.length_m - 4.0).abs() < 1e-9,
            "{}",
            figures.length_m
        );
        assert!((figures.gross_m2 - 12.0).abs() < 1e-9);
    }
}

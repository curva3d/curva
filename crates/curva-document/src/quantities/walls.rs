//! A wall's length, gross area and net area, worked out in one place so that the schedules and
//! Properties show the same numbers.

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

#[cfg(test)]
mod tests {
    use super::wall_figures;

    #[test]
    fn a_wall_of_four_metres_three_high_with_two_square_metres_of_openings_in_a_millimetre_model() {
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

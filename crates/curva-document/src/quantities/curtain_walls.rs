//! A curtain wall's length, area and panel count, worked out in one place so that the schedules
//! and Properties show the same numbers. The length and area follow a wall's, and the panels are
//! its bays across times its rows down, as the settings give them.

use curva_kernel::Point;

use super::walls::path_length_units;

/// A curtain wall's length in metres, its area in square metres, and its panel count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurtainFigures {
    /// The length of its path, in metres.
    pub length_m: f64,
    /// Its length times its built height, in square metres.
    pub area_m2: f64,
    /// Its bays across times its rows down.
    pub panels: f64,
}

/// A curtain wall's figures. `height_m` is its built height in metres, `millimetres` the
/// document's unit in millimetres, and `columns` and `rows` the bays across and the rows down.
#[must_use]
pub fn curtain_figures(
    path: &[Point],
    height_m: f64,
    millimetres: f64,
    columns: f64,
    rows: f64,
) -> CurtainFigures {
    let length_m = path_length_units(path) * millimetres / 1000.0;
    CurtainFigures {
        length_m,
        area_m2: length_m * height_m,
        panels: columns * rows,
    }
}

#[cfg(test)]
mod tests {
    use super::curtain_figures;

    #[test]
    fn a_curtain_wall_of_six_metres_three_high_with_four_by_three_panels() {
        let path = [[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]];
        let figures = curtain_figures(&path, 3.0, 1.0, 4.0, 3.0);
        assert!((figures.length_m - 6.0).abs() < 1e-9);
        assert!((figures.area_m2 - 18.0).abs() < 1e-9);
        assert!((figures.panels - 12.0).abs() < 1e-9);
    }
}

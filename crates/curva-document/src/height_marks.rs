//! Height marks (spec `visualarq-documentation.md`, height marks): the number a plan or section
//! shows at a point, as metres with a sign, relative to the ground floor unless it is absolute.
//! This module holds the numbers; the mark itself is drawn with them.

/// The true minus sign (U+2212), which a height mark writes for a value below zero.
pub const MINUS: char = '\u{2212}';

/// A height in metres relative to the ground floor: `height - ground`, or `height` itself for an
/// absolute mark.
#[must_use]
pub fn relative_to(ground: f64, height: f64, absolute: bool) -> f64 {
    if absolute { height } else { height - ground }
}

/// A height in metres, shown with `decimals` decimals and a sign: `±0.00` for zero (or a value
/// that rounds to it), `+3.00` above it, and `−0.45` below it with the true minus.
#[must_use]
pub fn words(metres: f64, decimals: usize) -> String {
    let factor = 10f64.powi(i32::try_from(decimals).unwrap_or(i32::MAX));
    let rounded = (metres * factor).round() / factor;
    if rounded == 0.0 {
        return format!("±{:.*}", decimals, 0.0);
    }
    let sign = if rounded > 0.0 { '+' } else { MINUS };
    format!("{sign}{:.*}", decimals, rounded.abs())
}

#[cfg(test)]
mod tests {
    use super::{MINUS, relative_to, words};

    #[test]
    fn zero_is_plus_or_minus_and_the_sign_follows_the_height() {
        assert_eq!(words(0.0, 2), "±0.00");
        assert_eq!(words(3.0, 2), "+3.00");
        assert_eq!(words(-0.45, 2), format!("{MINUS}0.45"));
        // A value that rounds to zero at two decimals reads as zero, not as a minus.
        assert_eq!(words(-0.004, 2), "±0.00");
    }

    #[test]
    fn a_millimetre_model_and_a_metre_model_read_the_same() {
        // 3000 mm in a millimetre model, and 3 in a metre model, are both 3 m.
        let millimetres = 3000.0 * 1.0 / 1000.0;
        let metres_model = 3.0 * 1000.0 / 1000.0;
        assert_eq!(words(millimetres, 2), "+3.00");
        assert_eq!(words(metres_model, 2), "+3.00");
        // Below zero: -450 mm in millimetres, -0.45 in metres.
        assert_eq!(words(-450.0 / 1000.0, 2), format!("{MINUS}0.45"));
    }

    #[test]
    fn relative_marks_subtract_the_ground_and_absolute_ones_do_not() {
        assert_eq!(relative_to(1.0, 4.0, false), 3.0);
        assert_eq!(relative_to(1.0, 4.0, true), 4.0);
        assert_eq!(words(relative_to(1.0, 0.55, false), 2), format!("{MINUS}0.45"));
    }

    #[test]
    fn more_decimals_are_shown() {
        assert_eq!(words(3.0, 0), "+3");
        assert_eq!(words(3.125, 3), "+3.125");
    }
}

//! Print margins: the part of a sheet of paper left printable once a margin is kept clear on each
//! edge. The margin is in paper millimetres and is the same on all four sides.

/// The printable size, in millimetres, of `paper` with `margin` kept clear on each side. The
/// width loses the margin twice (left and right) and so does the height (top and bottom).
///
/// Worked by hand: A4 is 210 by 297 mm. At a 10 mm margin the printable width is
/// 210 - 2 × 10 = 190 mm and the printable height is 297 - 2 × 10 = 277 mm, so the printable area
/// is 190 by 277 mm. A margin too large for the paper leaves nothing (0 on that side), never a
/// negative size.
#[must_use]
pub fn printable_area(paper: [f64; 2], margin: f64) -> [f64; 2] {
    [
        (paper[0] - 2.0 * margin).max(0.0),
        (paper[1] - 2.0 * margin).max(0.0),
    ]
}

/// Where the printable area starts on the paper, measured from the paper's lower-left corner: the
/// margin along both axes, so content drawn from the printable area's corner sits inside the
/// margin.
#[must_use]
pub fn printable_origin(margin: f64) -> [f64; 2] {
    [margin, margin]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_margin_takes_off_each_side_of_a_sheet() {
        // A4 at 10 mm: 190 by 277 mm, as worked in the comment on `printable_area`.
        assert_eq!(printable_area([210.0, 297.0], 10.0), [190.0, 277.0]);
        // No margin leaves the whole sheet.
        assert_eq!(printable_area([210.0, 297.0], 0.0), [210.0, 297.0]);
        assert_eq!(printable_origin(10.0), [10.0, 10.0]);
    }

    #[test]
    fn a_margin_too_large_for_the_paper_leaves_nothing_not_a_negative_size() {
        assert_eq!(printable_area([210.0, 297.0], 120.0), [0.0, 57.0]);
    }
}

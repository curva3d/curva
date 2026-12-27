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

    /// A page of `size` with one line from its corner to the opposite one.
    fn diagonal(size: [f64; 2]) -> curva_document::drawing::Page {
        use curva_document::drawing::{Mark, Page};
        Page {
            name: "Sheet".to_owned(),
            size,
            marks: vec![Mark::Line {
                points: vec![[0.0, 0.0], size],
                closed: false,
                colour: [0.0; 3],
                width: 0.1,
                dashes: Vec::new(),
                source: None,
                arc: None,
            }],
        }
    }

    fn line_ends(page: &curva_document::drawing::Page) -> [[f64; 2]; 2] {
        match &page.marks[0] {
            curva_document::drawing::Mark::Line { points, .. } => [points[0], points[1]],
            _ => unreachable!(),
        }
    }

    #[test]
    fn as_large_as_fits_uses_the_printable_area_of_a_margined_paper() {
        // A landscape 420 by 297 page on A4 at 10 mm: the printable area is 277 by 190 mm, so the
        // page is drawn at 190 / 297, the height's fit, and centred in the 297 by 210 paper.
        let page = diagonal([420.0, 297.0]);
        let fitted = crate::print::fit_within(&page, [210.0, 297.0], 10.0, true);
        assert_eq!(fitted.size, [297.0, 210.0]);
        let k = 190.0 / 297.0;
        let left = (277.0 - 420.0 * k) / 2.0 + 10.0;
        let [start, end] = line_ends(&fitted);
        assert!((start[0] - left).abs() < 1e-9 && (start[1] - 10.0).abs() < 1e-9);
        assert!((end[0] - (left + 420.0 * k)).abs() < 1e-9 && (end[1] - 200.0).abs() < 1e-9);
    }

    #[test]
    fn a_fixed_scale_sheet_that_is_too_big_for_the_printable_area_does_not_fit() {
        // 1:50 of a 9 by 6 m sheet is 900 by 600 mm: too big for A4 at 10 mm (190 by 277 mm).
        assert!(!crate::print::fits_within(
            [900.0, 600.0],
            [210.0, 297.0],
            10.0
        ));
        // A sheet of exactly the printable area fits, in either orientation.
        assert!(crate::print::fits_within(
            [190.0, 277.0],
            [210.0, 297.0],
            10.0
        ));
        assert!(crate::print::fits_within(
            [277.0, 190.0],
            [210.0, 297.0],
            10.0
        ));
    }

    #[test]
    fn a_fixed_scale_page_keeps_its_size_and_is_centred_on_the_paper() {
        let page = diagonal([100.0, 50.0]);
        let placed = crate::print::place_at_size(&page, [210.0, 297.0]);
        assert_eq!(placed.size, [297.0, 210.0]);
        let [start, end] = line_ends(&placed);
        assert_eq!(start, [98.5, 80.0]);
        assert_eq!(end, [198.5, 130.0]);
    }
}

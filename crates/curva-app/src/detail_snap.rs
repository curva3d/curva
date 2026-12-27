//! Snapping a detail's frame on its sheet: its edges and centre snap to the sheet's margins and to
//! the edges and centres of the other details, when one is within reach. Plain functions in paper
//! units; the caller turns the reach from pixels into paper units.

/// A frame on the sheet, as its low and high corners in paper units.
pub(crate) type Frame = [[f64; 2]; 2];

/// The object snaps' reach on screen, in pixels, as the viewport's own snaps (curva-viewport
/// `SNAP_REACH`).
pub(crate) const REACH_PX: f64 = 12.0;

/// The lines on `axis` (0 is across, 1 is up) that a frame can snap to: the sheet's two margin lines
/// on that axis, then the low, centre and high of each other frame.
#[must_use]
pub(crate) fn snap_lines(
    axis: usize,
    margins: [f64; 4],
    size: [f64; 2],
    others: &[Frame],
) -> Vec<f64> {
    let [top, right, bottom, left] = margins;
    let [w, h] = size;
    let mut lines = if axis == 0 {
        vec![left, w - right]
    } else {
        vec![bottom, h - top]
    };
    for frame in others {
        let (low, high) = (frame[0][axis], frame[1][axis]);
        lines.extend([low, (low + high) / 2.0, high]);
    }
    lines
}

/// The nearest line within `reach` of the frame's low, centre or high on one axis, as the correction
/// that moves the frame onto it and the line it lands on. None when no line is in reach.
#[must_use]
pub(crate) fn snap_correction(
    low: f64,
    high: f64,
    lines: &[f64],
    reach: f64,
) -> Option<(f64, f64)> {
    let values = [low, (low + high) / 2.0, high];
    let mut best: Option<(f64, f64)> = None;
    for &line in lines {
        for &value in &values {
            let correction = line - value;
            let nearer = best.map_or(true, |(c, _)| correction.abs() < c.abs());
            if correction.abs() <= reach && nearer {
                best = Some((correction, line));
            }
        }
    }
    best
}

/// The snap of a whole frame on both axes: per axis, the correction and the line, None where no line
/// is in reach. `others` are the frames of the other details on the same sheet.
#[must_use]
pub(crate) fn snap_frame(
    frame: Frame,
    margins: [f64; 4],
    size: [f64; 2],
    others: &[Frame],
    reach: f64,
) -> [Option<(f64, f64)>; 2] {
    [0, 1].map(|axis| {
        let lines = snap_lines(axis, margins, size, others);
        snap_correction(frame[0][axis], frame[1][axis], &lines, reach)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_edge_or_centre_within_reach_snaps_and_nothing_beyond_does() {
        // The low edge is 1.5 from a line at 11.5; the high edge is 10 away from a line at 30.
        assert_eq!(
            snap_correction(10.0, 20.0, &[11.5, 30.0], 2.0),
            Some((1.5, 11.5))
        );
        assert_eq!(snap_correction(10.0, 20.0, &[30.0], 2.0), None);
    }

    #[test]
    fn a_centre_snaps_like_an_edge() {
        // The centre of 10..20 is 15, one from 16.
        assert_eq!(snap_correction(10.0, 20.0, &[16.0], 2.0), Some((1.0, 16.0)));
    }

    #[test]
    fn the_nearer_of_two_lines_wins() {
        assert_eq!(
            snap_correction(10.0, 20.0, &[12.0, 9.5], 3.0),
            Some((-0.5, 9.5))
        );
    }

    #[test]
    fn the_lines_are_the_margins_then_each_other_frames_edges_and_centre() {
        let margins = [10.0, 10.0, 10.0, 20.0];
        let others = [[[30.0, 40.0], [50.0, 60.0]]];
        assert_eq!(
            snap_lines(0, margins, [420.0, 297.0], &others),
            vec![20.0, 400.0, 30.0, 40.0, 50.0]
        );
        assert_eq!(
            snap_lines(1, margins, [420.0, 297.0], &others),
            vec![10.0, 287.0, 40.0, 50.0, 60.0]
        );
    }

    #[test]
    fn a_frame_snaps_to_the_left_margin_and_leaves_the_other_axis_alone() {
        let margins = [10.0, 10.0, 10.0, 20.0];
        let frame = [[21.5, 100.0], [121.5, 150.0]];
        let snapped = snap_frame(frame, margins, [420.0, 297.0], &[], 2.0);
        assert_eq!(snapped[0], Some((-1.5, 20.0)));
        assert_eq!(snapped[1], None);
    }
}

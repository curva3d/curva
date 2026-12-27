//! Snapping a detail's frame on its sheet: its edges and centre snap to the sheet's margins and to
//! the edges and centres of the other details, when one is within reach. Plain functions in paper
//! units; the caller turns the reach from pixels into paper units.

/// A frame on the sheet, as its low and high corners in paper units.
pub(crate) type Frame = [[f64; 2]; 2];

/// A selected detail's frame on its sheet, with what it can snap to: the sheet, its margins, the other frames,
/// the sheet points of the model origin in the other details that show the same view, and the origin's pixel
/// place in this frame's own view.
pub(crate) struct DetailSnap {
    pub(crate) frame: Frame,
    pub(crate) size: [f64; 2],
    pub(crate) sheet: [f64; 2],
    pub(crate) margins: [f64; 4],
    pub(crate) others: Vec<Frame>,
    pub(crate) anchors: Vec<([f64; 2], Vec<usize>)>,
    pub(crate) origin_px: Option<[f64; 2]>,
    pub(crate) reach: f64,
}

impl DetailSnap {
    /// The frame moved by `by` (its X and Y used).
    #[must_use]
    pub(crate) fn moved(&self, by: [f64; 3]) -> Frame {
        let f = self.frame;
        [
            [f[0][0] + by[0], f[0][1] + by[1]],
            [f[1][0] + by[0], f[1][1] + by[1]],
        ]
    }

    /// Each axis's edge or centre snap of the moved frame: the correction and the line it lands on.
    #[must_use]
    pub(crate) fn edge_corrections(&self, moved: Frame) -> [Option<(f64, f64)>; 2] {
        snap_frame(moved, self.margins, self.sheet, &self.others, self.reach)
    }

    /// Where the model's origin lies on the sheet once the frame is at `moved`; NaN when the origin does not
    /// project in this view.
    #[must_use]
    pub(crate) fn origin_in(&self, moved: Frame) -> [f64; 2] {
        match self.origin_px {
            Some(px) => sheet_point(moved, px),
            None => [f64::NAN; 2],
        }
    }
}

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

/// The nearest of `lines` to `value` within `reach`, or None.
#[must_use]
pub(crate) fn nearest_line(value: f64, lines: &[f64], reach: f64) -> Option<f64> {
    lines
        .iter()
        .copied()
        .filter(|line| (line - value).abs() <= reach)
        .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
}

/// A sheet point from where a model point projects in a frame: `pixels` is measured in the frame's own size,
/// from its top left corner, so the sheet's up runs the other way.
#[must_use]
pub(crate) fn sheet_point(frame: Frame, pixels: [f64; 2]) -> [f64; 2] {
    [frame[0][0] + pixels[0], frame[1][1] - pixels[1]]
}

/// The move on one axis that lines `value` up with `target` when it is within `reach`: `target - value`.
#[must_use]
pub(crate) fn lined_up(value: f64, target: f64, reach: f64) -> Option<f64> {
    ((target - value).abs() <= reach).then_some(target - value)
}

/// The factor a stretch takes when the edge it moves snaps: its moved edge lands on the nearest line in reach.
/// Unchanged when the edge is at the origin or no line is in reach.
#[must_use]
pub(crate) fn snap_stretch_factor(
    origin: f64,
    edge: f64,
    factor: f64,
    lines: &[f64],
    reach: f64,
) -> f64 {
    let moved = origin + (edge - origin) * factor;
    match nearest_line(moved, lines, reach) {
        Some(line) if (edge - origin).abs() > 1e-9 => (line - origin) / (edge - origin),
        _ => factor,
    }
}

/// The sheet axes on which the model of two details of one scale lines up. Two views of the same look share both.
/// Top, Bottom, Front and Back all draw the model's X across the sheet, so they share X; Right and Left both draw
/// the model's Y across, so they share Y. Other pairs share nothing here.
#[must_use]
pub(crate) fn shared_axes(
    same_look: bool,
    scale_a: Option<f64>,
    scale_b: Option<f64>,
    projection_a: &str,
    projection_b: &str,
) -> Vec<usize> {
    const ACROSS_X: [&str; 4] = ["Top", "Bottom", "Front", "Back"];
    const ACROSS_Y: [&str; 2] = ["Right", "Left"];
    if scale_a.is_none() || scale_a != scale_b {
        return Vec::new();
    }
    if projection_a == projection_b {
        return if same_look { vec![0, 1] } else { Vec::new() };
    }
    let both = |set: &[&str]| set.contains(&projection_a) && set.contains(&projection_b);
    if both(&ACROSS_X) || both(&ACROSS_Y) {
        vec![0]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretch_edge_snaps_to_the_nearest_line_in_reach_and_keeps_its_factor_otherwise() {
        // The edge moves from 10 to 10.5 with factor 1 from origin 0; a line at 10.5 is in reach.
        assert!((snap_stretch_factor(0.0, 10.0, 1.0, &[10.5], 1.0) - 1.05).abs() < 1e-9);
        assert_eq!(snap_stretch_factor(0.0, 10.0, 1.0, &[30.0], 1.0), 1.0);
        assert_eq!(snap_stretch_factor(0.0, 0.0, 2.0, &[5.0], 1.0), 2.0);
    }

    #[test]
    fn a_line_in_reach_lines_a_value_up_and_one_out_of_reach_does_not() {
        assert_eq!(lined_up(20.0, 21.0, 2.0), Some(1.0));
        assert_eq!(lined_up(20.0, 25.0, 2.0), None);
    }

    #[test]
    fn a_pixel_point_maps_to_the_sheet_with_up_the_other_way() {
        let frame = [[100.0, 50.0], [200.0, 150.0]];
        // The top left pixel is the frame's top left corner on the sheet.
        assert_eq!(sheet_point(frame, [0.0, 0.0]), [100.0, 150.0]);
        assert_eq!(sheet_point(frame, [50.0, 100.0]), [150.0, 50.0]);
    }

    #[test]
    fn the_model_lines_up_along_the_axes_two_views_share() {
        assert_eq!(
            shared_axes(true, Some(50.0), Some(50.0), "Top", "Top"),
            vec![0, 1]
        );
        assert!(shared_axes(false, Some(50.0), Some(50.0), "Top", "Top").is_empty());
        assert_eq!(
            shared_axes(false, Some(50.0), Some(50.0), "Top", "Front"),
            vec![0]
        );
        assert_eq!(
            shared_axes(false, Some(50.0), Some(50.0), "Right", "Left"),
            vec![0]
        );
        assert!(shared_axes(false, Some(50.0), Some(50.0), "Top", "Right").is_empty());
        assert!(shared_axes(true, Some(50.0), Some(100.0), "Top", "Top").is_empty());
        assert!(shared_axes(true, None, None, "Top", "Top").is_empty());
    }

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

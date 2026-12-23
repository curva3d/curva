//! A detail's frame size, typed in Properties (spec `layouts.md` §2): the frame grows or shrinks
//! about its middle. The detail's scale and its target do not change, so the drawing inside keeps
//! its scale and its middle, and only more or less of the model shows.

use crate::Document;
use curva_kernel::{Curve, Point};

impl Document {
    /// The width and height of a detail's frame on the sheet, in millimetres; `None` when `frame`
    /// is not a detail's frame with four corners.
    #[must_use]
    pub fn detail_size(&self, frame: u64) -> Option<[f64; 2]> {
        self.detail_of(frame)?;
        let points = self.frame_corners(frame)?;
        let (low, high) = bounds(&points);
        Some([high[0] - low[0], high[1] - low[1]])
    }

    /// Sets a detail's frame to `width` by `height` (millimetres) about its middle. `false`, with
    /// nothing changed, when `frame` is not a detail's frame with four corners or a size is not
    /// positive.
    pub fn set_detail_size(&mut self, frame: u64, width: f64, height: f64) -> bool {
        if self.detail_of(frame).is_none() {
            return false;
        }
        let Some(points) = self.frame_corners(frame) else {
            return false;
        };
        let Some(corners) = resized_corners(&points, width, height) else {
            return false;
        };
        match Curve::polyline(corners, true) {
            Ok(curve) => {
                self.replace(frame, curve);
                true
            }
            Err(_) => false,
        }
    }

    /// The four corners of a frame, in order, when it has exactly four.
    fn frame_corners(&self, frame: u64) -> Option<Vec<Point>> {
        let object = self.state.objects.iter().find(|o| o.id == frame)?;
        let points = object.curve()?.control_points().ok()?;
        (points.len() == 4).then_some(points)
    }
}

/// The lowest and highest corner of a frame, in x and y.
fn bounds(points: &[Point]) -> (Point, Point) {
    let mut low = points[0];
    let mut high = points[0];
    for point in points {
        for axis in 0..2 {
            low[axis] = low[axis].min(point[axis]);
            high[axis] = high[axis].max(point[axis]);
        }
    }
    (low, high)
}

/// The four corners, in the same order, of a rectangle `width` by `height` about the middle of
/// `points`' bounds, on their plane. `None` unless the sizes are positive and there are four corners.
fn resized_corners(points: &[Point], width: f64, height: f64) -> Option<Vec<Point>> {
    if points.len() != 4 || !(width > 0.0 && height > 0.0) {
        return None;
    }
    let (low, high) = bounds(points);
    let middle = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
    let z = points[0][2];
    let (half_width, half_height) = (width / 2.0, height / 2.0);
    Some(vec![
        [middle[0] - half_width, middle[1] - half_height, z],
        [middle[0] + half_width, middle[1] - half_height, z],
        [middle[0] + half_width, middle[1] + half_height, z],
        [middle[0] - half_width, middle[1] + half_height, z],
    ])
}

#[cfg(test)]
mod tests {
    use super::{bounds, resized_corners};

    #[test]
    fn a_resized_frame_keeps_its_middle_and_takes_the_typed_size() {
        let frame = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        let corners = resized_corners(&frame, 20.0, 4.0).unwrap();
        let (low, high) = bounds(&corners);
        assert_eq!(low, [-5.0, 1.0, 0.0]);
        assert_eq!(high, [15.0, 5.0, 0.0]);
    }

    #[test]
    fn a_size_that_is_not_positive_or_a_frame_that_is_not_four_corners_is_refused() {
        let frame = [
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        assert!(resized_corners(&frame, 0.0, 4.0).is_none());
        assert!(resized_corners(&frame, 4.0, -1.0).is_none());
        assert!(resized_corners(&frame[..3], 4.0, 4.0).is_none());
    }
}

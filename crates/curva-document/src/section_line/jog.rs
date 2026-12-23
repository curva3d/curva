//! Jogs: a section line steps across itself, so its cut follows each piece. The pure steps are
//! here, with the document edits that make them undoable.

use crate::Document;
use curva_kernel::{Curve, Point};

impl Document {
    /// Adds a jog to a section line: on its segment `segment`, at `fraction` along it, the line
    /// steps `offset` across it, so the cut follows each piece. False when there is no such segment,
    /// the fraction is outside it, or the offset is zero.
    pub fn add_section_jog(
        &mut self,
        object: u64,
        segment: usize,
        fraction: f64,
        offset: f64,
    ) -> bool {
        if !(0.0..=1.0).contains(&fraction) || offset.abs() < 1e-9 {
            return false;
        }
        let Some(points) = self.section_points(object) else {
            return false;
        };
        if segment + 1 >= points.len() {
            return false;
        }
        let (a, b) = (points[segment], points[segment + 1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return false;
        }
        let on = [a[0] + dx * fraction, a[1] + dy * fraction, a[2]];
        let across = [
            on[0] - dy / length * offset,
            on[1] + dx / length * offset,
            a[2],
        ];
        let mut next = points[..=segment].to_vec();
        next.push(on);
        next.push(across);
        next.extend_from_slice(&points[segment + 1..]);
        self.set_section_points(object, next)
    }

    /// Removes a jog: the point `index` of a section line, which must be one of its inner points.
    /// False when it is an end or not on the line.
    pub fn remove_section_jog(&mut self, object: u64, index: usize) -> bool {
        let Some(mut points) = self.section_points(object) else {
            return false;
        };
        if index == 0 || index + 1 >= points.len() {
            return false;
        }
        points.remove(index);
        self.set_section_points(object, points)
    }

    fn set_section_points(&mut self, object: u64, points: Vec<Point>) -> bool {
        let Ok(curve) = Curve::polyline(points, false) else {
            return false;
        };
        self.replace_shape(object, crate::Shape::Curve(curve));
        true
    }
}

#[cfg(test)]
mod jog_edit_tests {
    use crate::Document;

    fn straight(doc: &mut Document) -> u64 {
        doc.add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line")
    }

    #[test]
    fn a_jog_steps_the_line_across_its_segment() {
        let mut doc = Document::default();
        let id = straight(&mut doc);
        assert!(doc.add_section_jog(id, 0, 0.5, 1000.0));
        let points = doc.section_points(id).expect("the line's points");
        assert_eq!(points.len(), 4);
        assert!((points[1][0] - 2000.0).abs() < 1e-9);
        assert!(
            (points[2][1] - 1000.0).abs() < 1e-9,
            "the step is across the segment"
        );
    }

    #[test]
    fn removing_a_jog_gives_back_the_straight_line() {
        let mut doc = Document::default();
        let id = straight(&mut doc);
        assert!(doc.add_section_jog(id, 0, 0.5, 1000.0));
        assert!(doc.remove_section_jog(id, 1));
        assert_eq!(doc.section_points(id).expect("points").len(), 3);
    }

    #[test]
    fn a_jog_is_refused_off_the_line_and_an_end_cannot_be_removed() {
        let mut doc = Document::default();
        let id = straight(&mut doc);
        assert!(!doc.add_section_jog(id, 3, 0.5, 1000.0), "no such segment");
        assert!(
            !doc.add_section_jog(id, 0, 1.5, 1000.0),
            "fraction outside the segment"
        );
        assert!(!doc.add_section_jog(id, 0, 0.5, 0.0), "no offset");
        assert!(!doc.remove_section_jog(id, 0), "an end");
    }
}

/// The points of a section line with a jog on segment `segment`, at `fraction` along it, stepped
/// `offset` across it. `None` when there is no such segment, the fraction is outside it, or the
/// offset or the segment is zero.
#[must_use]
pub fn jog_points(
    points: &[Point],
    segment: usize,
    fraction: f64,
    offset: f64,
) -> Option<Vec<Point>> {
    if !(0.0..=1.0).contains(&fraction) || offset.abs() < 1e-9 || segment + 1 >= points.len() {
        return None;
    }
    let (a, b) = (points[segment], points[segment + 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx.hypot(dy);
    if length < 1e-9 {
        return None;
    }
    let on = [a[0] + dx * fraction, a[1] + dy * fraction, a[2]];
    let across = [
        on[0] - dy / length * offset,
        on[1] + dx / length * offset,
        a[2],
    ];
    let mut next = points[..=segment].to_vec();
    next.push(on);
    next.push(across);
    next.extend_from_slice(&points[segment + 1..]);
    Some(next)
}

/// The points of a section line without its inner point `index`. `None` when that is an end, or
/// not a point of the line.
#[must_use]
pub fn unjog_points(points: &[Point], index: usize) -> Option<Vec<Point>> {
    if index == 0 || index + 1 >= points.len() {
        return None;
    }
    let mut next = points.to_vec();
    next.remove(index);
    Some(next)
}

/// The segment of a section line nearest `at`, and the fraction along it of the point nearest
/// `at`.
#[must_use]
pub fn nearest_segment(points: &[Point], at: Point) -> Option<(usize, f64)> {
    points
        .windows(2)
        .enumerate()
        .map(|(index, pair)| {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let fraction = if len2 < 1e-12 {
                0.0
            } else {
                (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
            };
            let (px, py) = (a[0] + dx * fraction, a[1] + dy * fraction);
            ((at[0] - px).hypot(at[1] - py), index, fraction)
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, index, fraction)| (index, fraction))
}

/// The inner point of a section line nearest `at`, or `None` when it has none.
#[must_use]
pub fn nearest_inner_vertex(points: &[Point], at: Point) -> Option<usize> {
    let distance = |p: Point| (p[0] - at[0]).hypot(p[1] - at[1]);
    (1..points.len().saturating_sub(1))
        .min_by(|&i, &j| distance(points[i]).total_cmp(&distance(points[j])))
}

#[cfg(test)]
mod jog_point_tests {
    use super::{jog_points, nearest_inner_vertex, nearest_segment, unjog_points};

    const LINE: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]];

    #[test]
    fn a_jog_on_the_second_segment_steps_across_it() {
        let next = jog_points(&LINE, 1, 0.5, 500.0).expect("a jog");
        assert_eq!(next.len(), 5);
        assert!((next[2][1] - 1500.0).abs() < 1e-9);
        assert!(
            (next[2][0] - 3500.0).abs() < 1e-9,
            "stepped to the side of the segment"
        );
    }

    #[test]
    fn the_segment_and_fraction_nearest_a_pick_are_found() {
        let (index, fraction) = nearest_segment(&LINE, [2000.0, 300.0, 0.0]).expect("a segment");
        assert_eq!(index, 0);
        assert!((fraction - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_inner_point_nearest_a_pick_is_the_corner() {
        assert_eq!(nearest_inner_vertex(&LINE, [3900.0, 100.0, 0.0]), Some(1));
        assert_eq!(nearest_inner_vertex(&LINE[..2], [0.0, 0.0, 0.0]), None);
    }

    #[test]
    fn an_end_cannot_be_unjogged() {
        assert!(unjog_points(&LINE, 0).is_none());
        assert_eq!(unjog_points(&LINE, 1).expect("the corner").len(), 2);
    }
}

#[cfg(test)]
mod jog_undo_tests {
    use crate::Document;

    #[test]
    fn a_jog_is_one_undo_step_and_the_view_keeps_its_line() {
        let mut doc = Document::default();
        let id = doc
            .add_section_line(vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]], 3000.0, "A")
            .expect("a section line");
        let view = doc.section_line(id).expect("the line").view.clone();
        assert!(view.is_some(), "the line makes its view");
        let before = doc.state().clone();
        assert!(doc.add_section_jog(id, 0, 0.5, 1000.0));
        doc.record_change(before);
        assert_eq!(doc.section_line(id).expect("the line").view, view);
        assert!(doc.undo(), "the jog is one step");
        let points = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(|c| c.control_points().ok())
            .expect("the line's points");
        assert_eq!(points.len(), 2, "undo takes the jog back");
    }
}

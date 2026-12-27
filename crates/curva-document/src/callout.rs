//! The geometry and numbering of detail callouts (`docs/drafts/detail-callout.md`): the next free detail
//! number, the rounded rectangle a callout is drawn with, and its dashes. Pure functions, so their tests
//! check positions, not pictures.

use crate::Linetype;
use crate::annotation::{Annotation, Text, TextAlign};
use curva_kernel::{Curve, Point};

/// The smallest detail number from 1 that no existing callout uses.
#[must_use]
pub fn next_detail_number(used: &[u64]) -> u64 {
    (1..).find(|n| !used.contains(n)).unwrap_or(1)
}

/// A closed rounded rectangle from `low` to `high` with corners of `radius`, each corner drawn with
/// `steps` segments. Points run counter-clockwise from the lower left; the last point is the first.
#[must_use]
pub fn rounded_rectangle(
    low: [f64; 2],
    high: [f64; 2],
    radius: f64,
    steps: usize,
) -> Vec<[f64; 2]> {
    let r = radius.clamp(
        0.0,
        ((high[0] - low[0]) / 2.0)
            .min((high[1] - low[1]) / 2.0)
            .max(0.0),
    );
    let steps = steps.max(1);
    // Corner centres and the angle each corner's arc starts at.
    let corners = [
        ([low[0] + r, low[1] + r], std::f64::consts::PI),
        ([high[0] - r, low[1] + r], 1.5 * std::f64::consts::PI),
        ([high[0] - r, high[1] - r], 0.0),
        ([low[0] + r, high[1] - r], 0.5 * std::f64::consts::PI),
    ];
    let mut points = Vec::new();
    for (centre, start) in corners {
        for i in 0..=steps {
            let angle = start + std::f64::consts::FRAC_PI_2 * i as f64 / steps as f64;
            points.push([centre[0] + r * angle.cos(), centre[1] + r * angle.sin()]);
        }
    }
    let first = points[0];
    points.push(first);
    points
}

/// Dashes along a polyline: `dash` long, then `gap` of nothing, from its first point. Each dash is a pair of
/// points. The last dash is cut short at the polyline's end.
#[must_use]
pub fn dashes(points: &[[f64; 2]], dash: f64, gap: f64) -> Vec<[[f64; 2]; 2]> {
    let mut out = Vec::new();
    if points.len() < 2 || dash <= 0.0 || gap < 0.0 {
        return out;
    }
    let period = dash + gap;
    let mut along = 0.0_f64;
    let total: f64 = points
        .windows(2)
        .map(|w| ((w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2)).sqrt())
        .sum();
    while along < total {
        let start = at(points, along);
        let end_along = (along + dash).min(total);
        out.push([start, at(points, end_along)]);
        along += period;
    }
    out
}

/// The point `distance` along the polyline from its first point, clamped to its end.
fn at(points: &[[f64; 2]], distance: f64) -> [f64; 2] {
    let mut left = distance.max(0.0);
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if left <= length && length > 0.0 {
            let t = left / length;
            return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        }
        left -= length;
    }
    *points.last().unwrap_or(&[0.0, 0.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn the_number_is_the_smallest_free_one_from_one() {
        assert_eq!(next_detail_number(&[]), 1);
        assert_eq!(next_detail_number(&[1, 2, 4]), 3);
        assert_eq!(next_detail_number(&[2, 3]), 1);
    }

    #[test]
    fn a_rounded_rectangle_spans_its_corners_and_closes() {
        let pts = rounded_rectangle([0.0, 0.0], [100.0, 50.0], 5.0, 4);
        assert_eq!(pts.first(), pts.last());
        let min_x = pts.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let max_x = pts.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
        let max_y = pts.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!(close(min_x, 0.0) && close(max_x, 100.0) && close(max_y, 50.0));
        // The corner is cut: no point sits on the sharp corner (0, 0).
        assert!(!pts.iter().any(|p| close(p[0], 0.0) && close(p[1], 0.0)));
    }

    #[test]
    fn dashes_run_from_the_first_point_with_gaps_between() {
        let line = [[0.0, 0.0], [10.0, 0.0]];
        let d = dashes(&line, 2.0, 1.0);
        assert_eq!(d.len(), 4);
        assert!(close(d[0][0][0], 0.0) && close(d[0][1][0], 2.0));
        assert!(close(d[1][0][0], 3.0) && close(d[1][1][0], 5.0));
        assert!(close(d[3][0][0], 9.0) && close(d[3][1][0], 10.0));
    }

    #[test]
    fn dashes_follow_a_bend_and_stop_at_the_end() {
        let bent = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]];
        let d = dashes(&bent, 3.0, 0.0);
        assert_eq!(d.len(), 3);
        assert!(close(d[1][0][0], 3.0) && close(d[1][0][1], 0.0));
        assert!(close(d[1][1][0], 4.0) && close(d[1][1][1], 2.0));
        assert!(close(d[2][1][1], 4.0));
    }
}

/// A model point seen in a viewport's plane: across along `right` and up along `up`, from the model's origin.
#[must_use]
pub fn to_plane(p: [f64; 3], right: [f64; 3], up: [f64; 3]) -> [f64; 2] {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    [dot(p, right), dot(p, up)]
}

/// The model point at `across` and `up` in a viewport's plane, with no depth along its forward direction.
#[must_use]
pub fn from_plane(plane: [f64; 2], right: [f64; 3], up: [f64; 3]) -> [f64; 3] {
    [
        right[0] * plane[0] + up[0] * plane[1],
        right[1] * plane[0] + up[1] * plane[1],
        right[2] * plane[0] + up[2] * plane[1],
    ]
}

#[cfg(test)]
mod plane_tests {
    use super::{from_plane, to_plane};

    #[test]
    fn a_section_reads_across_and_up_and_comes_back_to_the_model() {
        // A side view looking along X: across is Y, up is Z.
        let (right, up) = ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]);
        let plane = to_plane([5.0, 3.0, 7.0], right, up);
        assert_eq!(plane, [3.0, 7.0]);
        assert_eq!(from_plane(plane, right, up), [0.0, 3.0, 7.0]);
    }

    #[test]
    fn a_plan_reads_x_and_y() {
        let (right, up) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(to_plane([2.0, -4.0, 9.0], right, up), [2.0, -4.0]);
    }
}

/// Draws a detail mark on the view whose right and up are `frame`: one rounded closed curve around the box `low` to
/// `high` (in the view's plane), dashed, with the detail's number beside its top left. The three are one group named
/// for the detail. Returns the group.
pub fn draw_mark(
    doc: &mut crate::Document,
    frame: [Point; 2],
    low: [f64; 2],
    high: [f64; 2],
    number: u64,
) -> u64 {
    let (right, up) = (frame[0], frame[1]);
    let side = (high[0] - low[0]).min(high[1] - low[1]).max(0.0);
    let outline: Vec<Point> = rounded_rectangle(low, high, side * 0.05, 4)
        .into_iter()
        .map(|p| from_plane(p, right, up))
        .collect();
    let mut ids = Vec::new();
    if let Ok(curve) = Curve::polyline(outline, true) {
        let id = doc.add(curve);
        doc.set_linetype(&[id], Linetype::Dashed);
        ids.push(id);
    }
    let style = doc.current_annotation_style();
    ids.push(doc.add_annotation(Annotation::Text(Text {
        content: number.to_string(),
        origin: from_plane([low[0], high[1] + NUMBER_HEIGHT * 0.5], right, up),
        x: right,
        y: up,
        height: NUMBER_HEIGHT,
        font: None,
        align: TextAlign::Left,
        style,
    })));
    let group = doc.group(&ids);
    doc.name_group(group, &format!("Detail {number}"));
    group
}

/// The box a mark's outline spans in the view's plane, from points sampled along it, so the rounding does not
/// matter: its extreme points are on the straight sides.
#[must_use]
pub fn mark_box(
    doc: &crate::Document,
    group: u64,
    frame: [Point; 2],
) -> Option<([f64; 2], [f64; 2])> {
    let (right, up) = (frame[0], frame[1]);
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    let mut any = false;
    for object in doc
        .state()
        .objects
        .iter()
        .filter(|o| o.group == Some(group))
    {
        let crate::Shape::Curve(curve) = &object.shape else {
            continue;
        };
        for p in curve.divided(64).unwrap_or_default() {
            let q = to_plane(p, right, up);
            for axis in 0..2 {
                low[axis] = low[axis].min(q[axis]);
                high[axis] = high[axis].max(q[axis]);
            }
            any = true;
        }
    }
    any.then_some((low, high))
}

impl crate::Document {
    /// Works the crop of every detail view out again from its mark, wherever the mark's group changed: the box is
    /// what counts. A view whose mark is gone is left alone. Views are not undo steps, so this is called after an
    /// undo or redo too.
    pub fn sync_mark_crops(&mut self) {
        let all: std::collections::BTreeSet<u64> =
            self.state().group_views.keys().copied().collect();
        self.sync_mark_crops_in(&all);
    }

    /// Looks again only at the marks of these groups: the ones whose objects changed. Every other
    /// mark keeps its crop, so a change in a large model costs no scan of the marks it did not touch.
    pub fn sync_mark_crops_in(&mut self, groups: &std::collections::BTreeSet<u64>) {
        let marks: Vec<(u64, u64)> = self
            .state()
            .group_views
            .iter()
            .filter(|(group, _)| groups.contains(*group))
            .flat_map(|(group, views)| views.iter().map(move |view| (*group, *view)))
            .collect();
        for (group, view) in marks {
            let Some(axes) = self.view_by_id(view).map(|v| v.axes) else {
                continue;
            };
            let frame = axes.map_or(PLAN_FRAME, |a| [a[1], a[2]]);
            if let Some((low, high)) = mark_box(self, group, frame) {
                self.set_view_crop_by_id(
                    view,
                    Some(crate::ViewCrop {
                        min: low,
                        max: high,
                    }),
                );
            }
        }
    }
}

/// The groups whose objects differ between two states, by their group or shape: the marks to look at
/// again after the change. An object removed, added, regrouped or reshaped counts under both groups.
#[must_use]
pub fn changed_groups(
    before: &crate::state::State,
    after: &crate::state::State,
) -> std::collections::BTreeSet<u64> {
    type Seen<'a> = std::collections::BTreeMap<u64, (&'a crate::Shape, Option<u64>)>;
    let earlier: Seen = before
        .objects
        .iter()
        .map(|o| (o.id, (&o.shape, o.group)))
        .collect();
    let later: Seen = after
        .objects
        .iter()
        .map(|o| (o.id, (&o.shape, o.group)))
        .collect();
    let mut groups = std::collections::BTreeSet::new();
    for (id, value) in &earlier {
        if later.get(id) != Some(value) {
            groups.extend(value.1);
        }
    }
    for (id, value) in &later {
        if earlier.get(id) != Some(value) {
            groups.extend(value.1);
        }
    }
    groups
}

/// The plan's own frame.
pub const PLAN_FRAME: [Point; 2] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

#[cfg(test)]
mod mark_crop_tests {
    use super::{PLAN_FRAME, draw_mark, from_plane, rounded_rectangle};
    use crate::{Curve, Document, SavedView, Shape, ViewCrop};

    fn view(name: &str) -> SavedView {
        SavedView {
            id: 0,
            crop: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
        }
    }

    /// A plan view with a mark around the box `low` to `high`, the mark's group linked to the view.
    fn plan_with_mark(low: [f64; 2], high: [f64; 2]) -> (Document, u64, u64) {
        let mut doc = Document::default();
        doc.save_view(view("Detail 1"));
        let view_id = doc.saved_view("Detail 1").expect("the view").id;
        let group = draw_mark(&mut doc, PLAN_FRAME, low, high, 1);
        doc.set_group_view(group, view_id);
        doc.sync_mark_crops();
        (doc, group, view_id)
    }

    fn crop_of(doc: &Document, view: u64) -> Option<ViewCrop> {
        doc.view_by_id(view).and_then(|v| v.crop)
    }

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
    }

    /// Replaces the mark's outline with the rounded box `low` to `high`, mapped by `map`.
    fn reshape(
        doc: &mut Document,
        group: u64,
        low: [f64; 2],
        high: [f64; 2],
        map: impl Fn([f64; 2]) -> [f64; 2],
    ) {
        let outline: Vec<[f64; 3]> = rounded_rectangle(low, high, 5.0, 4)
            .into_iter()
            .map(|p| from_plane(map(p), PLAN_FRAME[0], PLAN_FRAME[1]))
            .collect();
        let id = doc
            .state()
            .objects
            .iter()
            .find(|o| o.group == Some(group) && matches!(o.shape, Shape::Curve(_)))
            .map(|o| o.id)
            .expect("the outline");
        doc.replace_shape(
            id,
            Shape::Curve(Curve::polyline(outline, true).expect("a closed outline")),
        );
    }

    #[test]
    fn the_crop_is_the_box_the_mark_was_drawn_around() {
        let (doc, _group, view_id) = plan_with_mark([0.0, 0.0], [400.0, 200.0]);
        let crop = crop_of(&doc, view_id).expect("a crop");
        assert!(close(crop.min, [0.0, 0.0]) && close(crop.max, [400.0, 200.0]));
    }

    #[test]
    fn scaling_the_mark_in_one_direction_scales_the_crop_with_it() {
        let (mut doc, group, view_id) = plan_with_mark([0.0, 0.0], [400.0, 200.0]);
        reshape(&mut doc, group, [0.0, 0.0], [800.0, 200.0], |p| p);
        doc.sync_mark_crops();
        let crop = crop_of(&doc, view_id).expect("a crop");
        assert!(close(crop.min, [0.0, 0.0]) && close(crop.max, [800.0, 200.0]));
    }

    #[test]
    fn a_rotated_mark_has_the_box_around_it() {
        let (mut doc, group, view_id) = plan_with_mark([0.0, 0.0], [400.0, 200.0]);
        reshape(&mut doc, group, [0.0, 0.0], [400.0, 200.0], |p| {
            [-p[1], p[0]]
        });
        doc.sync_mark_crops();
        let crop = crop_of(&doc, view_id).expect("a crop");
        assert!(close(crop.min, [-200.0, 0.0]) && close(crop.max, [0.0, 400.0]));
    }

    #[test]
    fn one_undo_puts_the_crop_back_and_redo_takes_it_again() {
        let (mut doc, group, view_id) = plan_with_mark([0.0, 0.0], [400.0, 200.0]);
        let before = doc.state().clone();
        reshape(&mut doc, group, [0.0, 0.0], [800.0, 200.0], |p| p);
        doc.record_change(before);
        assert!(close(
            crop_of(&doc, view_id).expect("a crop").max,
            [800.0, 200.0]
        ));
        assert!(doc.undo());
        assert!(close(
            crop_of(&doc, view_id).expect("a crop").max,
            [400.0, 200.0]
        ));
        assert!(doc.redo());
        assert!(close(
            crop_of(&doc, view_id).expect("a crop").max,
            [800.0, 200.0]
        ));
    }

    #[test]
    fn deleting_the_mark_keeps_its_view_and_its_crop() {
        let (mut doc, group, view_id) = plan_with_mark([0.0, 0.0], [400.0, 200.0]);
        let ids: Vec<u64> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.group == Some(group))
            .map(|o| o.id)
            .collect();
        doc.remove(&ids);
        doc.sync_mark_crops();
        assert!(doc.view_by_id(view_id).is_some());
        assert!(crop_of(&doc, view_id).is_some());
    }
}

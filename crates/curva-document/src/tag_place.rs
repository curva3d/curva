//! Where tags go when several are placed at once: beside their object on the first of four sides
//! that is clear of the tags already placed and of the walls. A tag that finds no clear side stays
//! where its object's first side puts it, and is counted, so the command can say so.

use crate::annotation::Text;
use crate::opo::OpoObject;
use std::sync::Arc;
use crate::{Document, Shape};
use curva_kernel::Point;

/// How many lines a tag's box takes, as a multiple of the text height: the tags' own line gap.
const LINE_GAP: f64 = 1.3;

/// The box a tag of `text` takes at its origin, in the plane's x and y: from the origin to its far
/// corner, the width estimated from its longest line and the height from its lines.
#[must_use]
pub fn box_at(text: &Text, origin: Point) -> (Point, Point) {
    let lines = text.content.lines().count().max(1) as f64;
    let widest = text
        .content
        .lines()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(1) as f64;
    let width = widest * text.height * 0.6;
    let height = (lines - 1.0) * text.height * LINE_GAP + text.height;
    let [x, y, z] = origin;
    ([x, y - height, z], [x + width, y, z])
}

/// Whether two boxes overlap in x and y, with a little room between them.
fn overlaps(a: (Point, Point), b: (Point, Point)) -> bool {
    const ROOM: f64 = 1e-6;
    a.0[0] < b.1[0] - ROOM
        && b.0[0] < a.1[0] - ROOM
        && a.0[1] < b.1[1] - ROOM
        && b.0[1] < a.1[1] - ROOM
}

impl Document {
    /// The boxes of the walls, which a tag must not lie on, other than the object `except`.
    #[must_use]
    pub fn wall_boxes(&self, except: u64) -> Vec<(Point, Point)> {
        self.state()
            .objects
            .iter()
            .filter(|o| o.id != except)
            .filter(|o| matches!(&o.shape, Shape::Opo(opo) if is_wall(opo)))
            .filter_map(|o| self.tagged_bounds(o.id))
            .collect()
    }

    /// The origin a tag of `text` for object `source` goes to, on the first clear of four sides:
    /// right, left, above, then below the object's box. `taken` are the boxes of the tags already
    /// placed. None when all four sides are blocked, or the object has no box.
    #[must_use]
    pub fn clear_tag_origin(
        &self,
        source: u64,
        text: &Text,
        taken: &[(Point, Point)],
    ) -> Option<Point> {
        let (lo, hi) = self.tagged_bounds(source)?;
        let h = text.height;
        let walls = self.wall_boxes(source);
        // A tag's box hangs below its origin: `size` is its width and its height.
        let (corner, far) = box_at(text, [0.0; 3]);
        let (width, drop) = (far[0] - corner[0], -corner[1]);
        let z = lo[2];
        let sides: [Point; 4] = [
            [hi[0] + h, hi[1], z],
            [lo[0] - h - width, hi[1], z],
            [lo[0], hi[1] + h + drop, z],
            [lo[0], lo[1] - h, z],
        ];
        sides.into_iter().find(|origin| {
            let bounds = box_at(text, *origin);
            !taken.iter().chain(walls.iter()).any(|other| overlaps(bounds, *other))
        })
    }
}

/// Whether an OPO is a wall, by its type.
fn is_wall(opo: &OpoObject) -> bool {
    opo.opo_type.starts_with("wall")
}

#[cfg(test)]
mod tests {
    use super::{box_at, overlaps};
    use crate::annotation::{Text, TextAlign};
    use crate::opo::{OpoObject, PATH};
    use crate::Document;
    use curva_kernel::Point;

    fn tag(height: f64) -> Text {
        Text {
            content: "D01".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height,
            font: None,
            align: TextAlign::Left,
            style: 0,
            columns: Vec::new(),
            heading_rows: 0,
            leader: None,
            total_rows: 0,
        }
    }

    fn door(doc: &mut Document) -> u64 {
        let id = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.edit_opo(id, |door| {
            door.inputs.insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        });
        id
    }

    #[test]
    fn a_tag_takes_the_next_side_when_its_right_side_is_taken() {
        let mut doc = Document::default();
        let source = door(&mut doc);
        let text = tag(250.0);
        let right: Point = [1000.0 + 250.0, 0.0, 0.0];
        let taken = vec![box_at(&text, right)];
        let at = doc
            .clear_tag_origin(source, &text, &taken)
            .expect("the left side is clear");
        assert!(at[0] < 0.0, "the tag went to the left of the door: {at:?}");
        let bounds = box_at(&text, at);
        assert!(taken.iter().all(|other| !overlaps(bounds, *other)));
    }

    #[test]
    fn a_tag_with_all_four_sides_taken_finds_no_clear_place() {
        let mut doc = Document::default();
        let source = door(&mut doc);
        let text = tag(250.0);
        let everywhere: Vec<_> = [
            [1250.0, 0.0, 0.0],
            [-250.0 - box_at(&text, [0.0; 3]).1[0], 0.0, 0.0],
            [0.0, 250.0 + 250.0, 0.0],
            [0.0, -250.0, 0.0],
        ]
        .into_iter()
        .map(|origin| box_at(&text, origin))
        .collect();
        assert!(doc.clear_tag_origin(source, &text, &everywhere).is_none());
    }
}

/// The reading and up directions a tag takes in a view: the work plane's, turned if need be so the
/// text reads to the view's right and up, as dimension text does. A view that is not flat keeps
/// the plane's own directions.
#[must_use]
pub fn readable_axes(x: Point, y: Point, view: &curva_kernel::hidden::View) -> (Point, Point) {
    if !view.parallel {
        return (x, y);
    }
    let dot = |a: Point, b: Point| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let flip = |v: Point| v.map(|c| -c);
    let x = if dot(x, view.right) < -1e-9 || (dot(x, view.right).abs() < 1e-9 && dot(x, view.up) < 0.0) {
        flip(x)
    } else {
        x
    };
    let y = if dot(y, view.up) < -1e-9 || (dot(y, view.up).abs() < 1e-9 && dot(y, view.right) > 0.0) {
        flip(y)
    } else {
        y
    };
    (x, y)
}

#[cfg(test)]
mod turned_tests {
    use super::readable_axes;
    use curva_kernel::hidden::View;

    /// A flat view looking down, with its right turned by `degrees` about the z axis.
    fn turned(degrees: f64) -> View {
        let (s, c) = degrees.to_radians().sin_cos();
        View {
            eye: [0.0, 0.0, 10000.0],
            forward: [0.0, 0.0, -1.0],
            right: [c, s, 0.0],
            up: [-s, c, 0.0],
            parallel: true,
        }
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn text_reads_to_the_right_and_up_in_a_plan_turned_by_90_and_by_30_degrees() {
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        for degrees in [0.0, 30.0, 90.0, 180.0, 270.0] {
            let view = turned(degrees);
            let (rx, ry) = readable_axes(x, y, &view);
            let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
            assert!(dot(rx, view.right) >= -1e-9, "{degrees} deg reads backwards");
            assert!(dot(ry, view.up) >= -1e-9, "{degrees} deg is upside down");
        }
    }

    #[test]
    fn a_plan_turned_by_zero_degrees_keeps_the_plane_directions() {
        let (rx, ry) = readable_axes([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], &turned(0.0));
        assert!(close(rx, [1.0, 0.0, 0.0]) && close(ry, [0.0, 1.0, 0.0]));
    }
}

/// The user text key a tag keeps its leader choice under: `automatic`, `always` or `never`.
pub const LEADER_KEY: &str = ".curva.va.tag.leader";
/// The choices a tag's leader can take, as the Properties row offers them.
pub const LEADER_WORDS: [&str; 3] = ["automatic", "always", "never"];
/// A tag farther than this many of its own heights from its object's box gets a leader.
const LEADER_GAP_HEIGHTS: f64 = 1.0;

/// The gap between two axis-aligned boxes: zero where they touch or overlap.
fn box_gap(a: (Point, Point), b: (Point, Point)) -> f64 {
    let along = |lo_a: f64, hi_a: f64, lo_b: f64, hi_b: f64| (lo_b - hi_a).max(lo_a - hi_b).max(0.0);
    let dx = along(a.0[0], a.1[0], b.0[0], b.1[0]);
    let dy = along(a.0[1], a.1[1], b.0[1], b.1[1]);
    dx.hypot(dy)
}

/// The point of `bounds` nearest to `p`, per axis.
fn clamp_into(p: Point, bounds: (Point, Point)) -> Point {
    std::array::from_fn(|i| p[i].clamp(bounds.0[i].min(bounds.1[i]), bounds.0[i].max(bounds.1[i])))
}

/// The two points of a tag's leader, from the tag's box to its object's box, or `None` when the
/// choice or the distance asks for none. Automatic draws one only when the tag lies farther than
/// its own height from the object, so dragging it back loses the leader.
#[must_use]
pub fn leader_points(text: &Text, object: (Point, Point), choice: &str) -> Option<[Point; 2]> {
    let tag = box_at(text, text.origin);
    let gap = box_gap(tag, object);
    let wanted = match choice {
        "never" => false,
        "always" => gap > 1e-9,
        _ => gap > LEADER_GAP_HEIGHTS * text.height,
    };
    if !wanted {
        return None;
    }
    let centre = |b: (Point, Point)| std::array::from_fn(|i| (b.0[i] + b.1[i]) / 2.0);
    Some([clamp_into(centre(object), tag), clamp_into(centre(tag), object)])
}

/// The leader a tag of `text` on object `source` gets with `choice`, from the state: its text box to
/// its object's box, or `None` when the object has no box or the choice asks for none.
#[must_use]
pub fn leader_for(
    state: &crate::State,
    source: u64,
    text: &Text,
    choice: &str,
) -> Option<[Point; 2]> {
    leader_points(text, crate::tags::tagged_bounds_in(state, source)?, choice)
}

impl Document {
    /// The leader of tag `tag`, as its text keeps it, or `None` when it has none.
    #[must_use]
    pub fn tag_leader(&self, tag: u64) -> Option<[Point; 2]> {
        match &self.state().objects.iter().find(|o| o.id == tag)?.shape {
            Shape::Annotation(crate::annotation::Annotation::Text(text)) => text.leader,
            _ => None,
        }
    }

    /// Sets the leader choice of each tag in `ids` and works out their leaders again, as one change.
    pub fn set_tag_leaders(&mut self, ids: &[u64], choice: &str) {
        self.set_user_text(ids, LEADER_KEY, choice);
        self.refresh_tag_leaders(ids);
    }

    /// Works out the leader of each tag in `ids` from its choice, its text and its object's box.
    pub(crate) fn refresh_tag_leaders(&mut self, ids: &[u64]) {
        let mut found = Vec::new();
        for (index, object) in self.state.objects.iter().enumerate() {
            if !ids.contains(&object.id) {
                continue;
            }
            let Shape::Annotation(crate::annotation::Annotation::Text(text)) = &object.shape else {
                continue;
            };
            let Some(source) = object
                .user_text
                .get(crate::tags::SOURCE_KEY)
                .and_then(|s| s.parse::<u64>().ok())
            else {
                continue;
            };
            let choice = object.user_text.get(LEADER_KEY).map_or("automatic", String::as_str);
            let leader = leader_for(&self.state, source, text, choice);
            if leader != text.leader {
                found.push((index, leader));
            }
        }
        for (index, leader) in found {
            if let Shape::Annotation(crate::annotation::Annotation::Text(text)) =
                &mut Arc::make_mut(&mut self.state.objects[index]).shape
            {
                text.leader = leader;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{box_at, overlaps};
    use crate::annotation::{Text, TextAlign};
    use crate::opo::{OpoObject, PATH};
    use crate::Document;
    use curva_kernel::Point;

    fn tag(height: f64) -> Text {
        Text {
            content: "D01".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height,
            font: None,
            align: TextAlign::Left,
            style: 0,
            columns: Vec::new(),
            heading_rows: 0,
            leader: None,
            total_rows: 0,
        }
    }

    fn door(doc: &mut Document) -> u64 {
        let id = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.edit_opo(id, |door| {
            door.inputs.insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        });
        id
    }

    #[test]
    fn a_tag_takes_the_next_side_when_its_right_side_is_taken() {
        let mut doc = Document::default();
        let source = door(&mut doc);
        let text = tag(250.0);
        let right: Point = [1000.0 + 250.0, 0.0, 0.0];
        let taken = vec![box_at(&text, right)];
        let at = doc
            .clear_tag_origin(source, &text, &taken)
            .expect("the left side is clear");
        assert!(at[0] < 0.0, "the tag went to the left of the door: {at:?}");
        let bounds = box_at(&text, at);
        assert!(taken.iter().all(|other| !overlaps(bounds, *other)));
    }

    #[test]
    fn a_tag_with_all_four_sides_taken_finds_no_clear_place() {
        let mut doc = Document::default();
        let source = door(&mut doc);
        let text = tag(250.0);
        let everywhere: Vec<_> = [
            [1250.0, 0.0, 0.0],
            [-250.0 - box_at(&text, [0.0; 3]).1[0], 0.0, 0.0],
            [0.0, 250.0 + 250.0, 0.0],
            [0.0, -250.0, 0.0],
        ]
        .into_iter()
        .map(|origin| box_at(&text, origin))
        .collect();
        assert!(doc.clear_tag_origin(source, &text, &everywhere).is_none());
    }
}

/// The reading and up directions a tag takes in a view: the work plane's, turned if need be so the
/// text reads to the view's right and up, as dimension text does. A view that is not flat keeps
/// the plane's own directions.
#[must_use]
pub fn readable_axes(x: Point, y: Point, view: &curva_kernel::hidden::View) -> (Point, Point) {
    if !view.parallel {
        return (x, y);
    }
    let dot = |a: Point, b: Point| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let flip = |v: Point| v.map(|c| -c);
    let x = if dot(x, view.right) < -1e-9 || (dot(x, view.right).abs() < 1e-9 && dot(x, view.up) < 0.0) {
        flip(x)
    } else {
        x
    };
    let y = if dot(y, view.up) < -1e-9 || (dot(y, view.up).abs() < 1e-9 && dot(y, view.right) > 0.0) {
        flip(y)
    } else {
        y
    };
    (x, y)
}

#[cfg(test)]
mod turned_tests {
    use super::readable_axes;
    use curva_kernel::hidden::View;

    /// A flat view looking down, with its right turned by `degrees` about the z axis.
    fn turned(degrees: f64) -> View {
        let (s, c) = degrees.to_radians().sin_cos();
        View {
            eye: [0.0, 0.0, 10000.0],
            forward: [0.0, 0.0, -1.0],
            right: [c, s, 0.0],
            up: [-s, c, 0.0],
            parallel: true,
        }
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn text_reads_to_the_right_and_up_in_a_plan_turned_by_90_and_by_30_degrees() {
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        for degrees in [0.0, 30.0, 90.0, 180.0, 270.0] {
            let view = turned(degrees);
            let (rx, ry) = readable_axes(x, y, &view);
            let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
            assert!(dot(rx, view.right) >= -1e-9, "{degrees} deg reads backwards");
            assert!(dot(ry, view.up) >= -1e-9, "{degrees} deg is upside down");
        }
    }

    #[test]
    fn a_plan_turned_by_zero_degrees_keeps_the_plane_directions() {
        let (rx, ry) = readable_axes([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], &turned(0.0));
        assert!(close(rx, [1.0, 0.0, 0.0]) && close(ry, [0.0, 1.0, 0.0]));
    }
}

/// The user text key a tag keeps its leader choice under: `automatic`, `always` or `never`.
pub const LEADER_KEY: &str = ".curva.va.tag.leader";
/// The choices a tag's leader can take, as the Properties row offers them.
pub const LEADER_WORDS: [&str; 3] = ["automatic", "always", "never"];
/// A tag farther than this many of its own heights from its object's box gets a leader.
const LEADER_GAP_HEIGHTS: f64 = 1.0;

/// The gap between two axis-aligned boxes: zero where they touch or overlap.
fn box_gap(a: (Point, Point), b: (Point, Point)) -> f64 {
    let along = |lo_a: f64, hi_a: f64, lo_b: f64, hi_b: f64| (lo_b - hi_a).max(lo_a - hi_b).max(0.0);
    let dx = along(a.0[0], a.1[0], b.0[0], b.1[0]);
    let dy = along(a.0[1], a.1[1], b.0[1], b.1[1]);
    dx.hypot(dy)
}

/// The point of `bounds` nearest to `p`, per axis.
fn clamp_into(p: Point, bounds: (Point, Point)) -> Point {
    std::array::from_fn(|i| p[i].clamp(bounds.0[i].min(bounds.1[i]), bounds.0[i].max(bounds.1[i])))
}

/// The two points of a tag's leader, from the tag's box to its object's box, or `None` when the
/// choice or the distance asks for none. Automatic draws one only when the tag lies farther than
/// its own height from the object, so dragging it back loses the leader.
#[must_use]
pub fn leader_points(text: &Text, object: (Point, Point), choice: &str) -> Option<[Point; 2]> {
    let tag = box_at(text, text.origin);
    let gap = box_gap(tag, object);
    let wanted = match choice {
        "never" => false,
        "always" => gap > 1e-9,
        _ => gap > LEADER_GAP_HEIGHTS * text.height,
    };
    if !wanted {
        return None;
    }
    let centre = |b: (Point, Point)| std::array::from_fn(|i| (b.0[i] + b.1[i]) / 2.0);
    Some([clamp_into(centre(object), tag), clamp_into(centre(tag), object)])
}

/// The leader of a tag object, from the state: its text box to its object's box, or `None` when it
/// is not a tag, its object has no box, or its choice or distance asks for none. Both the viewport's
/// print and the document's DXF take their leader from here.
#[must_use]
pub fn tag_leader_in(state: &crate::State, tag: &crate::Object) -> Option<[Point; 2]> {
    let Shape::Annotation(crate::annotation::Annotation::Text(text)) = &tag.shape else {
        return None;
    };
    let source: u64 = tag.user_text.get(crate::tags::SOURCE_KEY)?.parse().ok()?;
    let choice = tag.user_text.get(LEADER_KEY).map_or("automatic", String::as_str);
    leader_points(text, crate::tags::tagged_bounds_in(state, source)?, choice)
}

impl Document {
    /// The leader of tag `tag`, from its text box to its object's box, or `None` when it has none.
    #[must_use]
    pub fn tag_leader(&self, tag: u64) -> Option<[Point; 2]> {
        let object = self.state().objects.iter().find(|o| o.id == tag)?;
        tag_leader_in(self.state(), object)
    }
}
#[cfg(test)]
mod tests {
    use super::{box_at, overlaps};
    use crate::annotation::{Text, TextAlign};
    use crate::opo::{OpoObject, PATH};
    use crate::Document;
    use curva_kernel::Point;

    fn tag(height: f64) -> Text {
        Text {
            content: "D01".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height,
            font: None,
            align: TextAlign::Left,
            style: 0,
            columns: Vec::new(),
            heading_rows: 0,
            leader: None,
            total_rows: 0,
        }
    }

    fn door(doc: &mut Document) -> u64 {
        let id = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.edit_opo(id, |door| {
            door.inputs.insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        });
        id
    }

    #[test]
    fn a_tag_takes_the_next_side_when_its_right_side_is_taken() {
        let mut doc = Document::default();
        let source = door(&mut doc);
        let text = tag(250.0);
        let right: Point = [1000.0 + 250.0, 0.0, 0.0];
        let taken = vec![box_at(&text, right)];
        let at = doc
            .clear_tag_origin(source, &text, &taken)
            .expect("the left side is clear");
        assert!(at[0] < 0.0, "the tag went to the left of the door: {at:?}");
        let bounds = box_at(&text, at);
        assert!(taken.iter().all(|other| !overlaps(bounds, *other)));
    }

    #[test]
    fn a_tag_with_all_four_sides_taken_finds_no_clear_place() {
        let mut doc = Document::default();
        let source = door(&mut doc);
        let text = tag(250.0);
        let everywhere: Vec<_> = [
            [1250.0, 0.0, 0.0],
            [-250.0 - box_at(&text, [0.0; 3]).1[0], 0.0, 0.0],
            [0.0, 250.0 + 250.0, 0.0],
            [0.0, -250.0, 0.0],
        ]
        .into_iter()
        .map(|origin| box_at(&text, origin))
        .collect();
        assert!(doc.clear_tag_origin(source, &text, &everywhere).is_none());
    }
}

/// The reading and up directions a tag takes in a view: the work plane's, turned if need be so the
/// text reads to the view's right and up, as dimension text does. A view that is not flat keeps
/// the plane's own directions.
#[must_use]
pub fn readable_axes(x: Point, y: Point, view: &curva_kernel::hidden::View) -> (Point, Point) {
    if !view.parallel {
        return (x, y);
    }
    let dot = |a: Point, b: Point| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
    let flip = |v: Point| v.map(|c| -c);
    let x = if dot(x, view.right) < -1e-9 || (dot(x, view.right).abs() < 1e-9 && dot(x, view.up) < 0.0) {
        flip(x)
    } else {
        x
    };
    let y = if dot(y, view.up) < -1e-9 || (dot(y, view.up).abs() < 1e-9 && dot(y, view.right) > 0.0) {
        flip(y)
    } else {
        y
    };
    (x, y)
}

#[cfg(test)]
mod turned_tests {
    use super::readable_axes;
    use curva_kernel::hidden::View;

    /// A flat view looking down, with its right turned by `degrees` about the z axis.
    fn turned(degrees: f64) -> View {
        let (s, c) = degrees.to_radians().sin_cos();
        View {
            eye: [0.0, 0.0, 10000.0],
            forward: [0.0, 0.0, -1.0],
            right: [c, s, 0.0],
            up: [-s, c, 0.0],
            parallel: true,
        }
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9)
    }

    #[test]
    fn text_reads_to_the_right_and_up_in_a_plan_turned_by_90_and_by_30_degrees() {
        let x = [1.0, 0.0, 0.0];
        let y = [0.0, 1.0, 0.0];
        for degrees in [0.0, 30.0, 90.0, 180.0, 270.0] {
            let view = turned(degrees);
            let (rx, ry) = readable_axes(x, y, &view);
            let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f64>();
            assert!(dot(rx, view.right) >= -1e-9, "{degrees} deg reads backwards");
            assert!(dot(ry, view.up) >= -1e-9, "{degrees} deg is upside down");
        }
    }

    #[test]
    fn a_plan_turned_by_zero_degrees_keeps_the_plane_directions() {
        let (rx, ry) = readable_axes([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], &turned(0.0));
        assert!(close(rx, [1.0, 0.0, 0.0]) && close(ry, [0.0, 1.0, 0.0]));
    }
}

/// The user text key a tag keeps its leader choice under: `automatic`, `always` or `never`.
pub const LEADER_KEY: &str = ".curva.va.tag.leader";
/// The choices a tag's leader can take, as the Properties row offers them.
pub const LEADER_WORDS: [&str; 3] = ["automatic", "always", "never"];
/// A tag farther than this many of its own heights from its object's box gets a leader.
const LEADER_GAP_HEIGHTS: f64 = 1.0;

/// The gap between two axis-aligned boxes: zero where they touch or overlap.
fn box_gap(a: (Point, Point), b: (Point, Point)) -> f64 {
    let along = |lo_a: f64, hi_a: f64, lo_b: f64, hi_b: f64| (lo_b - hi_a).max(lo_a - hi_b).max(0.0);
    let dx = along(a.0[0], a.1[0], b.0[0], b.1[0]);
    let dy = along(a.0[1], a.1[1], b.0[1], b.1[1]);
    dx.hypot(dy)
}

/// The point of `bounds` nearest to `p`, per axis.
fn clamp_into(p: Point, bounds: (Point, Point)) -> Point {
    std::array::from_fn(|i| p[i].clamp(bounds.0[i].min(bounds.1[i]), bounds.0[i].max(bounds.1[i])))
}

/// The two points of a tag's leader, from the tag's box to its object's box, or `None` when the
/// choice or the distance asks for none. Automatic draws one only when the tag lies farther than
/// its own height from the object, so dragging it back loses the leader.
#[must_use]
pub fn leader_points(text: &Text, object: (Point, Point), choice: &str) -> Option<[Point; 2]> {
    let tag = box_at(text, text.origin);
    let gap = box_gap(tag, object);
    let wanted = match choice {
        "never" => false,
        "always" => gap > 1e-9,
        _ => gap > LEADER_GAP_HEIGHTS * text.height,
    };
    if !wanted {
        return None;
    }
    let centre = |b: (Point, Point)| std::array::from_fn(|i| (b.0[i] + b.1[i]) / 2.0);
    Some([clamp_into(centre(object), tag), clamp_into(centre(tag), object)])
}

impl Document {
    /// The leader of tag `tag`, from its text box to its object's box, or `None` when it has none
    /// (not a tag, its object has no box, or its choice or distance asks for none).
    #[must_use]
    pub fn tag_leader(&self, tag: u64) -> Option<[Point; 2]> {
        let object = self.state().objects.iter().find(|o| o.id == tag)?;
        let Shape::Annotation(crate::annotation::Annotation::Text(text)) = &object.shape
        else {
            return None;
        };
        let source: u64 = object.user_text.get(crate::tags::SOURCE_KEY)?.parse().ok()?;
        let choice = object
            .user_text
            .get(LEADER_KEY)
            .map_or("automatic", String::as_str);
        leader_points(text, self.tagged_bounds(source)?, choice)
    }
}

#[cfg(test)]
mod leader_tests {
    use super::{LEADER_KEY, leader_points};
    use crate::annotation::{Text, TextAlign};
    use crate::opo::{OpoObject, PATH};
    use crate::tags::SOURCE_KEY;
    use crate::Document;

    fn text_at(origin: [f64; 3]) -> Text {
        Text {
            content: "D01".to_owned(),
            origin,
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::Left,
            style: 0,
            columns: Vec::new(),
            heading_rows: 0,
            leader: None,
            total_rows: 0,
        }
    }

    /// An object from x 0 to 1000 along the x axis, at y 0.
    fn object() -> ([f64; 3], [f64; 3]) {
        ([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0])
    }

    #[test]
    fn automatic_draws_no_leader_for_a_tag_beside_its_object_and_one_for_a_tag_dragged_away() {
        let near = text_at([1100.0, 0.0, 0.0]);
        assert!(leader_points(&near, object(), "automatic").is_none());
        let far = text_at([1000.0 + 3.0 * 250.0, 0.0, 0.0]);
        let points = leader_points(&far, object(), "automatic").expect("a leader");
        // It starts on the tag's box and ends on the object's box.
        assert!(points[0][0] >= far.origin[0] - 1e-9, "{points:?}");
        assert!(points[1][0] <= 1000.0 + 1e-9, "{points:?}");
    }

    #[test]
    fn dragged_back_the_leader_goes_again() {
        let back = text_at([1100.0, 0.0, 0.0]);
        assert!(leader_points(&back, object(), "automatic").is_none());
    }

    #[test]
    fn always_draws_one_for_any_gap_and_never_draws_none() {
        let touching = text_at([1000.0, 0.0, 0.0]);
        assert!(leader_points(&touching, object(), "always").is_none());
        let apart = text_at([1100.0, 0.0, 0.0]);
        assert!(leader_points(&apart, object(), "always").is_some());
        let far = text_at([5000.0, 0.0, 0.0]);
        assert!(leader_points(&far, object(), "never").is_none());
    }

    #[test]
    fn a_tag_keeps_its_leader_choice_and_the_document_gives_its_leader() {
        let mut doc = Document::default();
        let source = doc.add_opo(OpoObject::new("door-single-swing"));
        doc.edit_opo(source, |door| {
            door.inputs.insert(PATH.to_owned(), vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        });
        let tag = doc.add_shape(crate::Shape::Annotation(crate::annotation::Annotation::Text(
            text_at([1000.0 + 3.0 * 250.0, 0.0, 0.0]),
        )));
        doc.add_user_text(
            tag,
            &[
                (SOURCE_KEY.to_owned(), source.to_string()),
                (LEADER_KEY.to_owned(), "never".to_owned()),
            ],
        );
        doc.set_tag_leaders(&[tag], "never");
        assert!(doc.tag_leader(tag).is_none(), "a tag set to never has no leader");
        doc.set_tag_leaders(&[tag], "automatic");
        assert!(doc.tag_leader(tag).is_some(), "a tag set to automatic and far has one");
    }
}

//! Where tags go when several are placed at once: beside their object on the first of four sides
//! that is clear of the tags already placed and of the walls. A tag that finds no clear side stays
//! where its object's first side puts it, and is counted, so the command can say so.

use crate::annotation::Text;
use crate::opo::OpoObject;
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

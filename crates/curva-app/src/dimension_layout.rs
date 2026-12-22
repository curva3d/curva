//! Where a dimension's line, ticks, extension lines and number go, and when an object's handles
//! show, as one function of screen positions. Nothing here paints.

use eframe::egui::{Pos2, Vec2};

/// How far a dimension line sits outside its object, in pixels.
pub(crate) const OFFSET: f32 = 24.0;
/// The length of each oblique tick at the ends of a dimension line, in pixels.
pub(crate) const TICK: f32 = 4.0;
/// Below this size on screen, an object's dimensions and handles are hidden. Smaller still, only
/// the selection colour and the gumball show, which is what hiding them leaves.
pub(crate) const HANDLES_MIN_PX: f32 = 80.0;
/// How near a handle may sit to a gumball square before it slides along its edge, in pixels.
pub(crate) const GUMBALL_CLEAR_PX: f32 = 24.0;
/// The area around a handle that reacts to the mouse, in pixels.
pub(crate) const REACH_PX: f32 = 16.0;

/// A dimension's marks on screen: the line, the two extension lines from the object's ends to it,
/// the two ticks, and where its number sits (the middle of the line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placement {
    pub(crate) line: [Pos2; 2],
    pub(crate) extensions: [[Pos2; 2]; 2],
    pub(crate) ticks: [[Pos2; 2]; 2],
    pub(crate) label: Pos2,
}

/// The dimension of an object whose screen ends are `a` and `b`. Its line sits [`OFFSET`] pixels
/// outside the object, on the side `prefer` points to, so a length goes below its base and a
/// height beside its end. None when the ends are one point.
pub(crate) fn place_dimension(a: Pos2, b: Pos2, prefer: Vec2) -> Option<Placement> {
    place_dimension_at(a, b, prefer, OFFSET)
}

/// As [`place_dimension`], with the line at `offset` pixels outside the object, for a dimension
/// that sits outside another.
pub(crate) fn place_dimension_at(a: Pos2, b: Pos2, prefer: Vec2, offset: f32) -> Option<Placement> {
    let along = b - a;
    let length = along.length();
    if length < f32::EPSILON {
        return None;
    }
    let dir = along / length;
    let mut normal = Vec2::new(-dir.y, dir.x);
    if normal.dot(prefer) < 0.0 {
        normal = -normal;
    }
    let shift = normal * offset;
    let (p, q) = (a + shift, b + shift);
    let reach = normal * (offset + 2.0);
    let tick = (dir + normal).normalized() * TICK;
    Some(Placement {
        line: [p, q],
        extensions: [[a, a + reach], [b, b + reach]],
        ticks: [[p - tick, p + tick], [q - tick, q + tick]],
        label: p + (q - p) * 0.5,
    })
}

/// The largest side of the box round some points on screen, in pixels.
pub(crate) fn screen_extent(points: &[Pos2]) -> f32 {
    let (mut low, mut high) = (Pos2::new(f32::MAX, f32::MAX), Pos2::new(f32::MIN, f32::MIN));
    for p in points {
        low = Pos2::new(low.x.min(p.x), low.y.min(p.y));
        high = Pos2::new(high.x.max(p.x), high.y.max(p.y));
    }
    if points.is_empty() {
        return 0.0;
    }
    (high.x - low.x).max(high.y - low.y)
}

/// Whether an object's dimensions and handles show, given its size on screen.
pub(crate) fn shows_handles(extent_px: f32) -> bool {
    extent_px >= HANDLES_MIN_PX
}

/// Slides a handle along the edge from `a` to `b`, from `t` (0 at `a`, 1 at `b`), to the nearest
/// place at least [`GUMBALL_CLEAR_PX`] from every point in `avoid`. `t` itself when it is already
/// clear; None when no place on the edge is.
pub(crate) fn slide_clear(a: Pos2, b: Pos2, t: f32, avoid: &[Pos2]) -> Option<f32> {
    let clear = |t: f32| {
        let p = a + (b - a) * t;
        avoid.iter().all(|q| p.distance(*q) >= GUMBALL_CLEAR_PX)
    };
    if clear(t) {
        return Some(t);
    }
    const STEPS: usize = 400;
    (1..=STEPS)
        .flat_map(|i| {
            let d = i as f32 / STEPS as f32;
            [t - d, t + d]
        })
        .filter(|c| (0.0..=1.0).contains(c))
        .find(|c| clear(*c))
}

/// A segment shorter than this on screen cannot hold its number between its marks, so the number
/// moves out from the line.
pub(crate) const LABEL_FIT_PX: f32 = 40.0;
/// How far a number that does not fit moves out from its line, in pixels.
pub(crate) const LABEL_OUT_PX: f32 = 16.0;

/// The dimension of a segment from `a` to `b` on screen, placed below it at [`OFFSET`]. A
/// segment too short for its number moves only the number outwards, so a row of segments still
/// shares one line.
pub(crate) fn place_label(a: Pos2, b: Pos2) -> Option<Placement> {
    let mut marks = place_dimension(a, b, Vec2::new(0.0, 1.0))?;
    if a.distance(b) < LABEL_FIT_PX {
        let mid = Pos2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let away = marks.label - mid;
        let len = away.length();
        if len > f32::EPSILON {
            marks.label += away / len * LABEL_OUT_PX;
        }
    }
    Some(marks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Pos2 {
        Pos2::new(x, y)
    }

    #[test]
    fn a_length_sits_a_fixed_distance_outside_its_object_on_the_side_asked() {
        let below = place_dimension(at(0.0, 0.0), at(100.0, 0.0), Vec2::new(0.0, 1.0)).unwrap();
        assert_eq!(below.line, [at(0.0, OFFSET), at(100.0, OFFSET)]);
        assert_eq!(below.label, at(50.0, OFFSET), "the number sits on the line");
        assert_eq!(
            below.extensions[0][0],
            at(0.0, 0.0),
            "from the object's end"
        );
        let above = place_dimension(at(0.0, 0.0), at(100.0, 0.0), Vec2::new(0.0, -1.0)).unwrap();
        assert_eq!(above.line[0].y, -OFFSET);
    }

    #[test]
    fn a_height_goes_beside_its_end_and_the_ticks_are_oblique() {
        let side = place_dimension(at(0.0, 0.0), at(0.0, 100.0), Vec2::new(-1.0, 0.0)).unwrap();
        assert_eq!(side.line[0].x, -OFFSET);
        let tick = side.ticks[0][1] - side.ticks[0][0];
        assert!((tick.length() - 2.0 * TICK).abs() < 1e-3);
        assert!(
            tick.x.abs() > 0.1 && tick.y.abs() > 0.1,
            "a 45 degree tick, not along the line"
        );
    }

    #[test]
    fn a_dimension_of_one_point_is_none() {
        assert!(place_dimension(at(5.0, 5.0), at(5.0, 5.0), Vec2::new(0.0, 1.0)).is_none());
    }

    #[test]
    fn the_extent_is_the_larger_side_and_small_objects_hide_their_handles() {
        assert_eq!(screen_extent(&[at(0.0, 0.0), at(100.0, 40.0)]), 100.0);
        assert!(shows_handles(80.0));
        assert!(!shows_handles(79.9));
        assert!(!shows_handles(40.0));
        assert_eq!(screen_extent(&[]), 0.0);
    }

    #[test]
    fn a_grip_on_a_gumball_square_slides_along_its_edge_clear_of_it() {
        let (a, b) = (at(0.0, 0.0), at(100.0, 0.0));
        let square = [at(50.0, 0.0)];
        let t = slide_clear(a, b, 0.5, &square).expect("a clear place exists");
        assert!((a + (b - a) * t).distance(square[0]) >= GUMBALL_CLEAR_PX - 1e-3);
        assert!((0.0..=1.0).contains(&t));
        assert_eq!(
            slide_clear(a, b, 0.5, &[at(50.0, 50.0)]),
            Some(0.5),
            "clear stays put"
        );
    }
}

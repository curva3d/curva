//! The camera on its way from one view to another (plan `ui-frame.md` §3, "The camera"): it turns
//! the shorter way round, moves the point it looks at, and zooms by ratio, so zooming feels even.

use curva_kernel::Point;

use crate::Camera;
use crate::camera::{cross, dot};

/// Below this a turn is none, and so near half a turn its axis cannot be told, in radians.
const LEAST_TURN: f64 = 1e-6;

/// As near to straight down as a view is held upright, in radians.
const STRAIGHT: f64 = 1.570;

/// Turns `v` by `angle` round `axis`, of length 1.
fn turned(v: Point, axis: Point, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    let (side, along) = (cross(axis, v), dot(axis, v) * (1.0 - cos));
    std::array::from_fn(|k| v[k] * cos + side[k] * sin + axis[k] * along)
}

/// The one turn that takes the directions `from` to `to`: its axis and its angle.
fn turn_between(from: [Point; 3], to: [Point; 3]) -> (Point, f64) {
    let cos = (0..3).map(|k| dot(from[k], to[k])).sum::<f64>();
    let angle = ((cos - 1.0) / 2.0).clamp(-1.0, 1.0).acos();
    let mut axis = [0.0; 3];
    for k in 0..3 {
        let side = cross(from[k], to[k]);
        axis = std::array::from_fn(|i| axis[i] + side[i]);
    }
    let length = dot(axis, axis).sqrt();
    if angle < LEAST_TURN || length < LEAST_TURN {
        // No turn, or half a turn, which goes round the direction it keeps.
        let kept = |k: &usize| dot(from[*k], to[*k]);
        let axis = (0..3).max_by(|a, b| kept(a).total_cmp(&kept(b)));
        let angle = if angle < LEAST_TURN { 0.0 } else { angle };
        return (from[axis.unwrap_or(2)], angle);
    }
    (axis.map(|side| side / length), angle)
}

impl Camera {
    /// The camera `part` of the way, 0 to 1, from here to `to`. Whether it is flat, and its lens,
    /// are those of `to` at once.
    #[must_use]
    pub fn towards(&self, to: &Self, part: f64) -> Self {
        let mix = |a: f64, b: f64| a + (b - a) * part;
        // How much of the model shows goes evenly, also between a flat view and a deep one.
        let shows = |camera: &Self| camera.distance / camera.focal();
        let ratio = shows(to) / shows(self);
        let mut between = Self {
            target: std::array::from_fn(|k| mix(self.target[k], to.target[k])),
            distance: shows(self) * ratio.powf(part) * to.focal(),
            ..*to
        };
        if to.fixed_axes.is_none() {
            // Upright all the way, so the view can be turned from wherever it is stopped.
            let (yaw, pitch) = self.upright();
            let round = std::f64::consts::TAU;
            let turn = (to.yaw - yaw + round / 2.0).rem_euclid(round) - round / 2.0;
            between.yaw = yaw + turn * part;
            between.pitch = mix(pitch, to.pitch);
        } else {
            let axes = |camera: &Self| {
                let (forward, right, up) = camera.axes();
                [forward, right, up]
            };
            let from = axes(self);
            let (axis, angle) = turn_between(from, axes(to));
            between.fixed_axes = Some(from.map(|v| turned(v, axis, angle * part)));
        }
        between
    }

    /// This camera, stopped on its way to `to`: a view along a fixed direction looks along it, as
    /// it could not be turned upright by hand.
    #[must_use]
    pub fn stopped(&self, to: &Self) -> Self {
        Self {
            fixed_axes: to.fixed_axes,
            ..*self
        }
    }

    /// Its turn round the vertical and its height above the horizon.
    fn upright(&self) -> (f64, f64) {
        let Some([forward, _, up]) = self.fixed_axes else {
            return (self.yaw, self.pitch);
        };
        let pitch = (-forward[2]).clamp(-1.0, 1.0).asin();
        // Straight down or up, what is up on the screen tells the turn.
        let back = if pitch.abs() < STRAIGHT {
            forward
        } else {
            up.map(|side| side * pitch.signum())
        };
        let yaw = (-back[1]).atan2(-back[0]);
        (yaw, pitch.clamp(-STRAIGHT, STRAIGHT))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StandardView;

    fn near(a: Point, b: Point) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    #[test]
    fn it_starts_where_it_was_and_ends_where_it_goes() {
        let deep = Camera::default();
        for view in [StandardView::Top, StandardView::Front, StandardView::Back] {
            let flat = view.camera();
            for (from, to) in [(deep, flat), (flat, deep)] {
                let (start, end) = (from.towards(&to, 0.0), from.towards(&to, 1.0));
                // Looking straight down it starts a hair off, to stay upright.
                let off = curva_kernel::gap(start.forward(), from.forward());
                assert!(off < 1e-3, "{view:?}: {off}");
                let off = curva_kernel::gap(start.axes().2, from.axes().2);
                assert!(off < 1e-3, "{view:?} up: {off}");
                assert!(near(end.forward(), to.forward()), "{view:?}");
                assert!(near(end.axes().2, to.axes().2), "{view:?}");
                assert!((end.distance - to.distance).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn it_turns_the_shorter_way_round_and_zooms_by_ratio() {
        let from = Camera {
            yaw: 3.0,
            distance: 100.0,
            ..Camera::default()
        };
        let to = Camera {
            yaw: -3.0,
            distance: 400.0,
            target: [10.0, 0.0, 0.0],
            ..from
        };
        let half = from.towards(&to, 0.5);
        assert!((half.yaw - std::f64::consts::PI).abs() < 1e-9, "{half:?}");
        assert!((half.distance - 200.0).abs() < 1e-9);
        assert_eq!(half.target, [5.0, 0.0, 0.0]);
    }

    #[test]
    fn half_a_turn_between_two_flat_views_stays_square() {
        let (from, to) = (StandardView::Front.camera(), StandardView::Back.camera());
        let half = from.towards(&to, 0.5);
        let (_, right, up) = half.axes();
        assert!(dot(half.forward(), right).abs() < 1e-9 && dot(right, up).abs() < 1e-9);
        assert!(near(up, [0.0, 0.0, 1.0]), "upright on the way: {up:?}");
    }

    #[test]
    fn stopped_on_the_way_it_can_be_turned_or_looks_along_its_axis() {
        let (deep, top) = (Camera::default(), StandardView::Top.camera());
        let mut back = top.towards(&deep, 0.5).stopped(&deep);
        let before = back.forward();
        back.orbit(50.0, 0.0);
        assert!(!near(back.forward(), before), "it turns");
        let down = deep.towards(&top, 0.5).stopped(&top);
        assert!(near(down.forward(), [0.0, 0.0, -1.0]));
    }
}

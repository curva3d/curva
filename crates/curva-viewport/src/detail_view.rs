//! The camera a layout's detail looks through, the same on screen, worked in and printed (#873).

use crate::camera::LENS_LENGTH;
use crate::{Camera, StandardView};
use curva_document::layouts::{Detail, DetailLook};
use curva_kernel::Point;

/// The steepest view that still has Z up: past it, yaw and pitch cannot hold it.
const STEEPEST: f64 = 1.55;

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

impl Camera {
    /// The camera `detail` looks through, its frame showing `model_height` from bottom to top.
    #[must_use]
    pub fn of_detail(detail: &Detail, model_height: f64) -> Self {
        let view = StandardView::from_key(&detail.projection).unwrap_or(StandardView::Top);
        let mut camera = view.camera();
        if let Some(look) = detail.look {
            camera.lens_length = look.lens.unwrap_or(LENS_LENGTH);
            camera.parallel = detail.scale.is_some();
            camera.look_along(look.direction, look.up);
        }
        camera.show_exactly(detail.target, model_height / 2.0);
        camera
    }

    /// How a detail remembers the way this camera looks, seen from the standard view `view`:
    /// `None` when that is the view's own.
    #[must_use]
    pub fn detail_look(&self, view: StandardView) -> Option<DetailLook> {
        if self.looks_as(&view.camera()) {
            return None;
        }
        Some(DetailLook {
            direction: self.forward(),
            up: self.lens().up,
            lens: (!self.parallel).then_some(self.lens_length),
        })
    }

    /// Whether this camera looks the same way as `other`, through the same lens.
    #[must_use]
    pub fn looks_as(&self, other: &Self) -> bool {
        self.parallel == other.parallel
            && (self.parallel || (self.lens_length - other.lens_length).abs() < 1e-9)
            && curva_kernel::gap(self.forward(), other.forward()) < 1e-9
            && curva_kernel::gap(self.lens().up, other.lens().up) < 1e-9
    }

    /// Looks along `direction` with `up` on the screen, both of length 1 and square. An upright
    /// view is kept as yaw and pitch, so it goes on turning as any other.
    fn look_along(&mut self, direction: Point, up: Point) {
        let pitch = (-direction[2]).clamp(-1.0, 1.0).asin();
        let right = cross(direction, up);
        let upright = right[2].abs() < 1e-6 && up[2] > 0.0 && pitch.abs() < STEEPEST;
        if upright && dot(direction, up).abs() < 1e-6 {
            self.yaw = (-direction[1]).atan2(-direction[0]);
            self.pitch = pitch;
            self.fixed_axes = None;
        } else {
            self.fixed_axes = Some([direction, right, up]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn detail(projection: &str, scale: Option<f64>) -> Detail {
        Detail {
            frame: 1,
            projection: projection.to_owned(),
            target: [1.0, 2.0, 3.0],
            distance: 40.0,
            scale,
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            print_frame: true,
            look: None,
        }
    }

    #[test]
    fn a_turned_view_comes_back_as_it_was() {
        let mut turned = StandardView::Perspective.camera();
        turned.orbit(130.0, -45.0);
        turned.set_lens_length(35.0);
        let mut flat = turned;
        flat.parallel = true;
        for camera in [turned, flat] {
            let mut d = detail("Perspective", camera.parallel.then_some(0.01));
            d.look = camera.detail_look(StandardView::Perspective);
            assert!(d.look.is_some());
            let back = Camera::of_detail(&d, 40.0);
            assert!(back.looks_as(&camera), "{back:?} for {camera:?}");
            assert!(back.fixed_axes.is_none(), "it goes on orbiting");
        }
    }

    #[test]
    fn a_rolled_plan_keeps_its_roll() {
        let mut d = detail("Top", Some(0.01));
        let (s, c) = 0.5_f64.sin_cos();
        d.look = Some(DetailLook {
            direction: [0.0, 0.0, -1.0],
            up: [-s, c, 0.0],
            lens: None,
        });
        let back = Camera::of_detail(&d, 40.0);
        assert!(curva_kernel::gap(back.lens().up, [-s, c, 0.0]) < 1e-12);
        assert_eq!(back.detail_look(StandardView::Top), d.look);
    }

    #[test]
    fn standard_views_need_no_remembering() {
        for view in StandardView::ALL {
            assert_eq!(view.camera().detail_look(view), None, "{view:?}");
        }
        // The document's own idea of each detail's line of sight is the one drawn.
        for (key, scale) in [
            ("Top", Some(0.1)),
            ("Back", Some(0.1)),
            ("Perspective", None),
        ] {
            let d = detail(key, scale);
            let camera = Camera::of_detail(&d, 40.0);
            let (direction, up) = d.line_of_sight();
            assert!(curva_kernel::gap(camera.forward(), direction) < 1e-12);
            assert!(curva_kernel::gap(camera.lens().up, up) < 1e-12);
        }
    }
}

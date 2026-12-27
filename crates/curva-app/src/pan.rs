//! `Pan` in the window (#875): its steps, and the drag that slides a view while it asks.

use crate::*;
use curva_commands::{PAN_PROMPT, PanStep};

/// How many pixels `In` and `Out` move the camera along its view, as Rhino 8 was measured to.
const ALONG: f64 = 50.0;

/// A step sideways or up as a drag in pixels, in a view `height` pixels high: an eighth of it,
/// rounded down, as Rhino 8 was measured to. `None` for a step along the view.
fn step_drag(step: PanStep, height: f64) -> Option<(f64, f64)> {
    let by = (height / 8.0).floor();
    Some(match step {
        PanStep::Left => (-by, 0.0),
        PanStep::Right => (by, 0.0),
        PanStep::Up => (0.0, -by),
        PanStep::Down => (0.0, by),
        PanStep::In | PanStep::Out => return None,
    })
}

/// Moves `camera` one step in a view `height` pixels high.
fn pan_by(camera: &mut curva_viewport::Camera, step: PanStep, height: f64) {
    if let Some((dx, dy)) = step_drag(step, height) {
        camera.pan(dx, dy, height);
        return;
    }
    // As far as a drag of that many pixels would slide the view, but along it.
    let mut slid = *camera;
    slid.pan(ALONG, 0.0, height);
    let far = curva_kernel::gap(slid.target, camera.target);
    let way = if step == PanStep::In { far } else { -far };
    let forward = camera.forward();
    for (at, along) in camera.target.iter_mut().zip(forward) {
        *at += along * way;
    }
}

impl Curva {
    /// Carries out a step of `Pan` in the view worked in: the flat space when one is open.
    pub(crate) fn pan_step(&mut self, step: PanStep) {
        // Inside a detail that is the detail's pane, and its view moves, not the page (Rhino 8).
        let pane = if self.in_flat_space() {
            PERSPECTIVE
        } else {
            self.active
        };
        let height = self.pane_areas[pane].map_or(800.0, |(rect, _)| f64::from(rect.height()));
        pan_by(&mut self.panes[pane].camera, step, height);
    }

    /// While `Pan` asks, a left drag slides the view it began in, and letting go ends the command,
    /// as in Rhino. Returns whether the mouse was used.
    pub(crate) fn pan_mouse(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        let asks = self
            .processor
            .current_request()
            .is_some_and(|request| request.prompt.key == PAN_PROMPT);
        if !asks {
            return false;
        }
        if self.pane_locked(pane) {
            self.note_locked_pane(ui, pane);
            return false;
        }
        let (delta, down, released) = ui.input(|input| {
            (
                input.pointer.delta(),
                input.pointer.primary_down(),
                input.pointer.primary_released(),
            )
        });
        if down && response.is_pointer_button_down_on() {
            self.active = pane;
            let (dx, dy) = (f64::from(delta.x), f64::from(delta.y));
            self.panes[pane].camera.pan(dx, dy, size[1]);
        }
        if released && response.drag_stopped_by(egui::PointerButton::Primary) {
            self.processor.submit(&mut self.doc, "");
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_viewport::StandardView;

    #[test]
    fn steps_move_the_view_as_rhino_does() {
        // Rhino 8 (#875), Top, 465 pixels high showing 22 units: 58 pixels are 2.7441, and 50 along
        // the view 2.3656. Left slides what is seen to the left, so the target goes right.
        let height = 465.0;
        for (step, moved) in [
            (PanStep::Left, [2.7441, 0.0, 0.0]),
            (PanStep::Right, [-2.7441, 0.0, 0.0]),
            (PanStep::Up, [0.0, -2.7441, 0.0]),
            (PanStep::Down, [0.0, 2.7441, 0.0]),
            (PanStep::In, [0.0, 0.0, -2.3656]),
            (PanStep::Out, [0.0, 0.0, 2.3656]),
        ] {
            let mut camera = StandardView::Top.camera();
            camera.show_exactly([0.0; 3], 11.0);
            let from = camera.target;
            pan_by(&mut camera, step, height);
            for axis in 0..3 {
                let got = camera.target[axis] - from[axis];
                assert!(
                    (got - moved[axis]).abs() < 1e-3,
                    "{step:?}: {got} on {axis}"
                );
            }
        }
    }
}

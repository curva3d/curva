//! Scrolling and pinching over a view. A mouse wheel zooms. With the trackpad setting on, two
//! fingers orbit a perspective view and pan a parallel one, Shift and two fingers pan, as Rhino
//! for Mac's "Use two fingers to pan and rotate views" (owner, 5 December 2026, #876). A pinch
//! zooms either way.

use crate::*;

/// How fast a scroll of one point zooms, as the wheel always has.
const SCROLL_ZOOM_SPEED: f64 = 0.002;

/// What a scroll over a view does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScrollMove {
    Zoom,
    Pan,
    Orbit,
}

/// What a scroll does: always zoom with a mouse wheel; with a trackpad, pan with Shift or in a
/// parallel view (as dragging with the right button does), otherwise orbit.
pub(crate) fn scroll_move(trackpad: bool, shift: bool, parallel: bool) -> ScrollMove {
    match (trackpad, shift || parallel) {
        (false, _) => ScrollMove::Zoom,
        (true, true) => ScrollMove::Pan,
        (true, false) => ScrollMove::Orbit,
    }
}

/// The scrolling this frame, in points, as the fingers moved. egui turns scrolling with Shift
/// held into sideways scrolling for its lists, so a trackpad's own movement is read from the
/// events. Scrolling with Ctrl held is a pinch, which egui reports as zooming instead. A line
/// of scrolling is `line` points, a page `height`.
fn finger_scroll(input: &egui::InputState, line: f32, height: f32) -> egui::Vec2 {
    let mut total = egui::Vec2::ZERO;
    for event in &input.events {
        if let egui::Event::MouseWheel {
            unit,
            delta,
            modifiers,
            ..
        } = event
        {
            if modifiers.ctrl || modifiers.command {
                continue;
            }
            total += match unit {
                egui::MouseWheelUnit::Point => *delta,
                egui::MouseWheelUnit::Line => line * *delta,
                egui::MouseWheelUnit::Page => height * *delta,
            };
        }
    }
    total
}

impl Curva {
    /// Scrolling and pinching over pane `pane`, whose rectangle is the response's.
    pub(crate) fn scroll_navigate(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) {
        if !response.hovered() {
            return;
        }
        let trackpad = self.settings.trackpad;
        let height = response.rect.height();
        let line = ui
            .ctx()
            .options(|options| options.input_options.line_scroll_speed);
        let (wheel, fingers, pinch, shift, mouse) = ui.input(|input| {
            (
                input.smooth_scroll_delta,
                finger_scroll(input, line, height),
                input.zoom_delta(),
                input.modifiers.shift,
                input.pointer.hover_pos(),
            )
        });
        let screen = mouse.map(|at| {
            let offset = at - response.rect.min;
            [f64::from(offset.x), f64::from(offset.y)]
        });
        let scroll = if trackpad { fingers } else { wheel };
        let locked = self.pane_view_locked(pane);
        self.say_view_locked_once(
            ui,
            pane,
            locked && (pinch != 1.0 || scroll != egui::Vec2::ZERO),
        );
        if !crate::navigation::pane_camera_may_change(locked) {
            return;
        }
        let camera = &mut self.panes[pane].camera;
        let zoom = |camera: &mut Camera, factor: f64| match screen {
            Some(screen) => camera.zoom_at(factor, screen, size),
            None => camera.zoom(factor),
        };
        // Fingers spreading bring the model nearer, as scrolling up does.
        if pinch != 1.0 {
            zoom(camera, 1.0 / f64::from(pinch));
        }
        let (dx, dy) = (f64::from(scroll.x), f64::from(scroll.y));
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        match scroll_move(trackpad, shift, camera.is_parallel()) {
            ScrollMove::Zoom => zoom(camera, (-dy * SCROLL_ZOOM_SPEED).exp()),
            ScrollMove::Pan => camera.pan(dx, dy, size[1]),
            ScrollMove::Orbit => camera.orbit(dx, dy),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_zooms_and_two_fingers_orbit_or_pan() {
        for shift in [false, true] {
            for parallel in [false, true] {
                assert_eq!(scroll_move(false, shift, parallel), ScrollMove::Zoom);
            }
        }
        assert_eq!(scroll_move(true, false, false), ScrollMove::Orbit);
        assert_eq!(scroll_move(true, true, false), ScrollMove::Pan);
        assert_eq!(scroll_move(true, false, true), ScrollMove::Pan);
    }

    #[test]
    fn shifted_trackpad_scrolling_keeps_its_direction() {
        let mut input = egui::InputState::default();
        input.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 12.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::SHIFT,
        });
        assert_eq!(finger_scroll(&input, 40.0, 500.0), egui::vec2(0.0, 12.0));
        input.events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 40.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::CTRL,
        });
        assert_eq!(finger_scroll(&input, 40.0, 500.0), egui::vec2(0.0, 12.0));
    }
}

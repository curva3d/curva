//! The camera's flight to another view (plan `ui-frame.md` §3): Zoom extents, Home, a standard or a
//! saved view turn, zoom and move there in one go. Only what is drawn is on its way; the view
//! itself is there at once, so commands and the view history never see it half way. Turning,
//! panning or zooming stops the flight and goes on from what is seen.

use crate::*;

/// What a pane showed last, and the flight it is on.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ViewGlide {
    /// The camera drawn last, and the view it stands for.
    last: Option<(Camera, Camera)>,
    /// Where the flight began, and when.
    from: Option<(Camera, f64)>,
}

impl ViewGlide {
    /// Whether it is on its way.
    pub(crate) fn flies(&self) -> bool {
        self.from.is_some()
    }

    /// The camera to draw at `now` for the view `to`, in a flight of `time` seconds.
    fn begin(&mut self, to: Camera, now: f64, time: f32) -> Camera {
        if let Some((shown, was)) = self.last
            && was != to
        {
            self.from = Some((shown, now));
        }
        let shown = match self.from {
            Some((from, since)) if now - since < f64::from(time) => {
                let part = ((now - since) / f64::from(time)) as f32;
                let eased = egui::emath::easing::cubic_in_out(part);
                from.towards(&to, f64::from(eased))
            }
            _ => {
                self.from = None;
                to
            }
        };
        self.last = Some((shown, to));
        shown
    }

    /// The view once the pane is drawn and its mouse handled, given the camera it has now. One the
    /// pointer moved, `steered`, stays where it is; one changed otherwise is where it flies next.
    fn end(&mut self, now: Camera, steered: bool) -> Camera {
        let Some((shown, to)) = self.last else {
            return now;
        };
        if now == shown {
            return to;
        }
        if steered {
            let stopped = now.stopped(&to);
            *self = Self {
                last: Some((stopped, stopped)),
                from: None,
            };
            return stopped;
        }
        now
    }
}

impl Curva {
    /// Draws the views, each on its way to where it goes.
    pub(crate) fn gliding_viewports(
        &mut self,
        ui: &mut egui::Ui,
        area: egui::Rect,
        reach: egui::Rect,
    ) {
        // A sheet is moved by its own rules, and a benchmark turns the view itself.
        let glides = self.open_layout().is_none() && self.benchmark.is_none();
        let time = if glides {
            ui_kit::motion(ui_kit::VIEW_TIME)
        } else {
            0.0
        };
        let now = ui.input(|input| input.time);
        for pane in &mut self.panes {
            pane.camera = pane.glide.begin(pane.camera, now, time);
        }
        self.viewports(ui, area, reach);
        let steered = ui.input(|input| {
            input.pointer.any_down()
                || input.smooth_scroll_delta != egui::Vec2::ZERO
                || input.zoom_delta() != 1.0
        });
        for pane in &mut self.panes {
            pane.camera = pane.glide.end(pane.camera, steered);
        }
        if self.panes.iter().any(|pane| pane.glide.flies()) {
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(distance: f64) -> Camera {
        let mut camera = Camera::default();
        camera.distance = distance;
        camera
    }

    #[test]
    fn a_view_flies_there_and_is_there_at_once_for_the_rest() {
        let mut glide = ViewGlide::default();
        assert_eq!(glide.begin(at(100.0), 0.0, 1.0), at(100.0), "no flight in");
        assert_eq!(glide.end(at(100.0), false), at(100.0));
        // Another view is asked for between two frames.
        assert_eq!(glide.begin(at(400.0), 1.0, 1.0).distance, 100.0);
        let half = glide.begin(at(400.0), 1.5, 1.0);
        assert!((half.distance - 200.0).abs() < 1e-6, "{half:?}");
        assert_eq!(glide.end(half, false), at(400.0), "the view is there");
        assert_eq!(glide.begin(at(400.0), 2.0, 1.0), at(400.0));
        assert!(!glide.flies());
    }

    #[test]
    fn the_pointer_stops_the_flight_and_takes_over_from_there() {
        let mut glide = ViewGlide::default();
        glide.begin(at(100.0), 0.0, 1.0);
        glide.begin(at(400.0), 1.0, 1.0);
        let half = glide.begin(at(400.0), 1.5, 1.0);
        let mut turned = half;
        turned.orbit(20.0, 0.0);
        assert_eq!(glide.end(turned, true), turned);
        assert_eq!(glide.begin(turned, 1.6, 1.0), turned);
        assert!(!glide.flies());
    }

    #[test]
    fn with_no_time_it_is_there_at_once() {
        let mut glide = ViewGlide::default();
        glide.begin(at(100.0), 0.0, 0.0);
        assert_eq!(glide.begin(at(400.0), 1.0, 0.0), at(400.0));
        assert!(!glide.flies());
    }
}

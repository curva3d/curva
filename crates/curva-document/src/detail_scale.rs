//! A detail's scale: a detail with no scale of its own (`scale` unset) follows its saved view's
//! scale (see [`Document::detail_as_drawn`]); a scale set by hand makes it its own, and
//! [`Document::detail_from_view`] gives it back to the view. When a view's scale changes, each
//! detail that follows it keeps the model it shows: its frame is resized about its centre, so the
//! frame stays where it was. One undo step for each change.

use crate::Document;
use curva_kernel::{Curve, Point};

impl Document {
    /// Gives a detail back to its view's scale: its own scale is dropped, and its frame is resized
    /// about its centre to the view's scale, so the model it shows stays the same size. False when
    /// there is no such detail, it has no view, or its view is not a flat one.
    pub fn detail_from_view(&mut self, frame: u64) -> bool {
        let Some((_, detail)) = self.detail_of(frame) else {
            return false;
        };
        let Some(view_id) = detail.view else {
            return false;
        };
        let Some(own) = detail.scale else {
            return true;
        };
        let Some(view) = self.effective_view(view_id) else {
            return false;
        };
        if view.kind == "Perspective" {
            return false;
        }
        let to = view.scale.unwrap_or(crate::view_placement::DEFAULT_SCALE);
        self.styles_edit(|doc| {
            doc.change_detail(frame, |d| d.scale = None);
            doc.resize_frame(frame, own, to);
        });
        true
    }

    /// Resizes the frames of the details that follow saved view `view` when its scale changes from
    /// `old` to `new` (each `None` meaning the default). Called inside the scale change's undo step.
    pub(crate) fn resize_following_frames(
        &mut self,
        view: u64,
        old: Option<f64>,
        new: Option<f64>,
    ) {
        let from = old.unwrap_or(crate::view_placement::DEFAULT_SCALE);
        let to = new.unwrap_or(crate::view_placement::DEFAULT_SCALE);
        if (from - to).abs() < f64::EPSILON || from <= 0.0 || to <= 0.0 {
            return;
        }
        let frames: Vec<u64> = self
            .state
            .layouts
            .iter()
            .flat_map(|layout| layout.details.iter())
            .filter(|d| d.view == Some(view) && d.scale.is_none())
            .map(|d| d.frame)
            .collect();
        for frame in frames {
            self.resize_frame(frame, from, to);
        }
    }

    /// Scales a frame's outline about its centre by `to / from`, keeping its id and layer.
    fn resize_frame(&mut self, frame: u64, from: f64, to: f64) {
        let Some(Curve::Polyline { points, closed }) = self
            .state
            .objects
            .iter()
            .find(|o| o.id == frame)
            .and_then(|o| o.shape.curve())
            .cloned()
        else {
            return;
        };
        let Some((low, high)) = bounds(&points) else {
            return;
        };
        let centre = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
        let ratio = to / from;
        let scaled: Vec<Point> = points
            .iter()
            .map(|p| {
                [
                    centre[0] + (p[0] - centre[0]) * ratio,
                    centre[1] + (p[1] - centre[1]) * ratio,
                    p[2],
                ]
            })
            .collect();
        if let Ok(curve) = Curve::polyline(scaled, closed) {
            self.replace(frame, curve);
        }
    }
}

/// The low and high corners of a set of points, or None when there are none.
fn bounds(points: &[Point]) -> Option<(Point, Point)> {
    let first = points.first()?;
    Some(points.iter().fold((*first, *first), |(low, high), p| {
        (
            [low[0].min(p[0]), low[1].min(p[1]), 0.0],
            [high[0].max(p[0]), high[1].max(p[1]), 0.0],
        )
    }))
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::{Detail, DrawnLayout, paper_size};
    use crate::views::SavedView;
    use curva_kernel::Curve;

    fn view(name: &str, scale: Option<f64>) -> SavedView {
        let mut saved: SavedView = serde_json::from_value(serde_json::json!({
            "name": name, "kind": "Top", "target": [0.0, 0.0, 0.0], "yaw": 0.0, "pitch": 0.0,
            "distance": 10.0, "parallel": true,
        }))
        .unwrap();
        saved.scale = scale;
        saved
    }

    /// A sheet with a 100 mm square frame, and a detail on `view` with the given own scale.
    fn sheet_with_detail(doc: &mut Document, view: u64, scale: Option<f64>) -> (u64, u64) {
        let sheet = doc.add_layout("S".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [10.0, 10.0, 0.0],
                    [110.0, 10.0, 0.0],
                    [110.0, 110.0, 0.0],
                    [10.0, 110.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.set_space(None);
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 100.0,
                scale,
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
                view: Some(view),
            },
        );
        (sheet, frame)
    }

    fn frame_centre(doc: &Document, frame: u64) -> [f64; 2] {
        let object = doc.state().objects.iter().find(|o| o.id == frame).unwrap();
        let Curve::Polyline { points, .. } = object.shape.curve().unwrap().clone() else {
            panic!("a polyline");
        };
        let (low, high) = super::bounds(&points).unwrap();
        [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0]
    }

    fn frame_width(doc: &Document, frame: u64) -> f64 {
        let object = doc.state().objects.iter().find(|o| o.id == frame).unwrap();
        let Curve::Polyline { points, .. } = object.shape.curve().unwrap().clone() else {
            panic!("a polyline");
        };
        let (low, high) = super::bounds(&points).unwrap();
        high[0] - low[0]
    }

    #[test]
    fn a_detail_with_no_scale_follows_its_view_and_an_own_scale_does_not() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", Some(0.02)));
        let plan = doc.saved_view("Plan").unwrap().id;
        let (_, follower) = sheet_with_detail(&mut doc, plan, None);
        let (_, own) = sheet_with_detail(&mut doc, plan, Some(0.01));
        assert_eq!(doc.detail_of(follower).unwrap().1.scale, None);
        let before = frame_centre(&doc, follower);
        assert!(doc.set_view_scale(plan, Some(0.05)));
        let drawn = doc.detail_as_drawn(doc.detail_of(follower).unwrap().1);
        assert_eq!(
            drawn.scale,
            Some(0.05),
            "the follower takes the view's scale"
        );
        assert_eq!(doc.detail_of(own).unwrap().1.scale, Some(0.01));
        assert_eq!(
            doc.detail_as_drawn(doc.detail_of(own).unwrap().1).scale,
            Some(0.01),
            "an own scale does not follow"
        );
        assert_eq!(
            frame_centre(&doc, follower),
            before,
            "the frame stays centred"
        );
        assert!((frame_width(&doc, follower) - 100.0 * 0.05 / 0.02).abs() < 1e-9);
    }

    #[test]
    fn the_effective_scale_is_the_details_own_or_its_views() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", Some(0.02)));
        let plan = doc.saved_view("Plan").unwrap().id;
        let (_, follower) = sheet_with_detail(&mut doc, plan, None);
        let (_, own) = sheet_with_detail(&mut doc, plan, Some(0.01));
        let detail = |doc: &Document, frame: u64| doc.detail_of(frame).unwrap().1.clone();
        assert_eq!(doc.detail_scale(&detail(&doc, follower)), Some(0.02));
        assert_eq!(doc.detail_scale(&detail(&doc, own)), Some(0.01));
        assert!(doc.set_view_scale(plan, Some(0.05)));
        assert_eq!(
            doc.detail_scale(&detail(&doc, follower)),
            Some(0.05),
            "the follower takes the view's new scale"
        );
        assert_eq!(
            doc.detail_scale(&detail(&doc, own)),
            Some(0.01),
            "an own scale does not change with the view"
        );
    }

    #[test]
    fn from_view_gives_a_hand_set_scale_back_to_the_view() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", Some(0.02)));
        let plan = doc.saved_view("Plan").unwrap().id;
        let (_, frame) = sheet_with_detail(&mut doc, plan, Some(0.01));
        assert!(doc.detail_from_view(frame));
        assert_eq!(doc.detail_of(frame).unwrap().1.scale, None);
        assert_eq!(
            doc.detail_as_drawn(doc.detail_of(frame).unwrap().1).scale,
            Some(0.02),
            "from view restores following"
        );
        assert!((frame_width(&doc, frame) - 200.0).abs() < 1e-9);
        assert!(doc.undo(), "from view is one undo step");
        assert_eq!(doc.detail_of(frame).unwrap().1.scale, Some(0.01));
    }

    /// The scale a detail reads from a drawn layout, by its frame.
    fn drawn_scale(drawn: &DrawnLayout, frame: u64) -> Option<f64> {
        drawn
            .as_layout()
            .details
            .iter()
            .find(|d| d.frame == frame)
            .unwrap()
            .scale
    }

    #[test]
    fn a_drawn_layout_follows_its_view_and_the_stored_layout_is_not_written_back() {
        let mut doc = Document::default();
        doc.save_view(view("Plan", Some(0.02)));
        let plan = doc.saved_view("Plan").unwrap().id;
        let (sheet, follower) = sheet_with_detail(&mut doc, plan, None);
        let (own_sheet, own) = sheet_with_detail(&mut doc, plan, Some(0.01));
        // (a) a detail with no scale of its own draws at its view's scale, and follows a change.
        let stored = doc.layout(sheet).unwrap().clone();
        let drawn = doc.layout_as_drawn(&stored);
        assert_eq!(drawn_scale(&drawn, follower), Some(0.02));
        assert!(doc.set_view_scale(plan, Some(0.01)));
        let redrawn = doc.layout_as_drawn(doc.layout(sheet).unwrap());
        assert_eq!(drawn_scale(&redrawn, follower), Some(0.01));
        // (c) a detail with its own scale keeps it.
        let own_drawn = doc.layout_as_drawn(doc.layout(own_sheet).unwrap());
        assert_eq!(drawn_scale(&own_drawn, own), Some(0.01));
        // (d) the stored layout is unchanged: the follower still stores no scale of its own.
        assert_eq!(doc.layout(sheet).unwrap().details[0].scale, None);
        let before = doc.layout(sheet).unwrap().clone();
        let _ = doc.layout_as_drawn(&before);
        assert_eq!(
            doc.layout(sheet).unwrap(),
            &before,
            "drawing writes nothing back"
        );
    }
}

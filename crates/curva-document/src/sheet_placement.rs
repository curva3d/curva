//! Placing a view on a sheet, and the Duplicates of a sheet (spec `layouts-and-views-panels.md`
//! §3 and §4). A view can sit on several sheets (the owner's answer of 26 November 2026); each
//! marker points to one of its placements. Duplicate copies a sheet with its title block and its
//! annotation but no details; Duplicate with views keeps the details and gives each a copy of its view.

use super::free_space::USUAL_SCALE;
use super::layouts::{Detail, DetailLook};
use super::{Document, SavedView, Shape};

/// A view placed on a sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The frame's object id.
    pub frame: u64,
    /// Paper per model length; `None` for a view with depth.
    pub scale: Option<f64>,
    /// Whether that is smaller than the view's own scale, so that it fits the sheet.
    pub smaller: bool,
}

/// Why a view was not placed on a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// There is no view with that id.
    NoView,
    /// There is no layout with that id.
    NoLayout,
    /// The frame is not an object on that layout, or already frames a detail there.
    NoFrame,
    /// No clear space on the sheet fits the view's frame at its scale.
    NoSpace,
}

impl Document {
    /// Puts a saved view on a layout as a detail framed by `frame`, an object on that layout, and
    /// links the detail to the view. The detail takes the view's camera, scale, display, hidden
    /// layers and lock, as a view made from a detail does (see `detail_views_on_open`).
    pub fn place_view_on_layout(
        &mut self,
        view: u64,
        layout: u64,
        frame: u64,
    ) -> Result<(), PlaceError> {
        let saved: SavedView = self.view_by_id(view).cloned().ok_or(PlaceError::NoView)?;
        if !self.state.layouts.iter().any(|l| l.id == layout) {
            return Err(PlaceError::NoLayout);
        }
        let on_layout = self
            .state
            .objects
            .iter()
            .any(|o| o.id == frame && o.space == Some(layout));
        let framed = self
            .state
            .layouts
            .iter()
            .any(|l| l.id == layout && l.details.iter().any(|d| d.frame == frame));
        if !on_layout || framed {
            return Err(PlaceError::NoFrame);
        }
        self.add_detail(
            layout,
            Detail {
                frame,
                projection: standard_projection(&saved.kind).to_owned(),
                target: saved.target,
                distance: saved.distance,
                scale: saved.scale,
                display: saved.display.clone().unwrap_or_else(|| "Shaded".to_owned()),
                locked: saved.locked,
                hidden_layers: saved.hidden_layers.clone().unwrap_or_default(),
                look: look_of(&saved),
            },
        );
        self.state.detail_views.insert(frame, view);
        // A mark shows the sheet number of its view, so every mark follows: this view's, and the
        // view that was on this frame before, if it was another.
        self.redraw_section_marks();
        Ok(())
    }

    /// Places a saved view on a sheet: with its middle at `middle`, a point of the paper in the
    /// layout's units, when that spot is free, else in the first free space (see
    /// [`Self::placing_on`]). `shows` is the width and height of the model it shows, in
    /// millimetres. It keeps its own scale, or takes the next smaller one that fits; a flat view
    /// that was never given one starts at 1:100. Nothing is changed when it fails.
    pub fn place_view_in_free_space(
        &mut self,
        view: u64,
        layout: u64,
        middle: Option<[f64; 2]>,
        shows: Option<[f64; 2]>,
    ) -> Result<Placed, PlaceError> {
        let saved = self.view_by_id(view).ok_or(PlaceError::NoView)?;
        let scale = saved
            .scale
            .filter(|scale| *scale > 0.0)
            .or(saved.parallel.then_some(USUAL_SCALE));
        let unit = self
            .layout(layout)
            .ok_or(PlaceError::NoLayout)?
            .unit
            .millimetres();
        let placing = self
            .placing_on(layout, shows, scale, middle)
            .ok_or(PlaceError::NoSpace)?;
        let ([x, y], [w, h]) = (placing.corner, placing.size.map(|side| side / unit));
        let corners = vec![
            [x, y, 0.0],
            [x + w, y, 0.0],
            [x + w, y + h, 0.0],
            [x, y + h, 0.0],
        ];
        let outline = curva_kernel::Curve::polyline(corners, true);
        let outline = outline.map_err(|_| PlaceError::NoFrame)?;
        let space = self.space();
        self.set_space(Some(layout));
        let frame = self.add_shape(Shape::Curve(outline));
        self.set_space(space);
        self.place_view_on_layout(view, layout, frame)?;
        self.change_detail(frame, |detail| detail.scale = placing.scale);
        Ok(Placed {
            frame,
            scale: placing.scale,
            smaller: placing.smaller,
        })
    }

    /// Duplicate: a copy of a sheet with its title block and annotation but no details, so the
    /// copy's views are placed by hand. A view may sit on several sheets (owner, 26 November 2026).
    /// Returns the copy's id.
    pub fn duplicate_sheet(&mut self, layout: u64, name: String) -> Option<u64> {
        let (copy, _) = self.copy_layout_frames(layout, name)?;
        let frames: Vec<u64> = self.layout(copy)?.details.iter().map(|d| d.frame).collect();
        self.state
            .objects
            .retain(|o| o.space != Some(copy) || !frames.contains(&o.id));
        if let Some(found) = self.state.layouts.iter_mut().find(|l| l.id == copy) {
            found.details.clear();
        }
        Some(copy)
    }

    /// Duplicate with views: a copy of a sheet with its details, and for each detail that shows a
    /// view, a copy of that view ("<name> copy") which the copy's detail shows. Details with their
    /// own camera stay so. Returns the copy's id.
    pub fn duplicate_sheet_with_views(&mut self, layout: u64, name: String) -> Option<u64> {
        let (copy, copied) = self.copy_layout_frames(layout, name)?;
        let details = self.layout(layout)?.details.clone();
        for detail in details {
            let (Some(&frame), Some(&view_id)) = (
                copied.get(&detail.frame),
                self.state.detail_views.get(&detail.frame),
            ) else {
                continue;
            };
            let Some(mut view) = self.view_by_id(view_id).cloned() else {
                continue;
            };
            view.id = 0;
            view.name = self.free_view_name(&format!("{} copy", view.name));
            let name = view.name.clone();
            self.save_view(view);
            if let Some(new_id) = self.saved_view(&name).map(|v| v.id) {
                self.state.detail_views.insert(frame, new_id);
            }
        }
        Some(copy)
    }
}

/// The standard view a detail looks from for a view of this kind: a plan is Top, a section or an
/// elevation is Front, and the standard keys stay as they are. A view's own turn is its look.
fn standard_projection(kind: &str) -> &str {
    match kind {
        "Plan" | "Parallel" => "Top",
        kind if kind.contains("Section") || kind.contains("Elevation") => "Front",
        other => other,
    }
}

/// The look a detail takes from its view: the view's own, or else its camera's axes, so a turned
/// section or elevation shows as it was turned.
fn look_of(view: &SavedView) -> Option<DetailLook> {
    view.look.or_else(|| {
        let [forward, _, up] = view.axes?;
        DetailLook::new(forward, up, view.lens)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shape;
    use crate::layouts::paper_size;
    use curva_kernel::Curve;

    fn sheet(doc: &mut Document, name: &str) -> u64 {
        doc.add_layout(name.to_owned(), paper_size("A3").unwrap(), true)
    }

    /// An object on the sheet, for a detail's frame.
    fn frame_on(doc: &mut Document, layout: u64) -> u64 {
        doc.set_space(Some(layout));
        let line = Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap();
        let id = doc.add_shape(Shape::Curve(line));
        doc.set_space(None);
        id
    }

    fn view(doc: &mut Document, name: &str) -> u64 {
        doc.save_view(SavedView {
            shadows: None,
            id: 0,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 5.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: Some(0.02),
            look: None,
            display: None,
        });
        doc.saved_view(name).unwrap().id
    }

    /// The owner's answer of 26 November 2026: a view can sit on several layouts, each marker
    /// pointing to one of its placements.
    #[test]
    fn a_view_can_sit_on_several_sheets() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        let plan = view(&mut doc, "Plan");
        let fa = frame_on(&mut doc, a);
        let fb = frame_on(&mut doc, b);
        assert_eq!(doc.place_view_on_layout(plan, a, fa), Ok(()));
        assert_eq!(doc.place_view_on_layout(plan, b, fb), Ok(()));
        assert_eq!(doc.detail_view(fa).unwrap().name, "Plan");
        assert_eq!(doc.detail_view(fb).unwrap().name, "Plan");
        assert_eq!(doc.sheets_using_view(plan), vec![a, b]);
    }

    #[test]
    fn a_frame_must_be_on_the_sheet_and_free() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        let elsewhere = frame_on(&mut doc, b);
        let plan = view(&mut doc, "Plan");
        assert_eq!(
            doc.place_view_on_layout(plan, a, elsewhere),
            Err(PlaceError::NoFrame)
        );
        assert_eq!(
            doc.place_view_on_layout(99, a, elsewhere),
            Err(PlaceError::NoView)
        );
    }

    #[test]
    fn duplicate_drops_the_details_and_keeps_the_sheet() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let fa = frame_on(&mut doc, a);
        let plan = view(&mut doc, "Plan");
        doc.place_view_on_layout(plan, a, fa).unwrap();
        let copy = doc.duplicate_sheet(a, "A copy".to_owned()).unwrap();
        assert!(doc.layout(copy).unwrap().details.is_empty());
        assert_eq!(doc.layout(a).unwrap().details.len(), 1);
        assert_eq!(doc.sheets_using_view(plan), vec![a]);
    }

    #[test]
    fn duplicate_with_views_gives_each_detail_a_copy_of_its_view() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let fa = frame_on(&mut doc, a);
        let plan = view(&mut doc, "Plan");
        doc.place_view_on_layout(plan, a, fa).unwrap();
        let copy = doc
            .duplicate_sheet_with_views(a, "A copy".to_owned())
            .unwrap();
        let new_frame = doc.layout(copy).unwrap().details[0].frame;
        assert_ne!(new_frame, fa);
        assert_eq!(doc.detail_view(new_frame).unwrap().name, "Plan copy");
        assert_eq!(doc.detail_view(fa).unwrap().name, "Plan");
        assert_eq!(doc.sheets_using_view(plan), vec![a]);
    }
}

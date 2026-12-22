//! Placing a view on a sheet, and the Duplicates of a sheet (spec `layouts-and-views-panels.md`
//! §3 and §4). One view sits on one sheet, so placing a view that is already placed is refused
//! and the caller offers Duplicate instead. Duplicate copies a sheet with its title block and its
//! annotation but no details; Duplicate with views keeps the details and gives each a copy of its view.

use super::layouts::Detail;
use super::{Document, SavedView};

/// Why a view was not placed on a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// There is no view with that id.
    NoView,
    /// There is no layout with that id.
    NoLayout,
    /// The frame is not an object on that layout, or already frames a detail there.
    NoFrame,
    /// The view is already on these layouts; Duplicate it to place a copy.
    AlreadyPlaced(Vec<u64>),
}

/// The projection a detail draws a view of `kind` with: a section or elevation looks from the
/// front and a plan from the top, turned by the view's own look.
fn projection_of(kind: &str) -> &str {
    match kind {
        "Section" | "Elevation" => "Front",
        "Parallel" | "Plan" => "Top",
        other => other,
    }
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
        let placed = self.sheets_using_view(view);
        if !placed.is_empty() {
            return Err(PlaceError::AlreadyPlaced(placed));
        }
        self.add_detail(
            layout,
            Detail {
                frame,
                projection: projection_of(&saved.kind).to_owned(),
                target: saved.target,
                distance: saved.distance,
                scale: saved.scale,
                display: saved.display.clone().unwrap_or_else(|| "Shaded".to_owned()),
                locked: saved.locked,
                hidden_layers: saved.hidden_layers.clone().unwrap_or_default(),
                look: saved.look,
            },
        );
        self.state.detail_views.insert(frame, view);
        Ok(())
    }

    /// Duplicate: a copy of a sheet with its title block and annotation but no details, since a
    /// view sits on one sheet only. Returns the copy's id.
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

    #[test]
    fn a_view_is_placed_on_one_sheet_only() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        let plan = view(&mut doc, "Plan");
        let fa = frame_on(&mut doc, a);
        let fb = frame_on(&mut doc, b);
        assert_eq!(doc.place_view_on_layout(plan, a, fa), Ok(()));
        assert_eq!(doc.detail_view(fa).unwrap().name, "Plan");
        assert_eq!(doc.sheets_using_view(plan), vec![a]);
        assert_eq!(
            doc.place_view_on_layout(plan, b, fb),
            Err(PlaceError::AlreadyPlaced(vec![a]))
        );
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

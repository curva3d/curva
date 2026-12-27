//! Placing a view on a sheet, and the Duplicates of a sheet (spec `layouts-and-views-panels.md`
//! §3 and §4, and the owner's answer of 26 November 2026). A view may sit on several sheets, and the
//! Views panel lists every one it is on. A plain copy of a sheet keeps its details, each showing the
//! same view; Duplicate with views also gives each detail a copy of its view.

use super::free_space::{Placing, USUAL_SCALE};
use super::layouts::Detail;
use super::{Document, SavedView};
use curva_kernel::Curve;

/// Why a view was not placed on a sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// There is no view with that id.
    NoView,
    /// There is no layout with that id.
    NoLayout,
    /// The frame is not an object on that layout, or already frames a detail there.
    NoFrame,
    /// There is no room for the view on the sheet at any scale.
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
        self.add_new_detail(
            layout,
            Detail {
                crop: None,
                frame,
                projection: saved.kind.clone(),
                target: saved.target,
                distance: saved.distance,
                scale: saved.scale,
                display: saved.display.clone().unwrap_or_else(|| "Shaded".to_owned()),
                locked: saved.locked,
                hidden_layers: Vec::new(),
                look: saved.look,
            },
        );
        self.state.detail_views.insert(frame, view);
        Ok(())
    }

    /// Places a saved view on `layout` in the first free space that holds it (see `placing_on`): a rectangle
    /// drawn there is its frame, and a detail framed by it takes the view at the scale that fits. `middle` puts it at
    /// a point of the paper when that spot is free, and `shows` is the model's width and height in millimetres if
    /// known. Returns where it went.
    pub fn place_view_in_free_space(
        &mut self,
        view: u64,
        layout: u64,
        middle: Option<[f64; 2]>,
        shows: Option<[f64; 2]>,
    ) -> Result<Placing, PlaceError> {
        let saved: SavedView = self.view_by_id(view).cloned().ok_or(PlaceError::NoView)?;
        let unit = self
            .layout(layout)
            .ok_or(PlaceError::NoLayout)?
            .unit
            .millimetres();
        let own = (saved.kind != "Perspective").then(|| saved.scale.unwrap_or(USUAL_SCALE));
        let place = self
            .placing_on(layout, shows, own, middle)
            .ok_or(PlaceError::NoSpace)?;
        let [x, y] = place.corner;
        let [w, h] = place.size.map(|side| side / unit);
        let corners = vec![
            [x, y, 0.0],
            [x + w, y, 0.0],
            [x + w, y + h, 0.0],
            [x, y + h, 0.0],
        ];
        let curve = Curve::polyline(corners, true).map_err(|_| PlaceError::NoFrame)?;
        let frame = self.add_on_sheet(layout, curve);
        self.add_new_detail(
            layout,
            Detail {
                crop: None,
                frame,
                projection: saved.kind.clone(),
                target: saved.target,
                distance: saved.distance,
                scale: place.scale,
                display: saved.display.clone().unwrap_or_else(|| "Shaded".to_owned()),
                locked: saved.locked,
                hidden_layers: saved.hidden_layers.clone().unwrap_or_default(),
                look: saved.look,
            },
        );
        self.state.detail_views.insert(frame, view);
        Ok(place)
    }

    /// Adds a curve to `layout`, as an object on that sheet, without changing the sheet being worked on.
    fn add_on_sheet(&mut self, layout: u64, curve: Curve) -> u64 {
        let before = self.space;
        self.space = Some(layout);
        let id = self.add(curve);
        self.space = before;
        id
    }

    /// A copy of a sheet with its title block and annotation but no details. Returns the copy's id.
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
    use crate::layouts::{PaperUnit, paper_size};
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
            crop: None,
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
            section_cut: None,
        });
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn a_view_placed_in_free_space_takes_its_own_place_and_the_next_is_beside_it() {
        let mut doc = Document::default();
        let layout = sheet(&mut doc, "A");
        let first = view(&mut doc, "Plan one");
        let second = view(&mut doc, "Plan two");
        let a = doc
            .place_view_in_free_space(first, layout, None, Some([80.0, 60.0]))
            .unwrap();
        let b = doc
            .place_view_in_free_space(second, layout, None, Some([80.0, 60.0]))
            .unwrap();
        assert_ne!(a.corner, b.corner);
        assert!(a.scale.is_some());
        assert_eq!(doc.sheets_using_view(first), vec![layout]);
        assert_eq!(doc.sheets_using_view(second), vec![layout]);
    }

    #[test]
    fn a_view_is_placed_on_several_sheets() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        let plan = view(&mut doc, "Plan");
        let fa = frame_on(&mut doc, a);
        let fb = frame_on(&mut doc, b);
        assert_eq!(doc.place_view_on_layout(plan, a, fa), Ok(()));
        assert_eq!(doc.detail_view(fa).unwrap().name, "Plan");
        assert_eq!(doc.sheets_using_view(plan), vec![a]);
        assert_eq!(doc.place_view_on_layout(plan, b, fb), Ok(()));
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

    #[test]
    fn a_view_may_sit_on_several_sheets_and_each_is_listed() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let b = sheet(&mut doc, "B");
        let fa = frame_on(&mut doc, a);
        let fb = frame_on(&mut doc, b);
        let plan = view(&mut doc, "Plan");
        doc.place_view_on_layout(plan, a, fa).unwrap();
        doc.place_view_on_layout(plan, b, fb).unwrap();
        let mut sheets = doc.sheets_using_view(plan);
        sheets.sort_unstable();
        let mut both = vec![a, b];
        both.sort_unstable();
        assert_eq!(sheets, both);
    }

    #[test]
    fn a_plain_copy_keeps_each_detail_showing_the_same_view() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let fa = frame_on(&mut doc, a);
        let plan = view(&mut doc, "Plan");
        doc.place_view_on_layout(plan, a, fa).unwrap();
        let copy = doc.copy_layout(a, "A copy".to_owned()).unwrap();
        assert_eq!(doc.details_on(copy).len(), 1);
        let new_frame = doc.layout(copy).unwrap().details[0].frame;
        assert_eq!(doc.detail_view(new_frame).unwrap().name, "Plan");
        // One view on two sheets: both count as placing it.
        assert_eq!(doc.sheets_using_view(plan).len(), 2);
    }

    #[test]
    fn deleting_a_sheet_keeps_its_views_and_takes_off_their_placement() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let fa = frame_on(&mut doc, a);
        let plan = view(&mut doc, "Plan");
        doc.place_view_on_layout(plan, a, fa).unwrap();
        doc.delete_layout(a);
        assert!(doc.saved_view("Plan").is_some());
        assert!(doc.sheets_using_view(plan).is_empty());
    }

    #[test]
    fn a_view_dropped_on_a_sheet_goes_in_the_middle_at_its_own_scale() {
        let mut doc = Document::default();
        let a = sheet(&mut doc, "A");
        let plan = view(&mut doc, "Plan");
        let size = doc.layout(a).unwrap().size;
        let middle = [size[0] / 2.0, size[1] / 2.0];
        doc.place_view_in_free_space(plan, a, Some(middle), None)
            .unwrap();
        assert_eq!(doc.layout(a).unwrap().details.len(), 1);
        assert_eq!(doc.sheets_using_view(plan), vec![a]);
    }

    #[test]
    fn a_view_dropped_on_a_row_goes_to_the_first_free_space_at_its_own_scale() {
        let mut doc = Document::default();
        // A 297 by 210 mm sheet: the first 80 by 60 mm frame sits 10 mm from the left and 10 mm
        // below the top, and the next one 10 mm to its right.
        let a = doc.add_layout_sized("A-101".to_owned(), [297.0, 210.0], PaperUnit::Millimetres);
        let first = view(&mut doc, "Plan one");
        let second = view(&mut doc, "Plan two");
        let one = doc.place_view_in_free_space(first, a, None, None).unwrap();
        assert_eq!(one.corner, [10.0, 140.0]);
        assert_eq!(one.scale, Some(0.02));
        let two = doc.place_view_in_free_space(second, a, None, None).unwrap();
        assert_eq!(two.corner, [100.0, 140.0]);
    }
}

impl Document {
    /// `copy_layout`, also giving the copy of each object on the layout by its old id: the copy
    /// of a detail's frame is what its copied detail shows.
    pub(crate) fn copy_layout_frames(
        &mut self,
        id: u64,
        name: String,
    ) -> Option<(u64, std::collections::BTreeMap<u64, u64>)> {
        let index = self.state.layouts.iter().position(|l| l.id == id)?;
        let copy = self.state.next_layout;
        self.state.next_layout += 1;
        let mut layout = self.state.layouts[index].clone();
        layout.id = copy;
        layout.name = name;
        // No two sheets have the same number.
        layout.user_text.remove(crate::layout_folders::NUMBER);
        self.state.layouts.insert(index + 1, layout);
        let on_it: Vec<crate::Object> = self
            .state
            .objects
            .iter()
            .filter(|o| o.space == Some(id))
            .map(|o| crate::Object::clone(o))
            .collect();
        let mut renamed = std::collections::BTreeMap::new();
        for mut object in on_it {
            renamed.insert(object.id, self.state.next_id);
            object.id = self.state.next_id;
            self.state.next_id += 1;
            object.space = Some(copy);
            self.state.objects.push(std::sync::Arc::new(object));
        }
        // The copy's details follow the copies of their frames.
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == copy) {
            layout
                .details
                .retain_mut(|detail| match renamed.get(&detail.frame) {
                    Some(frame) => {
                        detail.frame = *frame;
                        true
                    }
                    None => false,
                });
        }
        Some((copy, renamed))
    }
}

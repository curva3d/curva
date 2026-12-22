//! Placing a view on a sheet, and the Duplicates of a sheet (spec `layouts-and-views-panels.md`
//! §3 and §4). One view sits on one sheet, so placing a view that is already placed is refused
//! and the caller offers Duplicate instead. Duplicate copies a sheet with its title block and its
//! annotation but no details; Duplicate with views keeps the details and gives each a copy of its view.

use super::layouts::{Detail, DetailLook};
use super::{Document, SavedView, Shape};

/// Paper millimetres kept clear round the sheet's edge, and between a new frame and the others.
const MARGIN_MM: f64 = 10.0;
const GAP_MM: f64 = 5.0;
/// How far apart the candidate spots are tried, in paper millimetres.
const STEP_MM: f64 = 10.0;
/// The shares of a view's full frame tried in turn when it does not fit: the full frame, then
/// smaller ones at the same scale, which crop what the view shows.
const FIT_FACTORS: [f64; 6] = [1.0, 0.75, 0.5, 0.35, 0.25, 0.1];

/// A view placed on a sheet: its frame, and whether the frame is smaller than the view's full
/// size, so the view is cropped at its own scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The frame's object id.
    pub frame: u64,
    /// True when the frame was made smaller than the view's full size to fit the free space.
    pub cropped: bool,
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
    /// The view is already on these layouts; Duplicate it to place a copy.
    AlreadyPlaced(Vec<u64>),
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
        let placed = self.sheets_using_view(view);
        if !placed.is_empty() {
            return Err(PlaceError::AlreadyPlaced(placed));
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
        Ok(())
    }

    /// Places a saved view on a sheet in the first clear space that fits its frame, or at `near`
    /// (the frame's lower left corner, in layout units) when that spot is clear. The frame's
    /// height is the model height the view shows, its distance, at its scale; its width is four
    /// to three of that. A view with no scale (a perspective) gets 80 by 60 millimetres. Refused
    /// when the view is already placed, since Duplicate makes a copy for another sheet, or when no
    /// clear space fits. Returns the frame's id; nothing is changed when it fails.
    pub fn place_view_in_free_space(
        &mut self,
        view: u64,
        layout: u64,
        near: Option<[f64; 2]>,
    ) -> Result<Placed, PlaceError> {
        let saved = self.view_by_id(view).cloned().ok_or(PlaceError::NoView)?;
        let sheet = self.layout(layout).ok_or(PlaceError::NoLayout)?;
        let placed = self.sheets_using_view(view);
        if !placed.is_empty() {
            return Err(PlaceError::AlreadyPlaced(placed));
        }
        let (paper, mm) = (sheet.size, sheet.unit.millimetres());
        let (width_mm, height_mm) = frame_size_mm(&saved);
        // The full frame first; when no clear space holds it, a smaller frame at the same scale,
        // so the view is cropped rather than rescaled.
        for fit in FIT_FACTORS {
            let size = [width_mm * fit / mm, height_mm * fit / mm];
            let Some([x, y]) = near
                .filter(|corner| self.clear_spot(layout, *corner, size, paper, mm))
                .or_else(|| self.first_clear_spot(layout, size, paper, mm))
            else {
                continue;
            };
            let outline = curva_kernel::Curve::polyline(
                vec![
                    [x, y, 0.0],
                    [x + size[0], y, 0.0],
                    [x + size[0], y + size[1], 0.0],
                    [x, y + size[1], 0.0],
                ],
                true,
            )
            .map_err(|_| PlaceError::NoFrame)?;
            self.set_space(Some(layout));
            let frame = self.add_shape(Shape::Curve(outline));
            self.set_space(None);
            self.place_view_on_layout(view, layout, frame)?;
            return Ok(Placed {
                frame,
                cropped: fit < 1.0,
            });
        }
        Err(PlaceError::NoSpace)
    }

    /// Whether a frame of `size` at `corner` lies inside the margins and clear of every detail's
    /// frame by the gap.
    fn clear_spot(
        &self,
        layout: u64,
        corner: [f64; 2],
        size: [f64; 2],
        paper: [f64; 2],
        mm: f64,
    ) -> bool {
        let (margin, gap) = (MARGIN_MM / mm, GAP_MM / mm);
        let [x, y] = corner;
        let inside = x >= margin
            && y >= margin
            && x + size[0] <= paper[0] - margin
            && y + size[1] <= paper[1] - margin;
        inside
            && self.details_on(layout).iter().all(|(_, [low, high])| {
                x + size[0] + gap <= low[0]
                    || high[0] + gap <= x
                    || y + size[1] + gap <= low[1]
                    || high[1] + gap <= y
            })
    }

    /// The first clear spot reading from the top left of the sheet, row by row.
    fn first_clear_spot(
        &self,
        layout: u64,
        size: [f64; 2],
        paper: [f64; 2],
        mm: f64,
    ) -> Option<[f64; 2]> {
        let (margin, step) = (MARGIN_MM / mm, STEP_MM / mm);
        let mut y = paper[1] - margin - size[1];
        while y >= margin {
            let mut x = margin;
            while x + size[0] <= paper[0] - margin {
                if self.clear_spot(layout, [x, y], size, paper, mm) {
                    return Some([x, y]);
                }
                x += step;
            }
            y -= step;
        }
        None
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

/// The frame's size on the paper, in millimetres: its height is the model height the view shows
/// (its distance) at its scale, and it is four to three wide. A view with no scale gets 80 by 60.
fn frame_size_mm(view: &SavedView) -> (f64, f64) {
    match view.scale {
        Some(scale) if scale > 0.0 && view.distance > 0.0 => {
            let height = view.distance * scale;
            (height * 4.0 / 3.0, height)
        }
        _ => (80.0, 60.0),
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

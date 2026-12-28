//! Where saved views are placed on layouts (spec `layouts-and-views-panels.md` §2.2 and §6 item 2):
//! a view placed on a layout is a detail on that layout that shows it. A view can sit on several
//! layouts.

use crate::layouts::{Detail, Layout, PaperUnit, flat_view_axes};
use crate::{Document, SavedView};
use curva_kernel::{Curve, Point};

/// The scale a flat view is placed at when it has none of its own: 1:100 (paper length per model length).
/// Kept: a view with no scale still places, at 1:100, as before.
pub(crate) const DEFAULT_SCALE: f64 = 0.01;

/// The gap a placed view's frame keeps around the model's extent, in millimetres.
const FRAME_MARGIN_MM: f64 = 5.0;

/// The title block's size in its own units, as `TitleBlock` draws it: 180 wide and 36 tall, in
/// millimetres for ISO and in an ANSI block 6.25 inches wide.
const BLOCK_WIDE: f64 = 180.0;
const BLOCK_TALL: f64 = 36.0;

/// The room on a sheet a placed view's frame may take, in sheet units: the usable area inside the
/// margins, the title block's corner (bottom right), and the sheet's millimetres per unit.
struct Room {
    usable: [[f64; 2]; 2],
    zone: [[f64; 2]; 2],
    sheet_mm: f64,
}

/// The room left on `layout`, where the title block goes in its standard corner.
fn room_on(layout: &Layout) -> Room {
    let sheet_mm = layout.unit.millimetres();
    let ansi = layout.unit == PaperUnit::Inches;
    let (left, other) = if ansi { (12.7, 12.7) } else { (20.0, 10.0) };
    let [w, h] = layout.size;
    let (left, other) = (left / sheet_mm, other / sheet_mm);
    let block_unit = (if ansi { 6.25 * 25.4 / BLOCK_WIDE } else { 1.0 }) / sheet_mm;
    Room {
        usable: [[left, other], [w - other, h - other]],
        zone: [
            [w - other - BLOCK_WIDE * block_unit, other],
            [w - other, other + BLOCK_TALL * block_unit],
        ],
        sheet_mm,
    }
}

/// The plane a view looks at, as (across, up): its own axes when it has them, else its standard
/// view's, else the model's X and Y.
fn view_plane(view: &SavedView) -> (Point, Point) {
    if let Some([_, right, up]) = view.axes {
        return (right, up);
    }
    match flat_view_axes(&view.kind) {
        Some((forward, up)) => (cross(forward, up), up),
        None => ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
    }
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The scale a view's placed detail takes: its own, or 1:100; `None` for a perspective view, which
/// has none.
fn placed_scale(view: &SavedView) -> Option<f64> {
    (view.kind != "Perspective").then(|| view.scale.unwrap_or(DEFAULT_SCALE))
}

/// The slots a placed view's frame can take, as fractions of the sheet's width and height (low x,
/// low y, high x, high y): the four quarters of the sheet's margins, top left first, then top right,
/// bottom left and bottom right.
const SLOTS: [[f64; 4]; 4] = [
    [0.1, 0.1, 0.5, 0.5],
    [0.5, 0.1, 0.9, 0.5],
    [0.1, 0.5, 0.5, 0.9],
    [0.5, 0.5, 0.9, 0.9],
];

/// Two rectangles (low corner, high corner) that overlap inside, not just touch along an edge.
fn overlaps(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> bool {
    a[0][0] < b[1][0] && b[0][0] < a[1][0] && a[0][1] < b[1][1] && b[0][1] < a[1][1]
}

impl Document {
    /// The sheets the saved view `view` is placed on, in sheet order, each with its number as the
    /// sheet has it (empty when it has none). Empty for a view that is not placed.
    #[must_use]
    pub fn view_placement(&self, view: u64) -> Vec<(u64, String)> {
        self.sheets_showing(view)
            .into_iter()
            .filter_map(|sheet| {
                let layout = self.layout(sheet)?;
                Some((sheet, layout.number().unwrap_or_default().to_owned()))
            })
            .collect()
    }

    /// Every saved view's placements in one call, as (view id, placements), oldest view first. The
    /// Views panel reads its rows from this, as it reads `view_folder_list`.
    #[must_use]
    pub fn view_placement_list(&self) -> Vec<(u64, Vec<(u64, String)>)> {
        self.views
            .iter()
            .map(|view| (view.id, self.view_placement(view.id)))
            .collect()
    }

    /// The first free slot on `sheet`: one not overlapping the frame of any detail on it. `None`
    /// when the sheet is missing or every slot is taken.
    fn first_free_slot(&self, sheet: u64) -> Option<[[f64; 2]; 2]> {
        let [width, height] = self.layout(sheet)?.size;
        let taken: Vec<[[f64; 2]; 2]> = self
            .details_on(sheet)
            .into_iter()
            .map(|(_, extent)| extent)
            .collect();
        SLOTS
            .iter()
            .map(|[x0, y0, x1, y1]| [[x0 * width, y0 * height], [x1 * width, y1 * height]])
            .find(|slot| taken.iter().all(|other| !overlaps(*slot, *other)))
    }

    /// The model's extent in the view's plane, in millimetres, as (across, up): the view's crop when
    /// it has one, else the bounds of every model object. `[0, 0]` when there is nothing to see.
    fn view_extent_mm(&self, view: &SavedView) -> [f64; 2] {
        if let Some(crop) = view.crop {
            return [crop.max[0] - crop.min[0], crop.max[1] - crop.min[1]];
        }
        let (right, up) = view_plane(view);
        match self.model_bounds_in_plane(right, up) {
            Some((low, high)) => {
                let model_mm = self.state().unit.millimetres();
                [(high[0] - low[0]) * model_mm, (high[1] - low[1]) * model_mm]
            }
            None => [0.0; 2],
        }
    }

    /// The low and high corners of every model object's bounds in the plane of `right` and `up`,
    /// as (across, up) in model units. `None` when there is no model object to bound.
    fn model_bounds_in_plane(&self, right: Point, up: Point) -> Option<([f64; 2], [f64; 2])> {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for object in self.state().objects.iter().filter(|o| o.space.is_none()) {
            let Some((lo, hi)) = object.shape.bounds() else {
                continue;
            };
            for x in [lo[0], hi[0]] {
                for y in [lo[1], hi[1]] {
                    for z in [lo[2], hi[2]] {
                        let corner = [x, y, z];
                        let across = dot(corner, right);
                        let above = dot(corner, up);
                        low = [low[0].min(across), low[1].min(above)];
                        high = [high[0].max(across), high[1].max(above)];
                    }
                }
            }
        }
        (low[0] <= high[0]).then_some((low, high))
    }

    /// The model point a placed flat view's detail is centred on: the middle of what the view
    /// shows, its crop when it has one, else the model's extent, in the view's plane. Its depth
    /// is the view's own target's. `None` when there is nothing to centre on.
    fn placed_centre(&self, view: &SavedView) -> Option<Point> {
        let (right, up) = view_plane(view);
        let (low, high) = match view.crop {
            Some(crop) => {
                let model_mm = self.state().unit.millimetres();
                (
                    [crop.min[0] / model_mm, crop.min[1] / model_mm],
                    [crop.max[0] / model_mm, crop.max[1] / model_mm],
                )
            }
            None => self.model_bounds_in_plane(right, up)?,
        };
        let across = (low[0] + high[0]) / 2.0;
        let above = (low[1] + high[1]) / 2.0;
        let normal = cross(right, up);
        let depth = dot(view.target, normal);
        Some([
            right[0] * across + up[0] * above + normal[0] * depth,
            right[1] * across + up[1] * above + normal[1] * depth,
            right[2] * across + up[2] * above + normal[2] * depth,
        ])
    }

    /// The first free rectangle a placed view's frame of `size` (sheet units) can take on `sheet`:
    /// inside the usable area, clear of the title block and of every detail. `None` when none is
    /// free.
    fn free_frame(&self, sheet: u64, room: &Room, size: [f64; 2]) -> Option<[[f64; 2]; 2]> {
        let [[ux0, uy0], [ux1, uy1]] = room.usable;
        let [fw, fh] = size;
        let extents: Vec<[[f64; 2]; 2]> = self
            .details_on(sheet)
            .into_iter()
            .map(|(_, extent)| extent)
            .collect();
        [
            [[ux0, uy1 - fh], [ux0 + fw, uy1]],
            [[ux1 - fw, uy1 - fh], [ux1, uy1]],
            [[ux0, uy0], [ux0 + fw, uy0 + fh]],
            [[ux1 - fw, uy0], [ux1, uy0 + fh]],
        ]
        .into_iter()
        .find(|rect| {
            ux1 - ux0 >= fw
                && uy1 - uy0 >= fh
                && !overlaps(*rect, room.zone)
                && extents.iter().all(|other| !overlaps(*rect, *other))
        })
    }

    /// The scale a placed view's frame would fit `sheet` at, when its frame at the view's own scale
    /// does not fit the sheet's usable area (inside the margins). `None` when it fits, when either
    /// is missing, or for a perspective view, which has no scale. The scale is rounded down to a
    /// whole denominator, so the frame at it fits.
    #[must_use]
    pub fn view_fit_scale(&self, view: u64, sheet: u64) -> Option<f64> {
        let saved = self.effective_view(view)?;
        let layout = self.layout(sheet)?;
        let scale = placed_scale(&saved)?;
        let room = room_on(layout);
        let [[ux0, uy0], [ux1, uy1]] = room.usable;
        let avail = [(ux1 - ux0) * room.sheet_mm, (uy1 - uy0) * room.sheet_mm];
        let extent = self.view_extent_mm(&saved);
        let fit = (0..2)
            .filter(|&k| extent[k] > 0.0)
            .map(|k| (avail[k] - 2.0 * FRAME_MARGIN_MM) / extent[k])
            .fold(f64::INFINITY, f64::min);
        (scale > fit).then(|| 1.0 / (1.0 / fit.max(1e-9)).ceil())
    }

    /// Places the saved view `view` on `sheet`: a detail on the sheet that shows it, at the view's
    /// scale and from its viewpoint. Its frame is the model's extent (or the view's crop) at the
    /// view's scale plus a margin, in the first free place clear of the title block; a frame too big
    /// for the sheet is still placed, at the usable corner, at the same scale (see
    /// [`Self::view_fit_scale`] for the scale that would fit). A perspective view keeps the old
    /// quarter slots. Returns the frame's id. `None`, and nothing changes, when there is no such view
    /// or sheet or no free place is left. The caller makes the one undo step.
    pub fn place_view(&mut self, view: u64, sheet: u64) -> Option<u64> {
        let saved = self.effective_view(view)?;
        let rect = match placed_scale(&saved) {
            Some(scale) => {
                let layout = self.layout(sheet)?;
                let room = room_on(layout);
                let sheet_mm = room.sheet_mm;
                let extent = self.view_extent_mm(&saved);
                let size = extent.map(|side| (side * scale + 2.0 * FRAME_MARGIN_MM) / sheet_mm);
                match self.free_frame(sheet, &room, size) {
                    Some(rect) => rect,
                    // Too big for the sheet: at the usable corner, which is the note's case.
                    None if size[0] > room.usable[1][0] - room.usable[0][0]
                        || size[1] > room.usable[1][1] - room.usable[0][1] =>
                    {
                        let [[ux0, _], [_, uy1]] = room.usable;
                        [[ux0, uy1 - size[1]], [ux0 + size[0], uy1]]
                    }
                    None => return None,
                }
            }
            None => self.first_free_slot(sheet)?,
        };
        let [[x0, y0], [x1, y1]] = rect;
        let outline = Curve::polyline(
            vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
            true,
        )
        .ok()?;
        let previous = self.space();
        self.set_space(Some(sheet));
        let frame = self.add(outline);
        self.set_space(previous);
        let flat = saved.kind != "Perspective";
        // A flat detail frames the middle of what the view shows; the view itself keeps its target.
        let target = if flat {
            self.placed_centre(&saved).unwrap_or(saved.target)
        } else {
            saved.target
        };
        self.add_detail(
            sheet,
            Detail {
                frame,
                projection: saved.kind.clone(),
                target,
                distance: saved.distance,
                scale: flat.then(|| saved.scale.unwrap_or(DEFAULT_SCALE)),
                display: if flat { "Wireframe" } else { "Shaded" }.to_owned(),
                locked: false,
                hidden_layers: saved.hidden_layers.clone().unwrap_or_default(),
                look: None,
                view: Some(view),
            },
        );
        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use crate::layouts::paper_size;
    use crate::{Document, SavedView};

    fn view(name: &str) -> SavedView {
        SavedView {
            shows_above: false,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: [1_000.0, 2_000.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10_000.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: Some(0.02),
            section_cut: None,
            depends_on: None,
        }
    }

    #[test]
    fn a_view_on_a_sheet_gives_its_number_and_an_unplaced_view_gives_none() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        doc.save_view(view("Loose"));
        let plan = doc.saved_view("Plan").unwrap().id;
        let loose = doc.saved_view("Loose").unwrap().id;
        let sheet = doc.add_layout("Ground".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_layout_text(sheet, crate::layout_folders::NUMBER, "A-101");
        doc.place_view(plan, sheet).expect("the view is placed");
        assert_eq!(doc.view_placement(plan), vec![(sheet, "A-101".to_owned())]);
        assert!(doc.view_placement(loose).is_empty());
        let listed = doc.view_placement_list();
        assert!(listed.contains(&(plan, vec![(sheet, "A-101".to_owned())])));
        assert!(listed.contains(&(loose, Vec::new())));
    }

    #[test]
    fn a_view_on_two_sheets_lists_both_and_each_placement_takes_a_free_slot() {
        let mut doc = Document::default();
        doc.save_view(view("Plan"));
        let plan = doc.saved_view("Plan").unwrap().id;
        let first = doc.add_layout("One".to_owned(), paper_size("A3").unwrap(), true);
        let second = doc.add_layout("Two".to_owned(), paper_size("A3").unwrap(), true);
        doc.place_view(plan, first).unwrap();
        doc.place_view(plan, second).unwrap();
        doc.place_view(plan, first).unwrap();
        let sheets: Vec<u64> = doc
            .view_placement(plan)
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        assert_eq!(sheets, vec![first, second]);
        let on_first = doc.details_on(first);
        assert_eq!(on_first.len(), 2);
        let (a, b) = (on_first[0].1, on_first[1].1);
        assert!(
            a[1][0] <= b[0][0] || b[1][0] <= a[0][0] || a[1][1] <= b[0][1] || b[1][1] <= a[0][1]
        );
    }

    #[test]
    fn a_placed_flat_view_is_centred_on_the_middle_of_the_model_it_shows() {
        use curva_kernel::Curve;
        let mut doc = Document::default();
        doc.set_unit(crate::Unit::Metres, false);
        // A 4 by 3 m rectangle from 0, 0 in the model.
        let outline = Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [4.0, 0.0, 0.0],
                [4.0, 3.0, 0.0],
                [0.0, 3.0, 0.0],
            ],
            true,
        )
        .unwrap();
        doc.add(outline);
        doc.save_view(view("Plan"));
        doc.save_view(view("Loose"));
        let plan = doc.saved_view("Plan").unwrap().id;
        let loose = doc.saved_view("Loose").unwrap().id;
        let sheet = doc.add_layout("Ground".to_owned(), paper_size("A3").unwrap(), true);
        doc.place_view(plan, sheet).expect("the view is placed");
        let (detail, _) = doc.details_on(sheet).remove(0);
        assert!((detail.target[0] - 2.0).abs() < 1e-9, "{:?}", detail.target);
        assert!((detail.target[1] - 1.5).abs() < 1e-9, "{:?}", detail.target);
        // The view itself keeps its own target.
        assert_eq!(
            doc.saved_view("Plan").unwrap().target,
            [1_000.0, 2_000.0, 0.0]
        );
        // A later placement does not move the detail already on the sheet.
        doc.place_view(loose, sheet)
            .expect("the second view is placed");
        let details = doc.details_on(sheet);
        let first = details
            .iter()
            .find(|(d, _)| d.view == Some(plan))
            .expect("the first detail is still there");
        assert!((first.0.target[0] - 2.0).abs() < 1e-9);
        assert!((first.0.target[1] - 1.5).abs() < 1e-9);
    }
}

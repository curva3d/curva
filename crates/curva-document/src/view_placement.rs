//! Where saved views are placed on layouts (spec `layouts-and-views-panels.md` §2.2 and §6 item 2):
//! a view placed on a layout is a detail on that layout that shows it. A view can sit on several
//! layouts.

use crate::Document;
use crate::layouts::Detail;
use curva_kernel::Curve;

/// The scale a flat view is placed at when it has none of its own: 1:100 (paper length per model length).
const DEFAULT_SCALE: f64 = 0.01;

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

    /// Places the saved view `view` on `sheet`: a detail on the sheet that shows it, at the view's
    /// scale and from its viewpoint, framed in the sheet's first free slot. Returns the frame's id.
    /// `None`, and nothing changes, when there is no such view or sheet or no free slot is left. The
    /// caller makes the one undo step.
    pub fn place_view(&mut self, view: u64, sheet: u64) -> Option<u64> {
        let saved = self.view_by_id(view)?.clone();
        let [[x0, y0], [x1, y1]] = self.first_free_slot(sheet)?;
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
        self.add_detail(
            sheet,
            Detail {
                frame,
                projection: saved.kind.clone(),
                target: saved.target,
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

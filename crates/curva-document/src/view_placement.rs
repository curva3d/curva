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
}

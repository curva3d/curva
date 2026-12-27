//! Revision clouds: a cloud drawn round a box or round points, with a small triangle carrying its
//! revision's number. Each cloud is one annotation object, of the kind `Cloud`, on its sheet. A
//! cloud belongs to the revision it was drawn for, and an issued revision takes no new clouds.

use crate::Document;
use crate::State;
use crate::annotation::{Annotation, Text, TextAlign};
use crate::doc_revisions::DocRevision;
use crate::shape::AnnotationDrawing;
use curva_kernel::{Curve, KernelError, Point};
use serde::{Deserialize, Serialize};

/// The size of one scallop as a share of the box's smaller side, and its least size in paper units.
const SCALLOP_SHARE: f64 = 0.08;
const MIN_SCALLOP: f64 = 1.0;
/// The triangle's side, as a number of scallops.
const TRIANGLE_SCALLOPS: f64 = 4.0;

/// A revision cloud as drawn: its points in order, the number of its revision, and the style of
/// its number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CloudMark {
    /// The corners, in order; the cloud closes back to the first.
    pub points: Vec<[f64; 2]>,
    /// The revision's number, shown in the triangle.
    pub number: String,
    /// The annotation style the number is drawn in.
    pub style: u64,
}

/// The parts a cloud draws: its scallops, its triangle, and the number in the triangle.
pub(crate) struct CloudParts {
    pub arcs: Vec<Curve>,
    pub triangle: Curve,
    pub text: Text,
}

/// The parts of a cloud round `points`, in order, with its number.
///
/// # Errors
/// Returns the plain-words reason when the outline or the triangle cannot be made.
pub(crate) fn cloud_parts(
    points: &[[f64; 2]],
    number: &str,
    style: u64,
) -> Result<CloudParts, String> {
    let low = [
        points.iter().map(|p| p[0]).fold(f64::MAX, f64::min),
        points.iter().map(|p| p[1]).fold(f64::MAX, f64::min),
    ];
    let high = [
        points.iter().map(|p| p[0]).fold(f64::MIN, f64::max),
        points.iter().map(|p| p[1]).fold(f64::MIN, f64::max),
    ];
    let scallop = ((high[0] - low[0]).min(high[1] - low[1]) * SCALLOP_SHARE).max(MIN_SCALLOP);
    let arcs = polygon_outline(points, scallop).map_err(|_| "The cloud could not be drawn.")?;
    // The triangle sits just above the top right corner, with the number in it.
    let size = scallop * TRIANGLE_SCALLOPS;
    let base = high[1] + scallop;
    let triangle = Curve::polyline(
        vec![
            p3([high[0] - size, base]),
            p3([high[0], base]),
            p3([high[0] - size / 2.0, base + size * 0.87]),
        ],
        true,
    )
    .map_err(|_| "The cloud's triangle could not be drawn.")?;
    let text = Text {
        content: number.to_owned(),
        origin: p3([high[0] - size / 2.0, base + size * 0.35]),
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: size * 0.4,
        font: None,
        align: TextAlign::Centre,
        style,
    };
    Ok(CloudParts {
        arcs,
        triangle,
        text,
    })
}

impl CloudMark {
    /// The cloud moved by a transform: its points go through it, and the number keeps its style.
    #[must_use]
    pub fn placed(&self, m: &[[f64; 4]; 4]) -> Self {
        let points = self
            .points
            .iter()
            .map(|p| {
                let q: Point = std::array::from_fn(|k| p[0] * m[0][k] + p[1] * m[1][k] + m[3][k]);
                [q[0], q[1]]
            })
            .collect();
        Self {
            points,
            number: self.number.clone(),
            style: self.style,
        }
    }
}

/// The curves of a cloud's outline and triangle, for picking and outlines.
#[must_use]
pub fn cloud_curves(mark: &CloudMark) -> Vec<Curve> {
    match cloud_parts(&mark.points, &mark.number, mark.style) {
        Ok(parts) => {
            let mut curves = parts.arcs;
            curves.push(parts.triangle);
            curves
        }
        Err(_) => Vec::new(),
    }
}

/// What a cloud draws on its sheet: its arcs, its triangle and the number in the triangle.
#[must_use]
pub fn cloud_drawing(mark: &CloudMark) -> AnnotationDrawing {
    let Ok(parts) = cloud_parts(&mark.points, &mark.number, mark.style) else {
        return AnnotationDrawing::default();
    };
    let fills = crate::shape::text_glyphs(&parts.text);
    // The arcs are one curve, so a DXF writes the outline as one polyline with its arcs.
    let outline = match Curve::compound(parts.arcs.clone()) {
        Ok(curve) => vec![curve],
        Err(_) => parts.arcs,
    };
    let mut lines = outline;
    lines.push(parts.triangle);
    lines.extend(fills.iter().flatten().cloned());
    AnnotationDrawing { lines, fills }
}

impl Document {
    /// Draws a revision cloud round the box `low` to `high` on the sheet `layout`, for the revision
    /// `number`, which must be in the list and not issued. Returns the cloud's object id.
    ///
    /// # Errors
    /// Returns the plain-words reason when the sheet or the revision is missing, the revision is
    /// issued, or the box has no width or height.
    pub fn add_revision_cloud(
        &mut self,
        layout: u64,
        low: [f64; 2],
        high: [f64; 2],
        number: &str,
    ) -> Result<u64, String> {
        if high[0] - low[0] <= 0.0 || high[1] - low[1] <= 0.0 {
            return Err("A cloud needs a box with some width and height.".to_owned());
        }
        let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
        self.add_revision_cloud_round(layout, &corners, number)
    }

    /// Draws a revision cloud round a closed outline of points on the sheet `layout`, in order, for
    /// the revision `number` (in the list and not issued). Returns the cloud's object id.
    ///
    /// # Errors
    /// Returns the plain-words reason when the sheet or the revision is missing, the revision is
    /// issued, there are fewer than three points, or two neighbouring points are the same.
    pub fn add_revision_cloud_round(
        &mut self,
        layout: u64,
        points: &[[f64; 2]],
        number: &str,
    ) -> Result<u64, String> {
        if self.layout(layout).is_none() {
            return Err("A revision cloud goes on a sheet.".to_owned());
        }
        self.draw_cloud(Some(layout), points, number)
    }

    /// Draws a revision cloud round points in the view the active viewport shows. It belongs to
    /// that view, so it shows only where the view does, and it counts for each sheet with a detail
    /// showing the view.
    ///
    /// # Errors
    /// Returns the plain-words reason when no view is shown, or the cloud's points or revision are
    /// not valid.
    pub fn add_revision_cloud_in_active_view(
        &mut self,
        points: &[[f64; 2]],
        number: &str,
    ) -> Result<u64, String> {
        let Some(view) = self.active_view() else {
            return Err("A cloud in a view needs a view to be shown.".to_owned());
        };
        let id = self.draw_cloud(None, points, number)?;
        self.set_annotation_view(id, Some(view));
        for sheet in self.sheets_showing_view(view) {
            self.refresh_sheet_revisions(sheet);
        }
        Ok(id)
    }

    /// The sheets with a detail showing a view.
    #[must_use]
    pub fn sheets_showing_view(&self, view: u64) -> Vec<u64> {
        self.state
            .layouts
            .iter()
            .filter(|l| {
                l.details
                    .iter()
                    .any(|d| self.state.detail_views.get(&d.frame) == Some(&view))
            })
            .map(|l| l.id)
            .collect()
    }

    /// Draws a cloud on `sheet`, or in the model for a view to take (`None`), after the checks for
    /// its revision and points.
    fn draw_cloud(
        &mut self,
        sheet: Option<u64>,
        points: &[[f64; 2]],
        number: &str,
    ) -> Result<u64, String> {
        let number = number.trim();
        if !self.document_revisions().iter().any(|r| r.number == number) {
            return Err(format!("There is no revision {number}."));
        }
        if self.revision_is_issued(number) {
            return Err(format!(
                "Revision {number} is issued, so it takes no new clouds."
            ));
        }
        let n = points.len();
        if n < 3 {
            return Err("A cloud round points needs at least three of them.".to_owned());
        }
        if (0..n).any(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            (b[0] - a[0]).hypot(b[1] - a[1]) <= 1e-9
        }) {
            return Err("Two corners of the cloud are the same point.".to_owned());
        }
        let style = self.current_annotation_style();
        let mark = CloudMark {
            points: points.to_vec(),
            number: number.to_owned(),
            style,
        };
        cloud_parts(&mark.points, &mark.number, style)?;
        let before = self.space;
        self.space = sheet;
        let id = self.add_annotation(Annotation::Cloud(mark));
        self.space = before;
        self.state.revision_clouds.insert(id, number.to_owned());
        if let Some(layout) = sheet {
            self.refresh_sheet_revisions(layout);
        }
        Ok(id)
    }

    /// The revision a cloud belongs to, by its object id.
    #[must_use]
    pub fn revision_of_cloud(&self, id: u64) -> Option<&str> {
        self.state.revision_clouds.get(&id).map(String::as_str)
    }

    /// Ticks a revision for a sheet by hand, or takes the tick away. A ticked revision shows in the
    /// sheet's revision table even with no cloud on the sheet.
    ///
    /// # Errors
    /// Returns the plain-words reason when the sheet or the revision is missing.
    pub fn set_revision_ticked(
        &mut self,
        layout: u64,
        number: &str,
        ticked: bool,
    ) -> Result<(), String> {
        let number = number.trim();
        if self.layout(layout).is_none() {
            return Err("Revisions are ticked on a sheet.".to_owned());
        }
        if !self.document_revisions().iter().any(|r| r.number == number) {
            return Err(format!("There is no revision {number}."));
        }
        let empty = {
            let list = self.state.sheet_ticks.entry(layout).or_default();
            list.retain(|n| n.as_str() != number);
            if ticked {
                list.push(number.to_owned());
            }
            list.is_empty()
        };
        if empty {
            self.state.sheet_ticks.remove(&layout);
        }
        self.refresh_sheet_revisions(layout);
        Ok(())
    }

    /// Hides, or shows again, the clouds of the revisions older than a sheet's latest. Returns
    /// whether the sheet exists.
    pub fn set_hide_old_clouds(&mut self, layout: u64, hide: bool) -> bool {
        if self.layout(layout).is_none() {
            return false;
        }
        if hide {
            self.state.old_clouds_hidden.insert(layout);
        } else {
            self.state.old_clouds_hidden.remove(&layout);
        }
        self.refresh_sheet_revisions(layout);
        true
    }

    /// Whether a sheet hides the clouds of its older revisions.
    #[must_use]
    pub fn hides_old_clouds(&self, layout: u64) -> bool {
        self.state.old_clouds_hidden.contains(&layout)
    }

    /// Brings a sheet up to date with its revisions: its title block's `Revision` text is its latest
    /// revision, and with the hide switch on, the clouds of older revisions are hidden (marked
    /// hidden, which every view and print respects).
    pub(crate) fn refresh_sheet_revisions(&mut self, layout: u64) {
        let latest = sheet_latest(&self.state, layout).map(|r| r.number.clone());
        let latest_place = latest.as_ref().and_then(|number| {
            self.state
                .document_revisions
                .iter()
                .position(|r| &r.number == number)
        });
        let hide = self.state.old_clouds_hidden.contains(&layout);
        let places: Vec<(u64, usize)> = self
            .state
            .revision_clouds
            .iter()
            .filter_map(|(id, number)| {
                let place = self
                    .state
                    .document_revisions
                    .iter()
                    .position(|r| &r.number == number)?;
                Some((*id, place))
            })
            .collect();
        for (id, place) in places {
            let hidden = hide && latest_place.is_some_and(|latest| place < latest);
            for object in self
                .state
                .objects
                .iter_mut()
                .filter(|o| o.id == id && o.space == Some(layout))
            {
                object.hidden = hidden;
            }
        }
        if let (Some(number), Some(sheet)) = (
            latest,
            self.state.layouts.iter_mut().find(|l| l.id == layout),
        ) {
            sheet.user_text.insert("Revision".to_owned(), number);
        }
    }
}

/// The revisions shown on a sheet, in the list's order: those with a cloud on the sheet and those
/// ticked for it by hand.
#[must_use]
pub fn sheet_revision_rows(state: &State, layout: u64) -> Vec<&DocRevision> {
    let clouded: std::collections::BTreeSet<&str> = state
        .revision_clouds
        .iter()
        .filter(|(id, _)| {
            // On the sheet itself, or in a view that a detail on the sheet shows.
            let on_sheet = state
                .objects
                .iter()
                .any(|o| o.id == **id && o.space == Some(layout));
            let through_view = state.annotation_views.get(id).is_some_and(|view| {
                state.layouts.iter().any(|l| {
                    l.id == layout
                        && l.details
                            .iter()
                            .any(|d| state.detail_views.get(&d.frame) == Some(view))
                })
            });
            on_sheet || through_view
        })
        .map(|(_, number)| number.as_str())
        .collect();
    let ticked: &[String] = state
        .sheet_ticks
        .get(&layout)
        .map_or(&[][..], Vec::as_slice);
    state
        .document_revisions
        .iter()
        .filter(|r| clouded.contains(r.number.as_str()) || ticked.contains(&r.number))
        .collect()
}

/// The latest of a sheet's revisions: the last of [`sheet_revision_rows`].
#[must_use]
pub fn sheet_latest(state: &State, layout: u64) -> Option<&DocRevision> {
    sheet_revision_rows(state, layout).last().copied()
}

fn p3(p: [f64; 2]) -> Point {
    [p[0], p[1], 0.0]
}

/// The outline of a cloud round a closed set of points, in order: one outward half circle, a
/// scallop, along each edge in turn, as arcs that meet end to end. Outward is the right of each
/// edge when the points run counter-clockwise, else the left.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn polygon_outline(points: &[[f64; 2]], scallop: f64) -> Result<Vec<Curve>, KernelError> {
    let n = points.len();
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut arcs = Vec::new();
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let count = (length / (2.0 * scallop)).round().max(1.0) as usize;
        let u = [dx / length, dy / length];
        let outward = [sign * u[1], -sign * u[0]];
        for k in 0..count {
            let f0 = k as f64 / count as f64;
            let f1 = (k + 1) as f64 / count as f64;
            let p = [a[0] + dx * f0, a[1] + dy * f0];
            let q = [a[0] + dx * f1, a[1] + dy * f1];
            let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            // The half circle runs from p to q through the outward side: its plane's x axis
            // points back to p and its y axis outward, so it sweeps a half turn.
            let plane_x = p3([-u[0], -u[1]]);
            let plane_y = p3(outward);
            arcs.push(Curve::arc(p3(m), p3(p), p3(q), plane_x, plane_y)?);
        }
    }
    Ok(arcs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Shape;
    use crate::layouts::paper_size;

    fn sheet(doc: &mut Document) -> u64 {
        doc.add_layout("S1".to_owned(), paper_size("A3").unwrap(), true)
    }

    fn object(doc: &Document, id: u64) -> &crate::Object {
        doc.state().objects.iter().find(|o| o.id == id).unwrap()
    }

    #[test]
    fn a_cloud_is_one_annotation_on_its_sheet() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "2026-12-01", "First")
            .unwrap();
        let layout = sheet(&mut doc);
        let id = doc
            .add_revision_cloud(layout, [0.0, 0.0], [100.0, 50.0], "A")
            .unwrap();
        assert_eq!(doc.revision_of_cloud(id), Some("A"));
        let found = object(&doc, id);
        assert_eq!(found.space, Some(layout));
        assert!(matches!(
            found.shape,
            Shape::Annotation(Annotation::Cloud(_))
        ));
    }

    #[test]
    fn the_triangle_and_the_number_sit_by_position() {
        // A box 100 wide and 50 high has a scallop of 4, so the triangle stands on y = 54 with its
        // right corner at x = 100, and the number is centred 8 in from there, 5.6 above its base.
        let style = 0;
        let parts = cloud_parts(
            &[[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]],
            "A",
            style,
        )
        .unwrap();
        // 100 at a scallop of 4 is 13 half circles, 50 is 6: two of each side.
        assert_eq!(parts.arcs.len(), 2 * 13 + 2 * 6);
        let Curve::Polyline { points, .. } = &parts.triangle else {
            panic!("the triangle is not a polyline");
        };
        assert!(points.contains(&[100.0, 54.0, 0.0]), "{points:?}");
        assert!(points.contains(&[84.0, 54.0, 0.0]), "{points:?}");
        assert_eq!(parts.text.content, "A");
        assert!((parts.text.origin[0] - 92.0).abs() < 1e-9);
        assert!((parts.text.origin[1] - 59.6).abs() < 1e-9);
    }

    #[test]
    fn a_cloud_needs_a_known_unissued_revision_on_a_sheet() {
        let mut doc = Document::default();
        let layout = sheet(&mut doc);
        assert_eq!(
            doc.add_revision_cloud(layout, [0.0, 0.0], [10.0, 10.0], "Z")
                .unwrap_err(),
            "There is no revision Z."
        );
        doc.add_document_revision("A", "", "").unwrap();
        doc.set_revision_issued("A", true).unwrap();
        assert!(
            doc.add_revision_cloud(layout, [0.0, 0.0], [10.0, 10.0], "A")
                .unwrap_err()
                .contains("issued")
        );
        assert_eq!(
            doc.add_revision_cloud(999, [0.0, 0.0], [10.0, 10.0], "A")
                .unwrap_err(),
            "A revision cloud goes on a sheet."
        );
    }

    #[test]
    fn an_empty_box_is_refused() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "", "").unwrap();
        let layout = sheet(&mut doc);
        assert!(
            doc.add_revision_cloud(layout, [5.0, 5.0], [5.0, 9.0], "A")
                .is_err()
        );
    }

    #[test]
    fn a_sheet_lists_the_revisions_with_a_cloud_or_a_tick_in_list_order() {
        let mut doc = Document::default();
        for number in ["A", "B", "C"] {
            doc.add_document_revision(number, "2026-12-01", "change")
                .unwrap();
        }
        let layout = sheet(&mut doc);
        doc.add_revision_cloud(layout, [0.0, 0.0], [50.0, 50.0], "C")
            .unwrap();
        doc.set_revision_ticked(layout, "A", true).unwrap();
        let shown: Vec<&str> = sheet_revision_rows(doc.state(), layout)
            .iter()
            .map(|r| r.number.as_str())
            .collect();
        assert_eq!(shown, ["A", "C"]);
        assert_eq!(
            sheet_latest(doc.state(), layout).map(|r| r.number.as_str()),
            Some("C")
        );
        doc.set_revision_ticked(layout, "A", false).unwrap();
        assert_eq!(sheet_revision_rows(doc.state(), layout).len(), 1);
    }

    #[test]
    fn the_title_block_shows_the_sheets_latest_revision() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "", "").unwrap();
        doc.add_document_revision("B", "", "").unwrap();
        let layout = sheet(&mut doc);
        doc.set_revision_ticked(layout, "A", true).unwrap();
        assert_eq!(doc.layout(layout).unwrap().user_text["Revision"], "A");
        doc.add_revision_cloud(layout, [0.0, 0.0], [10.0, 10.0], "B")
            .unwrap();
        assert_eq!(doc.layout(layout).unwrap().user_text["Revision"], "B");
    }

    #[test]
    fn hiding_old_clouds_hides_only_the_older_revisions() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "", "").unwrap();
        doc.add_document_revision("B", "", "").unwrap();
        let layout = sheet(&mut doc);
        let old = doc
            .add_revision_cloud(layout, [0.0, 0.0], [10.0, 10.0], "A")
            .unwrap();
        let new = doc
            .add_revision_cloud(layout, [20.0, 0.0], [30.0, 10.0], "B")
            .unwrap();
        assert!(doc.set_hide_old_clouds(layout, true));
        assert!(object(&doc, old).hidden);
        assert!(!object(&doc, new).hidden);
        doc.set_hide_old_clouds(layout, false);
        assert!(!object(&doc, old).hidden);
    }

    #[test]
    fn clouds_ticks_and_the_hide_switch_survive_a_save() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "2026-12-01", "First")
            .unwrap();
        let layout = sheet(&mut doc);
        doc.add_revision_cloud(layout, [0.0, 0.0], [10.0, 10.0], "A")
            .unwrap();
        doc.set_revision_ticked(layout, "A", true).unwrap();
        doc.set_hide_old_clouds(layout, true);
        let text = serde_json::to_string(doc.state()).unwrap();
        let back: State = serde_json::from_str(&text).unwrap();
        assert!(back.same_as(doc.state()));
        assert_eq!(back.revision_clouds.len(), 1);
        assert!(back.old_clouds_hidden.contains(&layout));
        assert_eq!(back.sheet_ticks[&layout], ["A"]);
    }

    #[test]
    fn the_outline_of_a_box_is_twenty_half_circles() {
        let outline = polygon_outline(
            &[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]],
            10.0,
        )
        .expect("a square has an outline");
        // Each side of 100 at a scallop of 10 is five half circles, so four sides make twenty.
        assert_eq!(outline.len(), 20);
        assert!(outline.iter().all(|c| matches!(c, Curve::Arc { .. })));
    }

    fn view_named(doc: &mut Document, name: &str) -> u64 {
        let view = serde_json::from_value(serde_json::json!({
            "name": name,
            "kind": "Top",
            "target": [0.0, 0.0, 0.0],
            "yaw": 0.0,
            "pitch": 0.0,
            "distance": 5.0,
            "parallel": true,
            "locked": false,
            "scale": 0.02,
        }))
        .unwrap();
        doc.save_view(view);
        doc.saved_view(name).unwrap().id
    }

    #[test]
    fn a_cloud_in_the_active_view_belongs_to_it_and_shows_only_there() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "", "").unwrap();
        let view = view_named(&mut doc, "Entrance");
        doc.set_active_view(Some(view));
        let square = [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]];
        let id = doc.add_revision_cloud_in_active_view(&square, "A").unwrap();
        assert_eq!(doc.view_of_annotation(id), Some(view));
        assert_eq!(doc.revision_of_cloud(id), Some("A"));
        assert_eq!(
            object(&doc, id).space,
            None,
            "drawn in the model, for the view"
        );
        assert!(doc.shows_in_view(id, Some(view)));
        assert!(!doc.shows_in_view(id, None));
    }

    #[test]
    fn a_cloud_in_a_view_needs_a_view_to_be_shown() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "", "").unwrap();
        let square = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert_eq!(
            doc.add_revision_cloud_in_active_view(&square, "A")
                .unwrap_err(),
            "A cloud in a view needs a view to be shown."
        );
    }
}

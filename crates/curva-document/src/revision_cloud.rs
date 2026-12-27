//! Revision clouds (check/revisions step 2): a cloud drawn round a box on a sheet, with a small
//! triangle carrying its revision's number. A cloud belongs to the revision it was drawn for, and
//! an issued revision takes no new clouds. Clouds on a view, and clouds drawn round points, come
//! later.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::Document;
use crate::State;
use crate::doc_revisions::DocRevision;
use curva_kernel::{Curve, Point};
use std::f64::consts::PI;

/// The size of one scallop as a share of the box's smaller side, and its least size in paper units.
const SCALLOP_SHARE: f64 = 0.08;
const MIN_SCALLOP: f64 = 1.0;
/// Steps in each scallop's arc.
const ARC_STEPS: usize = 8;
/// The triangle's side, as a number of scallops.
const TRIANGLE_SCALLOPS: f64 = 4.0;

impl Document {
    /// Draws a revision cloud round the box `low` to `high` on the sheet `layout`, for the revision
    /// `number`, which must be in the list and not issued. Returns the cloud's group id; the group
    /// holds the cloud, its triangle and the number.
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
    /// the revision `number` (in the list and not issued). Returns the cloud's group id; the group
    /// holds the cloud, its triangle and the number.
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
        let number = number.trim();
        if self.layout(layout).is_none() {
            return Err("A revision cloud goes on a sheet.".to_owned());
        }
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
        let low = [
            points.iter().map(|p| p[0]).fold(f64::MAX, f64::min),
            points.iter().map(|p| p[1]).fold(f64::MAX, f64::min),
        ];
        let high = [
            points.iter().map(|p| p[0]).fold(f64::MIN, f64::max),
            points.iter().map(|p| p[1]).fold(f64::MIN, f64::max),
        ];
        let scallop = ((high[0] - low[0]).min(high[1] - low[1]) * SCALLOP_SHARE).max(MIN_SCALLOP);
        let cloud = Curve::polyline(polygon_outline(points, scallop), true)
            .map_err(|_| "The cloud could not be drawn.".to_owned())?;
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
        .map_err(|_| "The cloud's triangle could not be drawn.".to_owned())?;
        let style = self.current_annotation_style();
        let before = self.space;
        self.space = Some(layout);
        let ids = vec![
            self.add(cloud),
            self.add(triangle),
            self.add_annotation(Annotation::Text(Text {
                content: number.to_owned(),
                origin: p3([high[0] - size / 2.0, base + size * 0.35]),
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: size * 0.4,
                font: None,
                align: TextAlign::Centre,
                style,
            })),
        ];
        self.space = before;
        let group = self.group(&ids);
        self.name_group(group, &format!("Revision cloud {number}"));
        self.state.revision_clouds.insert(group, number.to_owned());
        self.refresh_sheet_revisions(layout);
        Ok(group)
    }

    /// The revision a cloud belongs to, by its group id.
    #[must_use]
    pub fn revision_of_cloud(&self, group: u64) -> Option<&str> {
        self.state.revision_clouds.get(&group).map(String::as_str)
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
    /// revision, and with the hide switch on, the clouds of older revisions are hidden (their objects
    /// marked hidden, which every view and print respects).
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
            .filter_map(|(group, number)| {
                let place = self
                    .state
                    .document_revisions
                    .iter()
                    .position(|r| &r.number == number)?;
                Some((*group, place))
            })
            .collect();
        for (group, place) in places {
            let hidden = hide && latest_place.is_some_and(|latest| place < latest);
            for object in self
                .state
                .objects
                .iter_mut()
                .filter(|o| o.group == Some(group) && o.space == Some(layout))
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
        .filter(|(group, _)| {
            state
                .objects
                .iter()
                .any(|o| o.group == Some(**group) && o.space == Some(layout))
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

/// The outline of a cloud round a closed set of points, in order: an outward arc, a scallop, along each
/// edge in turn. Outward is the right of each edge when the points run counter-clockwise, else the
/// left. The last point is left out, since the outline closes back to the first.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn polygon_outline(points: &[[f64; 2]], scallop: f64) -> Vec<Point> {
    let n = points.len();
    let area: f64 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let mut out = vec![p3(points[0])];
    for i in 0..n {
        let (a, b) = (points[i], points[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let count = (length / (2.0 * scallop)).round().max(1.0) as usize;
        let u = [dx / length, dy / length];
        let outward = [sign * u[1], -sign * u[0]];
        let radius = length / count as f64 / 2.0;
        for k in 0..count {
            let f0 = k as f64 / count as f64;
            let f1 = (k + 1) as f64 / count as f64;
            let p = [a[0] + dx * f0, a[1] + dy * f0];
            let q = [a[0] + dx * f1, a[1] + dy * f1];
            let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            for step in 1..=ARC_STEPS {
                let t = PI * step as f64 / ARC_STEPS as f64;
                out.push(p3([
                    m[0] + radius * (-t.cos() * u[0] + t.sin() * outward[0]),
                    m[1] + radius * (-t.cos() * u[1] + t.sin() * outward[1]),
                ]));
            }
        }
    }
    out.pop();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::paper_size;

    fn sheet(doc: &mut Document) -> u64 {
        doc.add_layout("S1".to_owned(), paper_size("A3").unwrap(), true)
    }

    #[test]
    fn a_cloud_is_drawn_on_its_sheet_with_a_triangle_and_the_number() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "2026-12-01", "First").unwrap();
        let layout = sheet(&mut doc);
        let group = doc
            .add_revision_cloud(layout, [0.0, 0.0], [100.0, 50.0], "A")
            .unwrap();
        assert_eq!(doc.revision_of_cloud(group), Some("A"));
        let members: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.group == Some(group))
            .collect();
        assert_eq!(members.len(), 3, "the cloud, the triangle and the number");
        assert!(members.iter().all(|o| o.space == Some(layout)));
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
        let hidden = |doc: &Document, group: u64| {
            doc.state()
                .objects
                .iter()
                .filter(|o| o.group == Some(group))
                .all(|o| o.hidden)
        };
        assert!(doc.set_hide_old_clouds(layout, true));
        assert!(hidden(&doc, old));
        assert!(!hidden(&doc, new));
        doc.set_hide_old_clouds(layout, false);
        assert!(!hidden(&doc, old));
    }

    #[test]
    fn clouds_ticks_and_the_hide_switch_survive_a_save() {
        let mut doc = Document::default();
        doc.add_document_revision("A", "2026-12-01", "First").unwrap();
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
    fn the_outline_scallops_outward_and_closes() {
        let outline = polygon_outline(&[[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]], 10.0);
        assert!(outline.len() > 4);
        // Every point stays within one scallop of the box.
        for p in &outline {
            assert!(p[0] >= -10.0 - 1e-9 && p[0] <= 110.0 + 1e-9, "{p:?}");
            assert!(p[1] >= -10.0 - 1e-9 && p[1] <= 110.0 + 1e-9, "{p:?}");
        }
    }
}

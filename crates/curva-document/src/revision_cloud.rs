//! Revision clouds (check/revisions step 2): a cloud drawn round a box on a sheet, with a small
//! triangle carrying its revision's number. A cloud belongs to the revision it was drawn for, and
//! an issued revision takes no new clouds. Clouds on a view, and clouds drawn round points, come
//! later.

use crate::annotation::{Annotation, Text, TextAlign};
use crate::Document;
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
        let (width, height) = (high[0] - low[0], high[1] - low[1]);
        if width <= 0.0 || height <= 0.0 {
            return Err("A cloud needs a box with some width and height.".to_owned());
        }
        let scallop = (width.min(height) * SCALLOP_SHARE).max(MIN_SCALLOP);
        let cloud = Curve::polyline(cloud_outline(low, high, scallop), true)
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
        Ok(group)
    }

    /// The revision a cloud belongs to, by its group id.
    #[must_use]
    pub fn revision_of_cloud(&self, group: u64) -> Option<&str> {
        self.state.revision_clouds.get(&group).map(String::as_str)
    }
}

fn p3(p: [f64; 2]) -> Point {
    [p[0], p[1], 0.0]
}

/// The outline of a cloud round the box: an outward arc, a scallop, along each side in turn. The
/// last point is left out, since the outline closes back to the first.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cloud_outline(low: [f64; 2], high: [f64; 2], scallop: f64) -> Vec<Point> {
    let corners = [
        [low[0], low[1]],
        [high[0], low[1]],
        [high[0], high[1]],
        [low[0], high[1]],
    ];
    // Outward for the bottom, right, top and left sides.
    let outward = [[0.0, -1.0], [1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
    let mut out = vec![p3(corners[0])];
    for side in 0..4 {
        let (a, b) = (corners[side], corners[(side + 1) % 4]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        let count = (length / (2.0 * scallop)).round().max(1.0) as usize;
        let u = [dx / length, dy / length];
        let n = outward[side];
        for k in 0..count {
            let f0 = k as f64 / count as f64;
            let f1 = (k + 1) as f64 / count as f64;
            let p = [a[0] + dx * f0, a[1] + dy * f0];
            let q = [a[0] + dx * f1, a[1] + dy * f1];
            let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
            let radius = length / count as f64 / 2.0;
            for step in 1..=ARC_STEPS {
                let t = PI * step as f64 / ARC_STEPS as f64;
                out.push(p3([
                    m[0] + radius * (-t.cos() * u[0] + t.sin() * n[0]),
                    m[1] + radius * (-t.cos() * u[1] + t.sin() * n[1]),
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
    fn the_outline_scallops_outward_and_closes() {
        let outline = cloud_outline([0.0, 0.0], [100.0, 100.0], 10.0);
        assert!(outline.len() > 4);
        // Every point stays within one scallop of the box.
        for p in &outline {
            assert!(p[0] >= -10.0 - 1e-9 && p[0] <= 110.0 + 1e-9, "{p:?}");
            assert!(p[1] >= -10.0 - 1e-9 && p[1] <= 110.0 + 1e-9, "{p:?}");
        }
    }
}

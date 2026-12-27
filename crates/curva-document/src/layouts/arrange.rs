//! Arranging details on a sheet: lining two up by a point in each, and changing a sheet's paper size
//! while its details keep their place from the top left corner. Both work on the frames on the sheet,
//! in paper units; a detail's view, scale and lock are not changed.

use crate::Document;
use curva_kernel::Curve;

/// Which way a detail moves to line its point up with the other detail's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alignment {
    /// Whichever of the two moves is shorter, so the points line up along that axis.
    Nearer,
    /// Only across the sheet, so the points' horizontal positions line up.
    Horizontal,
    /// Only up the sheet, so the points' vertical positions line up.
    Vertical,
    /// Both, so the points coincide.
    Both,
}

impl Document {
    /// Moves the frame `frame` on its sheet by `delta` paper units, keeping its size. False when `frame`
    /// frames no detail.
    pub fn move_detail_frame(&mut self, frame: u64, delta: [f64; 2]) -> bool {
        let Some((sheet, _)) = self.detail_of(frame) else {
            return false;
        };
        let Some((_, [low, high])) = self
            .details_on(sheet)
            .into_iter()
            .find(|(detail, _)| detail.frame == frame)
        else {
            return false;
        };
        let (x0, y0) = (low[0] + delta[0], low[1] + delta[1]);
        let (x1, y1) = (high[0] + delta[0], high[1] + delta[1]);
        let corners = vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]];
        let Ok(rectangle) = Curve::polyline(corners, true) else {
            return false;
        };
        self.replace(frame, rectangle);
        true
    }

    /// Moves the detail framed by `moving` on its sheet so that `moving_point` lands on `fixed_point` of the
    /// detail framed by `fixed`, both points in paper units on that sheet. The `alignment` says which
    /// directions move. Returns the move made, or None when the two details are not on the same sheet, or
    /// the frames are missing or the same.
    pub fn align_details(
        &mut self,
        moving: u64,
        moving_point: [f64; 2],
        fixed: u64,
        fixed_point: [f64; 2],
        alignment: Alignment,
    ) -> Option<[f64; 2]> {
        if moving == fixed {
            return None;
        }
        let (sheet, _) = self.detail_of(moving)?;
        let (other, _) = self.detail_of(fixed)?;
        if sheet != other {
            return None;
        }
        let dx = fixed_point[0] - moving_point[0];
        let dy = fixed_point[1] - moving_point[1];
        let delta = match alignment {
            Alignment::Both => [dx, dy],
            Alignment::Horizontal => [dx, 0.0],
            Alignment::Vertical => [0.0, dy],
            Alignment::Nearer if dx.abs() <= dy.abs() => [dx, 0.0],
            Alignment::Nearer => [0.0, dy],
        };
        self.move_detail_frame(moving, delta).then_some(delta)
    }

    /// Changes the size of sheet `id` to `size` in `unit`, keeping each detail its distance from the top left
    /// corner: a taller sheet moves its details up by the difference, and a wider one leaves them where they
    /// are. Returns how many details end up outside the new paper, so the caller can say so. None when there is
    /// no such sheet.
    pub fn change_sheet_size_keeping_details(
        &mut self,
        id: u64,
        size: [f64; 2],
        unit: crate::layouts::PaperUnit,
    ) -> Option<usize> {
        let old = self.layout(id)?.size;
        let shift = [0.0, size[1] - old[1]];
        let frames: Vec<u64> = self.layout(id)?.details.iter().map(|d| d.frame).collect();
        self.resize_layout(id, size, unit);
        for frame in &frames {
            self.move_detail_frame(*frame, shift);
        }
        let outside = self
            .details_on(id)
            .iter()
            .filter(|(_, [low, high])| {
                low[0] < 0.0 || low[1] < 0.0 || high[0] > size[0] || high[1] > size[1]
            })
            .count();
        Some(outside)
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::{Alignment, Detail, PaperUnit, paper_size};
    use curva_kernel::Curve;

    fn rectangle(x: f64, y: f64, w: f64, h: f64) -> Curve {
        Curve::polyline(
            vec![
                [x, y, 0.0],
                [x + w, y, 0.0],
                [x + w, y + h, 0.0],
                [x, y + h, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    fn detail(frame: u64) -> Detail {
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 40.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    /// A sheet with two details: one frame 100 by 50 at (20, 30), one at (200, 90) of the same size.
    fn two_details() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let a = doc.add(rectangle(20.0, 30.0, 100.0, 50.0));
        let b = doc.add(rectangle(200.0, 90.0, 100.0, 50.0));
        doc.add_detail(sheet, detail(a));
        doc.add_detail(sheet, detail(b));
        (doc, sheet, a, b)
    }

    fn low_corner(doc: &Document, sheet: u64, frame: u64) -> [f64; 2] {
        doc.details_on(sheet)
            .into_iter()
            .find(|(d, _)| d.frame == frame)
            .map(|(_, [low, _])| low)
            .unwrap()
    }

    #[test]
    fn the_nearer_axis_lines_two_points_up_and_the_other_detail_keeps_its_height() {
        let (mut doc, sheet, a, b) = two_details();
        // Point (20, 30) of a is its lower left; point (200, 100) of b is its lower left corner plus 10 up.
        let moved = doc.align_details(b, [200.0, 100.0], a, [20.0, 30.0], Alignment::Nearer);
        // dx = -180, dy = -70: the nearer move is vertical.
        assert_eq!(moved, Some([0.0, -70.0]));
        assert_eq!(low_corner(&doc, sheet, b), [200.0, 20.0]);
    }

    #[test]
    fn horizontal_and_vertical_move_one_axis_and_both_move_both() {
        let (mut doc, sheet, a, b) = two_details();
        doc.align_details(b, [200.0, 90.0], a, [20.0, 30.0], Alignment::Horizontal);
        assert_eq!(low_corner(&doc, sheet, b), [20.0, 90.0]);
        doc.align_details(b, [20.0, 90.0], a, [20.0, 30.0], Alignment::Vertical);
        assert_eq!(low_corner(&doc, sheet, b), [20.0, 30.0]);
        doc.align_details(b, [20.0, 30.0], a, [300.0, 300.0], Alignment::Both);
        assert_eq!(low_corner(&doc, sheet, b), [300.0, 300.0]);
    }

    #[test]
    fn details_on_different_sheets_or_the_same_detail_do_not_align() {
        let (mut doc, _, a, b) = two_details();
        assert_eq!(
            doc.align_details(a, [0.0, 0.0], a, [1.0, 1.0], Alignment::Both),
            None
        );
        let other = doc.add_layout("Other".to_owned(), paper_size("A3").unwrap(), true);
        let c = doc.add(rectangle(0.0, 0.0, 10.0, 10.0));
        doc.add_detail(other, detail(c));
        assert_eq!(
            doc.align_details(c, [0.0, 0.0], b, [0.0, 0.0], Alignment::Both),
            None
        );
    }

    #[test]
    fn a_shorter_sheet_keeps_its_details_from_the_top_left_and_reports_those_outside() {
        let (mut doc, sheet, a, b) = two_details();
        let size = doc.layout(sheet).unwrap().size;
        // Make the sheet 100 mm shorter: each detail moves down 100 and the one at y 90 is now outside.
        let outside = doc
            .change_sheet_size_keeping_details(
                sheet,
                [size[0], size[1] - 100.0],
                PaperUnit::Millimetres,
            )
            .unwrap();
        assert_eq!(low_corner(&doc, sheet, a), [20.0, -70.0]);
        assert_eq!(outside, 2);
    }

    #[test]
    fn a_wider_sheet_leaves_details_where_they_are() {
        let (mut doc, sheet, a, _) = two_details();
        let size = doc.layout(sheet).unwrap().size;
        let outside = doc
            .change_sheet_size_keeping_details(
                sheet,
                [size[0] + 500.0, size[1]],
                PaperUnit::Millimetres,
            )
            .unwrap();
        assert_eq!(low_corner(&doc, sheet, a), [20.0, 30.0]);
        assert_eq!(outside, 0);
    }
}

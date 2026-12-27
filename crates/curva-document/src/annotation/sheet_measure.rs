//! What a dimension on a sheet measures through a detail. A dimension stays on paper, so its value is a
//! paper length; when both its points lie in one parallel detail, the length it shows is the model length
//! that paper length stands for at the detail's scale. Read when it is shown, not stored, so a change of
//! scale changes the number.

use super::Dimension;
use crate::State;
use curva_kernel::Point;

/// The parallel details of one sheet, each with its scale and the box its frame's points make, read
/// once so that every dimension on the sheet is measured against the same boxes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SheetDetails {
    frames: Vec<(f64, [f64; 2], [f64; 2])>,
}

impl SheetDetails {
    /// The parallel details of sheet `space`, in the order the sheet lists them. A perspective
    /// detail, one without a scale and one whose frame has no points are left out.
    #[must_use]
    pub fn of(state: &State, space: Option<u64>) -> Self {
        let Some(layout) = state.layouts.iter().find(|l| Some(l.id) == space) else {
            return Self::default();
        };
        let frames = layout
            .details
            .iter()
            .filter(|d| d.projection != "Perspective")
            .filter_map(|d| {
                let scale = d.scale.filter(|s| *s > 0.0)?;
                let points = state
                    .object(d.frame)
                    .and_then(|o| o.curve())
                    .and_then(|c| c.sample().ok())?;
                let (low, high) = bounds(&points)?;
                Some((scale, low, high))
            })
            .collect();
        Self { frames }
    }
}

/// The model length, in the model's own unit, that a dimension on sheet `space` measures through a
/// detail, or None when its two points are not both inside one parallel detail on that sheet.
#[must_use]
pub fn through_detail(state: &State, dimension: &Dimension, space: Option<u64>) -> Option<f64> {
    through_details(state, &SheetDetails::of(state, space), dimension, space)
}

/// As [`through_detail`], against the details already read for the sheet.
#[must_use]
pub fn through_details(
    state: &State,
    details: &SheetDetails,
    dimension: &Dimension,
    space: Option<u64>,
) -> Option<f64> {
    let layout = state.layouts.iter().find(|l| Some(l.id) == space)?;
    let (scale, _, _) = details.frames.iter().find(|(_, low, high)| {
        inside(dimension.first, *low, *high) && inside(dimension.second, *low, *high)
    })?;
    let paper_mm = dimension.value() * layout.unit.millimetres();
    Some(paper_mm / scale / state.unit.millimetres())
}

/// The lowest and highest corners of the points' box, in the sheet's plane.
fn bounds(points: &[Point]) -> Option<([f64; 2], [f64; 2])> {
    let first = *points.first()?;
    let (low, high) = points.iter().fold(
        ([first[0], first[1]], [first[0], first[1]]),
        |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        },
    );
    Some((low, high))
}

/// Whether a sheet point lies inside the box, edges included.
fn inside(p: Point, low: [f64; 2], high: [f64; 2]) -> bool {
    p[0] >= low[0] && p[0] <= high[0] && p[1] >= low[1] && p[1] <= high[1]
}

#[cfg(test)]
mod tests {
    use super::through_detail;
    use crate::annotation::{Dimension, DimensionKind};
    use crate::layouts::{Detail, paper_size};
    use crate::{Document, Unit};
    use curva_kernel::Curve;

    /// An A3 sheet with one detail framed at (20, 20) to (220, 120) in paper millimetres, at `scale`.
    fn sheet_with_detail(scale: f64, projection: &str) -> (Document, u64, u64) {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [20.0, 20.0, 0.0],
                    [220.0, 20.0, 0.0],
                    [220.0, 120.0, 0.0],
                    [20.0, 120.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: projection.to_owned(),
                target: [0.0; 3],
                distance: 40.0,
                scale: Some(scale),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        (doc, sheet, frame)
    }

    /// A horizontal dimension on the sheet from `first` to `second`, in paper millimetres.
    fn dimension(first: [f64; 3], second: [f64; 3]) -> Dimension {
        Dimension {
            kind: DimensionKind::Horizontal,
            first,
            second,
            line: [first[0], first[1] + 10.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: 0,
            text: None,
        }
    }

    #[test]
    fn a_paper_length_through_a_one_to_fifty_detail_reads_the_model_length() {
        let (doc, sheet, _) = sheet_with_detail(0.02, "Top");
        // 100 mm of paper at 1:50 is 5000 mm of building.
        let d = dimension([50.0, 50.0, 0.0], [150.0, 50.0, 0.0]);
        let got = through_detail(doc.state(), &d, Some(sheet)).unwrap();
        assert!((got - 5000.0).abs() < 1e-6, "{got}");
    }

    #[test]
    fn a_one_to_hundred_detail_in_a_metre_model_reads_metres() {
        let (mut doc, sheet, _) = sheet_with_detail(0.01, "Front");
        doc.set_unit(Unit::Metres, false);
        let d = dimension([50.0, 50.0, 0.0], [150.0, 50.0, 0.0]);
        // 100 mm at 1:100 is 10 m.
        let got = through_detail(doc.state(), &d, Some(sheet)).unwrap();
        assert!((got - 10.0).abs() < 1e-9, "{got}");
    }

    #[test]
    fn a_point_outside_the_detail_or_a_perspective_detail_leaves_the_paper_length() {
        let (doc, sheet, _) = sheet_with_detail(0.02, "Top");
        let outside = dimension([50.0, 50.0, 0.0], [300.0, 50.0, 0.0]);
        assert_eq!(through_detail(doc.state(), &outside, Some(sheet)), None);
        let (doc, sheet, _) = sheet_with_detail(0.02, "Perspective");
        let inside = dimension([50.0, 50.0, 0.0], [150.0, 50.0, 0.0]);
        assert_eq!(through_detail(doc.state(), &inside, Some(sheet)), None);
    }

    #[test]
    fn the_model_length_follows_a_change_of_scale_and_a_dimension_off_any_sheet_reads_paper() {
        let (mut doc, sheet, frame) = sheet_with_detail(0.02, "Top");
        let d = dimension([50.0, 50.0, 0.0], [150.0, 50.0, 0.0]);
        doc.change_detail(frame, |detail| detail.scale = Some(0.01));
        let got = through_detail(doc.state(), &d, Some(sheet)).unwrap();
        assert!((got - 10000.0).abs() < 1e-6, "{got}");
        assert_eq!(through_detail(doc.state(), &d, None), None);
    }
}

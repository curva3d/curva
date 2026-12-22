//! Where a view dropped on a sheet's row lands (plan `ui-frame.md` §7e): the first free space on
//! the paper that holds it, at its own scale or the next smaller one that fits.

use crate::Document;

/// Paper kept clear round a sheet's edge and between the things on it, in millimetres.
const GAP: f64 = 10.0;
/// The scales tried, paper per model length, after a view's own.
const SCALES: [f64; 13] = [
    1.0, 0.5, 0.2, 0.1, 0.05, 0.02, 0.01, 0.005, 0.002, 0.001, 0.0005, 0.0002, 0.0001,
];
/// The scale of a flat view that was never given one.
pub const USUAL_SCALE: f64 = 0.01;
/// What a frame of a view that shows nothing measures, in millimetres.
const EMPTY_FRAME: [f64; 2] = [80.0, 60.0];
/// Something that covers this much of the paper is its border, not in the way.
const BORDER: f64 = 0.5;

/// Where a view goes on a sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placing {
    /// The frame's lower left corner, in the layout's units.
    pub corner: [f64; 2],
    /// The frame's size, in millimetres.
    pub size: [f64; 2],
    /// Paper per model length; `None` for a view with depth.
    pub scale: Option<f64>,
    /// Whether it had to be smaller than was asked.
    pub smaller: bool,
}

/// A box on the paper: its lowest and highest corner, in millimetres.
type Taken = [[f64; 2]; 2];

/// The first place for `size` on a sheet of `paper`, from the top left along each row.
fn first_free(paper: [f64; 2], size: [f64; 2], taken: &[Taken]) -> Option<[f64; 2]> {
    let mut lefts = vec![GAP];
    lefts.extend(taken.iter().map(|[_, high]| high[0] + GAP));
    let mut tops = vec![paper[1] - GAP];
    tops.extend(taken.iter().map(|[low, _]| low[1] - GAP));
    lefts.sort_by(f64::total_cmp);
    tops.sort_by(|a, b| b.total_cmp(a));
    let near = 1e-6;
    tops.iter().find_map(|top| {
        lefts.iter().find_map(|left| {
            let (low, high) = ([*left, top - size[1]], [left + size[0], *top]);
            let inside = low[0] >= GAP - near
                && low[1] >= GAP - near
                && high[0] <= paper[0] - GAP + near
                && high[1] <= paper[1] - GAP + near;
            let clear = taken.iter().all(|[from, to]| {
                (0..2).any(|k| low[k] >= to[k] + GAP - near || high[k] <= from[k] - GAP + near)
            });
            (inside && clear).then_some(low)
        })
    })
}

impl Document {
    /// Where a view goes on a sheet: `shows` is the width and height of the model it shows, in
    /// millimetres, and `scale` its own scale, `None` for a view with depth, whose frame is a
    /// quarter of the paper or less. `None` when there is no such sheet or no room at any scale.
    #[must_use]
    pub fn placing_on(
        &self,
        layout: u64,
        shows: Option<[f64; 2]>,
        scale: Option<f64>,
    ) -> Option<Placing> {
        let sheet = self.layout(layout)?;
        let unit = sheet.unit.millimetres();
        let paper = sheet.size.map(|side| side * unit);
        let taken = self.taken_on(layout, paper, unit);
        let at = |size: [f64; 2]| first_free(paper, size, &taken);
        let placing = |corner: [f64; 2], size, scale, smaller| Placing {
            corner: corner.map(|c| c / unit),
            size,
            scale,
            smaller,
        };
        let Some(own) = scale else {
            let half = paper.map(|side| (side - 3.0 * GAP) / 2.0);
            return [1.0, 0.75, 0.5, 0.35, 0.2].iter().find_map(|part| {
                let size = half.map(|side| side * part);
                Some(placing(at(size)?, size, None, *part < 1.0))
            });
        };
        let smaller = SCALES.iter().copied().filter(|s| *s < own * (1.0 - 1e-9));
        std::iter::once(own).chain(smaller).find_map(|scale| {
            let size = shows.map_or(EMPTY_FRAME, |shows| {
                shows.map(|side| (side * scale + GAP).max(2.0 * GAP))
            });
            Some(placing(at(size)?, size, Some(scale), scale < own))
        })
    }

    /// What is on a sheet already, but for its border.
    fn taken_on(&self, layout: u64, paper: [f64; 2], unit: f64) -> Vec<Taken> {
        self.state()
            .objects
            .iter()
            .filter(|object| object.space == Some(layout))
            .filter_map(|object| object.shape.bounds())
            .map(|(low, high)| [low, high].map(|p| [p[0] * unit, p[1] * unit]))
            .filter(|[low, high]| {
                let wide = high[0] - low[0] > BORDER * paper[0];
                let tall = high[1] - low[1] > BORDER * paper[1];
                !(wide && tall)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::PaperUnit;

    fn sheet(doc: &mut Document) -> u64 {
        doc.add_layout_sized("A-101".to_owned(), [297.0, 210.0], PaperUnit::Millimetres)
    }

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (0..2).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    #[test]
    fn the_first_view_goes_to_the_top_left_and_the_next_beside_it() {
        let mut doc = Document::default();
        let layout = sheet(&mut doc);
        doc.save_view(
            serde_json::from_value(serde_json::json!({
                "name": "Plan", "kind": "Top", "target": [0.0, 0.0, 0.0], "yaw": 0.0, "pitch": 0.0,
                "distance": 5.0, "parallel": true, "scale": 0.01,
            }))
            .unwrap(),
        );
        // Ten metres by eight at 1:100 is 100 by 80 millimetres, and a little round it.
        let shows = Some([10_000.0, 8_000.0]);
        let first = doc.placing_on(layout, shows, Some(0.01)).unwrap();
        assert!(close(first.corner, [10.0, 110.0]), "{first:?}");
        assert!(close(first.size, [110.0, 90.0]) && !first.smaller);
        let view = doc.saved_view("Plan").unwrap().id;
        let ([x, y], [w, h]) = (first.corner, first.size);
        let corners = vec![
            [x, y, 0.0],
            [x + w, y, 0.0],
            [x + w, y + h, 0.0],
            [x, y + h, 0.0],
        ];
        doc.set_space(Some(layout));
        let frame = doc.add(curva_kernel::Curve::polyline(corners, true).unwrap());
        doc.set_space(None);
        doc.place_view_on_layout(view, layout, frame).unwrap();
        let next = doc.placing_on(layout, shows, Some(0.01)).unwrap();
        assert!(close(next.corner, [130.0, 110.0]), "{next:?}");
    }

    #[test]
    fn a_view_too_large_for_the_paper_takes_the_next_smaller_scale() {
        let mut doc = Document::default();
        let layout = sheet(&mut doc);
        let placing = doc
            .placing_on(layout, Some([20_000.0, 15_000.0]), Some(0.02))
            .unwrap();
        assert_eq!((placing.scale, placing.smaller), (Some(0.01), true));
        assert!(doc.placing_on(99, None, None).is_none());
        // One with depth has no scale and starts at a quarter of the paper.
        let deep = doc.placing_on(layout, None, None).unwrap();
        assert_eq!(deep.scale, None);
        assert!(close(deep.size, [133.5, 90.0]), "{deep:?}");
    }
}

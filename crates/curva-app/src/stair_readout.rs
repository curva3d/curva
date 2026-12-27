//! The numbers a stair shows while a point of it is dragged (item seven of `check/stair-edit`, the readout): its going,
//! its rise and twice the riser plus the going, as the stair would be with the point moved. They come from OPO's own
//! outputs, so the drag shows what the stair will be. The colour for "outside the range" is the caller's to choose.

use crate::*;
use crate::stair_edit::is_stair;
use curva_architecture::stairs::{self, PATH};
use curva_document::Document;
use curva_kernel::Point;

/// What a stair would measure, in millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Readout {
    /// The going of a tread.
    pub(crate) going_mm: f64,
    /// The riser of a step.
    pub(crate) riser_mm: f64,
    /// The rise from the floor below to the floor above.
    pub(crate) rise_mm: f64,
    /// Twice the riser plus the going.
    pub(crate) sum_mm: f64,
}

/// The readout of stair `id` with its point at `from` moved to `to`, or `None` when `id` is not a stair or the stair
/// cannot be measured with that path.
pub(crate) fn drag_readout(doc: &Document, id: u64, from: Point, to: Point) -> Option<Readout> {
    if !is_stair(doc, id) {
        return None;
    }
    let before = doc.opo_object(id)?;
    let mut stair = before.clone();
    let path: Vec<Point> = stair
        .inputs
        .get(PATH)?
        .iter()
        .map(|&p| if p == from { [to[0], to[1], p[2]] } else { p })
        .collect();
    stair.inputs.insert(PATH.to_owned(), path.clone());
    let unit = doc.state().unit.millimetres();
    let measure = |name: &str| -> Option<f64> {
        stairs::value(&stair.opo_type, &path, &stair.values, unit, name)
            .ok()?
            .as_f64()
            .map(|metres| metres * 1000.0)
    };
    let going_mm = measure("going")?;
    let riser_mm = measure("riser")?;
    let rise_mm = stair
        .values
        .get("rise_value")
        .and_then(|v| v.as_f64())
        .map(|metres| metres * 1000.0)?;
    Some(Readout {
        going_mm,
        riser_mm,
        rise_mm,
        sum_mm: 2.0 * riser_mm + going_mm,
    })
}

impl Curva {
    /// What the stair drag in progress shows beside the pointer: the going, rise and 2R+G the stair would have, in the
    /// danger colour when 2R+G is outside the comfort range. A point drag and a landing drag show those numbers; a side
    /// drag shows its side's width, which the going does not change.
    pub(crate) fn paint_stair_drag_readout(&self, ui: &egui::Ui) {
        let Some(pointer) = ui.ctx().pointer_latest_pos() else {
            return;
        };
        let shown = self.stair_drag_text();
        if let Some((text, outside)) = shown {
            let theme = crate::theme::current();
            let colour = if outside { theme.danger } else { theme.quiet };
            crate::mouse::paint_cursor_tag_in(ui, pointer, &text, colour);
        }
    }

    /// The text of the stair drag in progress and whether its 2R+G is outside the comfort range, if a stair is dragged.
    fn stair_drag_text(&self) -> Option<(String, bool)> {
        if let Some(drag) = self.corner_drag
            && let Some(id) = drag.owner
            && let Some(r) = drag_readout(&self.doc, id, drag.from, drag.to)
        {
            return Some(self.readout_words(id, r));
        }
        if let Some(landing) = self.stair_landing_drag
            && let Some(at) = self.stair_point(landing.stair, landing.index)
            && let Some(r) = drag_readout(&self.doc, landing.stair, at, landing.drag.to)
        {
            return Some(self.readout_words(landing.stair, r));
        }
        let side = self.stair_side_drag?;
        let stair = self.doc.opo_object(side.stair)?;
        let path = stair.inputs.get(PATH)?;
        let unit = self.doc.state().unit.millimetres();
        let metres = crate::stair_sides::width_at(path, side.left, side.drag.to, unit)?;
        let text = self.text.render(&Message::with(
            "ui.stair.side",
            vec![format!("{:.0}", metres * 1000.0)],
        ));
        Some((text, false))
    }

    /// A stair's point at `index` in its path.
    fn stair_point(&self, id: u64, index: usize) -> Option<Point> {
        self.doc
            .opo_object(id)?
            .inputs
            .get(PATH)?
            .get(index)
            .copied()
    }

    /// The readout words for a stair's numbers, and whether its 2R+G is outside its comfort range.
    fn readout_words(&self, id: u64, r: Readout) -> (String, bool) {
        let text = self.text.render(&Message::with(
            "ui.stair.readout",
            vec![
                format!("{:.0}", r.going_mm),
                format!("{:.0}", r.rise_mm),
                format!("{:.0}", r.sum_mm),
            ],
        ));
        let outside = self
            .doc
            .opo_object(id)
            .and_then(|o| curva_architecture::stairs::comfort_range(&o.values))
            .is_some_and(|(min, max)| r.sum_mm < min - 0.5 || r.sum_mm > max + 0.5);
        (text, outside)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Unit;
    use curva_document::opo::OpoObject;

    /// A straight stair of 3 m rise and no typed going, its first flight `run` long, in a model of `unit`.
    fn straight(run: f64, unit: Unit) -> (Document, u64) {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let mut stair = OpoObject::new(stairs::STRAIGHT)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [run, 0.0, 0.0]]);
        stair.values = stairs::values(
            stairs::Size {
                rise: 3000.0,
                width: 1000.0,
                going: None,
            },
            stairs::Style::Default,
            None,
        );
        let id = doc.add_opo(stair);
        (doc, id)
    }

    #[test]
    fn dragging_the_end_of_a_three_metre_stair_to_3780_gives_its_going_and_sum_in_millimetres() {
        // 3000 mm needs 17 risers of 176.47 mm, and 16 treads share the 3780 mm run: 236.25 mm each.
        // 2R + G = 352.94 + 236.25 = 589.19 mm.
        let (doc, id) = straight(4000.0, Unit::Millimetres);
        let readout = drag_readout(&doc, id, [4000.0, 0.0, 0.0], [3780.0, 0.0, 0.0]).expect("a readout");
        assert!((readout.riser_mm - 176.47).abs() < 0.01, "{readout:?}");
        assert!((readout.going_mm - 236.25).abs() < 0.01, "{readout:?}");
        assert!((readout.sum_mm - 589.19).abs() < 0.05, "{readout:?}");
        assert!((readout.rise_mm - 3000.0).abs() < 1e-6, "{readout:?}");
    }

    #[test]
    fn the_same_drag_in_metres_gives_the_same_numbers() {
        let (doc, id) = straight(4.0, Unit::Metres);
        let readout = drag_readout(&doc, id, [4.0, 0.0, 0.0], [3.78, 0.0, 0.0]).expect("a readout");
        assert!((readout.going_mm - 236.25).abs() < 0.01, "{readout:?}");
        assert!((readout.sum_mm - 589.19).abs() < 0.05, "{readout:?}");
    }
}

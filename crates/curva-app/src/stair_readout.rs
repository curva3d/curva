//! The numbers a stair shows while a point of it is dragged (item seven of `check/stair-edit`, the readout): its going,
//! its rise and twice the riser plus the going, as the stair would be with the point moved. They come from OPO's own
//! outputs, so the drag shows what the stair will be. The colour for "outside the range" is the caller's to choose.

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

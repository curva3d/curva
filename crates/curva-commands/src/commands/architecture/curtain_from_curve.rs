//! `CurtainWall` in `FromCurves` mode: each picked open curve becomes one curtain wall along it.
//! OPO's curtain wall takes its line as straight runs, so the curve is divided into points one
//! `Across` apart, on the curve itself, and the wall runs straight from each point to the next, with
//! a corner at each point. A closed curve, a curve that is not flat, and a Lean (OPO takes a lean
//! only for one straight run) are refused with the reason. The curve stays, unless DeleteInput is on.

use super::curtain_wall::{ACROSS, DELETE_INPUT, LEAN, settings};
use super::wall::TO_ABOVE;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made};
use curva_architecture::curtain_walls::CURTAIN_TYPE;
use curva_document::Shape;
use curva_document::levels::OnLevel;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::{Curve, Point};

/// Within this many millimetres, a curve counts as flat, and a last point as the curve's end.
const TOLERANCE_MM: f64 = 1.0;

/// The baseline of the curtain wall along `curve`: the curve's points one `module` apart along it,
/// and its end, all at `level_z` when there is a level and otherwise at the curve's height. `unit`
/// is millimetres per model unit.
///
/// # Errors
///
/// With the message key of why the curve is refused: closed, not flat, or too short.
pub(super) fn baseline(
    curve: &Curve,
    module: f64,
    unit: f64,
    level_z: Option<f64>,
) -> Result<Vec<Point>, Message> {
    if curve.is_closed().map_err(geometry)? {
        return Err(Message::new("error.curtaincurve.closed"));
    }
    let mut points = curve.divided_by_length(module).map_err(geometry)?;
    if let Some(&end) = curve.divided(1).map_err(geometry)?.last() {
        let apart = points.last().is_none_or(|last| {
            let (dx, dy, dz) = (end[0] - last[0], end[1] - last[1], end[2] - last[2]);
            dx.hypot(dy).hypot(dz) * unit >= TOLERANCE_MM
        });
        if apart {
            points.push(end);
        }
    }
    if points.len() < 2 {
        return Err(Message::new("error.curtaincurve.short"));
    }
    let first = points[0];
    if points
        .iter()
        .any(|p| (p[2] - first[2]).abs() * unit >= TOLERANCE_MM)
    {
        return Err(Message::new("error.curtaincurve.sloped"));
    }
    let z = level_z.unwrap_or(first[2]);
    points.iter_mut().for_each(|p| p[2] = z);
    Ok(points)
}

/// Refuses the settings a curve cannot take: a lean, since a curve is many runs and OPO leans one
/// straight run only, and a spacing that is not more than zero.
fn check_settings(lean: f64, across: f64) -> Result<(), Message> {
    if lean != 0.0 {
        return Err(Message::new("error.curtaincurve.lean"));
    }
    if across.is_nan() || across <= 0.0 {
        return Err(Message::new("error.curtaincurve.across"));
    }
    Ok(())
}

/// The curtain walls along the picked curves, one for each open curve that is flat; the others are
/// refused, and the first refusal's reason is shown when none is made.
pub(super) fn make(cx: &Context<'_>) -> Result<Made, Message> {
    let picked = objects(cx, 0);
    if picked.is_empty() || cx.previewing {
        return Ok(Made::default());
    }
    let unit = cx.doc.state().unit.millimetres();
    // `Across` is in model units, the same as the points the curve is divided by.
    let across = cx.number(ACROSS);
    check_settings(cx.number(LEAN), across)?;
    let values = settings(cx, unit);
    // A curve stands where it is drawn; on a level it is drawn at the level's height.
    let level = cx.doc.state().levels.current();
    let level_z = level.map(|level| level.elevation);
    let mut add = Vec::new();
    let mut used = Vec::new();
    let mut refused = 0;
    let mut reason: Option<Message> = None;
    for &id in picked {
        let Some(curve) = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
        else {
            continue;
        };
        match baseline(curve, across, unit, level_z) {
            Ok(points) => {
                let mut wall = OpoObject::new(CURTAIN_TYPE).with_input(PATH, points);
                wall.values.clone_from(&values);
                wall.level = level.map(|level| OnLevel {
                    id: level.id,
                    reaches_above: cx.toggle(TO_ABOVE),
                });
                add.push(Shape::Opo(wall));
                used.push(id);
            }
            Err(error) => {
                refused += 1;
                reason.get_or_insert(error);
            }
        }
    }
    if add.is_empty() {
        return match reason {
            Some(error) => Err(error),
            None => Ok(Made::default()),
        };
    }
    let message = (refused > 0)
        .then(|| Message::with("done.curtaincurve.skipped", vec![refused.to_string()]));
    let delete = cx.toggle(DELETE_INPUT);
    Ok(Made {
        add,
        remove: if delete { used } else { Vec::new() },
        message,
        ..Made::default()
    })
}

/// A geometry failure from the kernel, shown with its own words.
fn geometry(error: impl std::fmt::Display) -> Message {
    Message::with("error.geometry", vec![error.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn walls(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|w| w.opo_type == CURTAIN_TYPE)
            .cloned()
            .collect()
    }

    #[test]
    fn a_picked_arc_makes_one_curtain_wall_whose_points_lie_on_the_arc() {
        let mut doc = Document::default();
        // A quarter circle of radius 4 m about the origin, from (4 m, 0) to (0, 4 m).
        run(&mut doc, &["arc", "0,0", "4000,0", "0,4000"]);
        let arc = doc.state().objects.last().expect("the arc").id;
        doc.select(&[]);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "curtainwall");
        processor.submit(&mut doc, "fromcurves");
        doc.select(&[arc]);
        processor.submit(&mut doc, "");
        let made = walls(&doc);
        assert_eq!(
            made.len(),
            1,
            "one wall for the one arc: {:?}",
            processor.log()
        );
        let path = &made[0].inputs[PATH];
        assert!(path.len() > 2, "the arc is divided into several points");
        for p in path {
            let radius = p[0].hypot(p[1]);
            assert!((radius - 4000.0).abs() < 1e-6, "{p:?} is off the arc");
        }
        assert!(
            (path[0][0] - 4000.0).abs() < 1e-6,
            "starts at the arc's start"
        );
        let last = path.last().expect("an end");
        assert!(
            last[0].abs() < 1e-6 && (last[1] - 4000.0).abs() < 1e-6,
            "ends at its end"
        );
    }

    #[test]
    fn a_lean_or_a_zero_spacing_is_refused_for_a_curve() {
        assert_eq!(
            check_settings(10.0, 1500.0),
            Err(Message::new("error.curtaincurve.lean"))
        );
        assert_eq!(
            check_settings(0.0, 0.0),
            Err(Message::new("error.curtaincurve.across"))
        );
        assert_eq!(
            check_settings(0.0, -1.0),
            Err(Message::new("error.curtaincurve.across"))
        );
        assert!(check_settings(0.0, 1500.0).is_ok());
    }

    #[test]
    fn a_closed_curve_is_refused_and_a_sloped_one_too() {
        let closed = Curve::polyline(
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]],
            true,
        )
        .expect("a closed triangle");
        assert!(baseline(&closed, 1500.0, 1.0, None).is_err());
        let sloped = Curve::line([0.0, 0.0, 0.0], [4000.0, 0.0, 1000.0]).expect("a sloped line");
        assert!(baseline(&sloped, 1500.0, 1.0, None).is_err());
    }
}

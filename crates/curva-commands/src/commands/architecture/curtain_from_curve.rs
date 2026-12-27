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

/// The posts along an open polyline: one every `module` along its length, and every corner of it,
/// so the wall turns at each corner even where no post falls on it.
fn along_polyline(points: &[Point], module: f64) -> Vec<Point> {
    let Some((&first, rest)) = points.split_first() else {
        return Vec::new();
    };
    let mut out = vec![first];
    let (mut walked, mut next, mut from) = (0.0, module, first);
    for &to in rest {
        let length = (to[0] - from[0])
            .hypot(to[1] - from[1])
            .hypot(to[2] - from[2]);
        if length <= f64::EPSILON {
            continue;
        }
        while next < walked + length - f64::EPSILON {
            let t = (next - walked) / length;
            out.push([
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
                from[2] + (to[2] - from[2]) * t,
            ]);
            next += module;
        }
        walked += length;
        out.push(to);
        from = to;
    }
    out
}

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
    let mut points = match curve {
        Curve::Polyline {
            points,
            closed: false,
        } => along_polyline(points, module),
        _ => curve.divided_by_length(module).map_err(geometry)?,
    };
    if let Some(&end) = curve.divided(1).map_err(geometry)?.last() {
        let gap = points.last().map_or(f64::INFINITY, |last| {
            let (dx, dy, dz) = (end[0] - last[0], end[1] - last[1], end[2] - last[2]);
            dx.hypot(dy).hypot(dz) * unit
        });
        // A last bay under a quarter of the spacing is a sliver: spread the bays evenly instead.
        let sliver = gap < module * unit / 4.0 && gap >= TOLERANCE_MM && points.len() >= 2;
        if sliver {
            points = curve.divided(points.len() - 1).map_err(geometry)?;
        } else if gap >= TOLERANCE_MM {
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
    fn a_curve_of_ten_bays_gets_eleven_posts_one_module_apart() {
        let line = Curve::line([0.0, 0.0, 0.0], [15000.0, 0.0, 0.0]).expect("a line");
        let points = baseline(&line, 1500.0, 1.0, None).expect("a baseline");
        assert_eq!(points.len(), 11, "ten bays of 1.5 m");
        for pair in points.windows(2) {
            assert!((pair[1][0] - pair[0][0] - 1500.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_short_last_bay_is_kept_when_it_is_not_a_sliver() {
        // 14.9 m: nine full bays and a last bay of 1.4 m, which is more than a quarter of 1.5 m.
        let line = Curve::line([0.0, 0.0, 0.0], [14900.0, 0.0, 0.0]).expect("a line");
        let points = baseline(&line, 1500.0, 1.0, None).expect("a baseline");
        assert_eq!(points.len(), 11);
        assert!(
            (points[10][0] - 14900.0).abs() < 1e-6,
            "ends at the curve's end"
        );
        assert!(
            (points[9][0] - 13500.0).abs() < 1e-6,
            "the last full post stays on its module"
        );
    }

    #[test]
    fn a_sliver_last_bay_spreads_the_bays_evenly() {
        // 15.2 m: a last bay of 0.2 m is under a quarter of 1.5 m, so ten bays of 1.52 m instead.
        let line = Curve::line([0.0, 0.0, 0.0], [15200.0, 0.0, 0.0]).expect("a line");
        let points = baseline(&line, 1500.0, 1.0, None).expect("a baseline");
        assert_eq!(points.len(), 11, "ten bays, no sliver");
        for pair in points.windows(2) {
            assert!((pair[1][0] - pair[0][0] - 1520.0).abs() < 1e-6, "even bays");
        }
    }

    #[test]
    fn a_polyline_keeps_its_corners_even_where_no_post_falls_on_them() {
        // An L of 4 m then 4 m, with posts every 1.5 m along it: the corner at 4 m falls between
        // the posts at 3 m and 4.5 m, so it must still be a point of the wall, or the wall cuts it.
        let l = Curve::polyline(
            vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0], [4000.0, 4000.0, 0.0]],
            false,
        )
        .expect("an L");
        let points = baseline(&l, 1500.0, 1.0, None).expect("a baseline");
        assert!(
            points
                .iter()
                .any(|p| (p[0] - 4000.0).abs() < 1e-6 && p[1].abs() < 1e-6),
            "the corner at (4000, 0) is a point of the wall: {points:?}"
        );
        assert!(
            points
                .iter()
                .any(|p| (p[0] - 4000.0).abs() < 1e-6 && (p[1] - 4000.0).abs() < 1e-6),
            "the far end is a point: {points:?}"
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

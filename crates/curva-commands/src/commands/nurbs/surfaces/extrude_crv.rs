//! `ExtrudeCrv`, as in Rhino: pulls curves straight out of the plane being drawn on into
//! surfaces, or into solids from closed curves (`Solid`). The distance follows the mouse, or is
//! typed; Enter uses the last one. `BothSides` goes as far each way; `DeleteInput` takes the
//! curves away. Rhino's `Direction`, `ToBoundary`, `SplitAtTangents` and `SetBasePoint` are still
//! to come (`docs/commands/rhino-reference.md`).

use crate::Message;
use crate::commands::curves_of;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value};
use curva_document::Shape;
use curva_kernel::{Curve, Point, cross, nested_groups, unit};

/// Shortest extrusion treated as real, in the model's units: far below a real length whether the
/// model is in millimetres or metres, so it refuses only a zero distance.
const SHORTEST: f64 = 1e-9;
const SOLID: &str = "Solid";
const BOTH_SIDES: &str = "BothSides";
const DELETE_INPUT: &str = "DeleteInput";
const DIRECTION: &str = "Direction";

/// The start of the first curve: where the distance is measured from, and the direction starts.
fn base_of(cx: &Context<'_>) -> Option<Point> {
    chosen(cx)
        .first()
        .and_then(|(_, curve)| curve.sample().ok())
        .and_then(|points| points.first().copied())
}

/// The direction given by a second point picked from the base, when `Direction` is on and the
/// point is there: the unit vector from the base to it.
/// Whether a straight curve runs along `direction`: such a line has no single plane, so only its own
/// way is refused.
fn runs_along(curve: &Curve, direction: Point) -> bool {
    let Ok(pts) = curve.sample() else {
        return false;
    };
    let (Some(&p0), Some(&p1)) = (pts.first(), pts.last()) else {
        return false;
    };
    let a = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let Some(a) = unit(a) else { return false };
    let straight = pts.iter().all(|q| {
        let v = [q[0] - p0[0], q[1] - p0[1], q[2] - p0[2]];
        cross(a, v).iter().all(|x| x.abs() < 1e-9)
    });
    straight && cross(a, direction).iter().all(|x| x.abs() < 1e-9)
}

/// The normal of a flat curve's plane, when the curve is flat and not a straight line.
fn flat_normal(curve: &Curve) -> Option<Point> {
    if !curve.is_planar(1e-6).ok()? {
        return None;
    }
    let pts = curve.sample().ok()?;
    let p0 = *pts.first()?;
    let a = pts
        .iter()
        .map(|q| [q[0] - p0[0], q[1] - p0[1], q[2] - p0[2]])
        .find(|v| v.iter().any(|c| c.abs() > 1e-9))?;
    let n = pts
        .iter()
        .map(|q| cross(a, [q[0] - p0[0], q[1] - p0[1], q[2] - p0[2]]))
        .max_by(|x, y| {
            x.iter()
                .map(|c| c * c)
                .sum::<f64>()
                .total_cmp(&y.iter().map(|c| c * c).sum::<f64>())
        })?;
    unit(n)
}

fn directed(cx: &Context<'_>, base: Point) -> Option<Point> {
    if !cx.toggle(DIRECTION) {
        return None;
    }
    let Some(Value::Point(to)) = cx.values.get(1) else {
        return None;
    };
    let v = [to[0] - base[0], to[1] - base[1], to[2] - base[2]];
    unit(v)
}

/// Where the distance is answered: after the direction point, when there is one.
fn distance_index(cx: &Context<'_>) -> usize {
    if cx.toggle(DIRECTION) { 2 } else { 1 }
}

/// The recipe.
#[derive(Default)]
pub struct ExtrudeCrv;

/// The curves chosen, leaving out points.
fn chosen(cx: &Context<'_>) -> Vec<(u64, Curve)> {
    let Some(Value::Objects(ids)) = cx.values.first() else {
        return Vec::new();
    };
    curves_of(cx.doc, ids)
        .into_iter()
        .filter(|(_, curve)| !matches!(curve, Curve::Point { .. }))
        .collect()
}

/// Straight out of the plane being drawn on.
fn up(cx: &Context<'_>) -> Point {
    let [x, y] = cx.plane();
    unit(cross(x, y)).unwrap_or([0.0, 0.0, 1.0])
}

impl Recipe for ExtrudeCrv {
    const NAME: &'static str = "extrudecrv";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(SOLID, true),
        OptionDef::toggle(BOTH_SIDES, false),
        OptionDef::toggle(DELETE_INPUT, false),
        OptionDef::toggle(DIRECTION, false),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.extrudecrv.objects")
                .curves()
                .offering(&[]),
        ];
        // Where the distance is measured from: the start of the first curve.
        if let Some(base) = base_of(cx) {
            // `Direction`: a second point from the base sets the way it goes, before the distance.
            if cx.toggle(DIRECTION) {
                steps.push(StepDef::point("prompt.extrudecrv.direction").from(base));
            }
            let axis = directed(cx, base).unwrap_or_else(|| up(cx));
            steps.push(
                StepDef::along("prompt.extrudecrv.distance", base, axis)
                    .remembered_length("Distance", 10.0),
            );
        }
        steps
    }

    fn check(&self, cx: &Context<'_>) -> Result<(), Message> {
        if let Some(distance) = cx.values.get(distance_index(cx)).and_then(Value::number)
            && distance.abs() <= SHORTEST
        {
            return Err(Message::new("error.bad_distance"));
        }
        Ok(())
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(distance) = cx
            .values
            .get(distance_index(cx))
            .and_then(Value::number)
            .filter(|d| d.abs() > SHORTEST)
        else {
            return Ok(Made::default());
        };
        // The way it goes: the direction point's when there is one, else out of the plane.
        let direction = base_of(cx)
            .and_then(|base| directed(cx, base))
            .unwrap_or_else(|| up(cx));
        let options = curva_document::ExtrudeOptions {
            solid: cx.toggle(SOLID),
            both_sides: cx.toggle(BOTH_SIDES),
            delete_input: cx.toggle(DELETE_INPUT),
            distance,
            direction,
        };
        let curves = chosen(cx);
        // A direction in the plane of a flat curve extrudes nothing: say so, not the kernel's code.
        if curves.iter().any(|(_, curve)| {
            runs_along(curve, direction)
                || flat_normal(curve).is_some_and(|n| {
                    (direction[0] * n[0] + direction[1] * n[1] + direction[2] * n[2]).abs() < 1e-9
                })
        }) {
            return Err(Message::new("error.extrude_in_plane"));
        }
        // As in Rhino, closed curves made solid are grouped: an outline and the curves inside
        // it become one solid with holes. Everything else is extruded on its own.
        let (closed, open): (Vec<_>, Vec<_>) = curves
            .iter()
            .cloned()
            .partition(|(_, curve)| options.solid && curve.is_closed().unwrap_or(false));
        let outlines: Vec<Curve> = closed.iter().map(|(_, curve)| curve.clone()).collect();
        let groups: Vec<Vec<(u64, Curve)>> = open
            .into_iter()
            .map(|member| vec![member])
            .chain(
                nested_groups(&outlines, options.direction)
                    .into_iter()
                    .map(|group| group.iter().map(|&i| closed[i].clone()).collect()),
            )
            .collect();
        let mut made = Made::default();
        for group in groups {
            let ids: Vec<u64> = group.iter().map(|(id, _)| *id).collect();
            let members: Vec<Curve> = group.into_iter().map(|(_, curve)| curve).collect();
            let body = options
                .body(&members)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            made.derived.push(Derived {
                shape: Shape::Body(body),
                from: ids[0],
                history: Some(curva_document::Recipe::extrude(&ids, &options)),
            });
        }
        if options.delete_input {
            made.remove = curves.iter().map(|(id, _)| *id).collect();
        }
        made.message = Some(Message::with(
            "done.extrudecrv",
            vec![made.derived.len().to_string()],
        ));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-6 * b.abs().max(1.0)
    }

    fn selected_square(doc: &mut Document) -> u64 {
        let id = doc.add(
            Curve::polyline(
                vec![
                    [0.0; 3],
                    [10.0, 0.0, 0.0],
                    [10.0, 10.0, 0.0],
                    [0.0, 10.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[id]);
        id
    }

    #[test]
    fn a_closed_curve_becomes_a_solid_and_the_curve_stays() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        let mut processor = run(&mut doc, &["extrudecrv"]);
        assert!(!processor.preview(&doc, None, "5").is_empty());
        processor.submit(&mut doc, "5");
        assert_eq!(doc.state().objects.len(), 2);
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), 500.0));
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// A unit box and one of its level edges.
    fn box_and_level_edge(doc: &mut Document) -> (u64, usize) {
        let body = curva_kernel::Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap();
        let corners = body.corner_points().unwrap();
        let edge = (0..12)
            .find(|e| {
                let ends = body.corners_of_edges(&[*e]).unwrap();
                (corners[ends[0]][2] - corners[ends[1]][2]).abs() < 1e-9
            })
            .unwrap();
        (doc.add_body(body), edge)
    }

    #[test]
    fn an_edge_picked_with_ctrl_shift_stands_in_for_a_curve() {
        let mut doc = Document::default();
        let picked = box_and_level_edge(&mut doc);
        doc.select_edges(&[picked]);
        run(&mut doc, &["extrudecrv", "2"]);
        // The box and the surface swept from its edge; the edge lent as a curve is gone again.
        assert_eq!(doc.state().objects.len(), 2);
        let surface = doc.state().objects[1].shape.body().unwrap();
        assert!(close(surface.area().unwrap(), 2.0));
    }

    #[test]
    fn an_edge_picked_during_the_command_answers_with_enter() {
        let mut doc = Document::default();
        let picked = box_and_level_edge(&mut doc);
        let mut processor = run(&mut doc, &["extrudecrv"]);
        doc.select_edges(&[picked]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "2");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn solid_off_leaves_an_open_surface() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        run(&mut doc, &["extrudecrv", "Solid", "2"]);
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(!body.is_solid());
        assert!(close(body.area().unwrap(), 80.0));
    }

    /// `Direction`: the second point, picked from the base, sets the way it goes (here -x), and the
    /// distance is along that way.
    #[test]
    fn direction_sends_the_extrusion_along_the_picked_way() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        run(&mut doc, &["extrudecrv", "direction", "-1,0,1", "3"]);
        let (low, high) = doc.state().objects[1]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!(
            close(low[0], -3.0 / 2f64.sqrt()) && close(high[0], 10.0),
            "{low:?} {high:?}"
        );
    }

    /// A direction lying in the plane of a flat curve is refused with a message, and nothing is made.
    #[test]
    fn a_direction_in_the_curves_plane_is_refused_with_a_message() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        let processor = run(&mut doc, &["extrudecrv", "direction", "-1,0", "3"]);
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("plane"), "{last}");
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// A straight line has no single plane: sideways along the floor makes a flat sheet.
    #[test]
    fn a_line_on_the_floor_extrudes_sideways_into_a_flat_sheet() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["extrudecrv", "direction", "0,1", "3"]);
        assert_eq!(doc.state().objects.len(), 2);
        let (_, high) = doc.state().objects[1]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!(close(high[1], 3.0), "{high:?}");
    }

    /// Along the line itself there is no way to extrude: refused with a message.
    #[test]
    fn a_line_extruded_along_itself_is_refused() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let processor = run(&mut doc, &["extrudecrv", "direction", "1,0", "3"]);
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("plane"), "{last}");
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn both_sides_goes_up_and_down() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        run(&mut doc, &["extrudecrv", "b", "3"]);
        let (low, high) = doc.state().objects[1]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!(close(low[2], -3.0) && close(high[2], 3.0));
    }

    #[test]
    fn enter_repeats_the_last_distance() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        run(&mut doc, &["extrudecrv", "4"]);
        let id = doc.state().objects[0].id;
        doc.select(&[id]);
        run(&mut doc, &["extrudecrv", ""]);
        let body = doc.state().objects[2].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), 400.0));
    }

    #[test]
    fn a_short_extrusion_is_taken_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        selected_square(&mut doc);
        run(&mut doc, &["extrudecrv", "0.001"]);
        assert_eq!(doc.state().objects.len(), 2);
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.volume().unwrap(), 0.1));
    }

    #[test]
    fn curves_inside_an_outline_make_holes_in_one_solid() {
        let mut doc = Document::default();
        let outline = selected_square(&mut doc);
        let a = doc.add(Curve::circle([3.0, 5.0, 0.0], 1.0).unwrap());
        let b = doc.add(Curve::circle([7.0, 5.0, 0.0], 1.0).unwrap());
        let apart = doc.add(Curve::circle([30.0, 0.0, 0.0], 1.0).unwrap());
        doc.select(&[outline, a, b, apart]);
        run(&mut doc, &["extrudecrv", "2"]);
        let bodies: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.body())
            .map(|body| body.volume().unwrap())
            .collect();
        let pi = std::f64::consts::PI;
        assert_eq!(bodies.len(), 2, "one solid with holes, one cylinder");
        assert!(close(bodies[0], 2.0 * (100.0 - 2.0 * pi)));
        assert!(close(bodies[1], 2.0 * pi));
    }

    #[test]
    fn an_open_curve_becomes_a_surface() {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [4.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["extrudecrv", "3"]);
        let body = doc.state().objects[1].shape.body().unwrap();
        assert!(close(body.area().unwrap(), 12.0));
    }

    #[test]
    fn delete_input_takes_the_curve_away() {
        let mut doc = Document::default();
        selected_square(&mut doc);
        run(&mut doc, &["extrudecrv", "deleteinput", "5"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(doc.state().objects[0].shape.body().is_some());
    }
}

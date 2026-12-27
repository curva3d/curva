//! Helpers several commands in this tab share.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::edit::parts::of_parts;
use crate::recipe::Context;
use crate::recipe::Made;
use crate::recipe::StepDef;
use curva_document::{Document, Object, Shape};
use curva_kernel::Point;
use curva_kernel::dot;
use curva_kernel::sub;

/// The box around the boxes given, as its lowest and highest corners.
fn around(boxes: impl Iterator<Item = (Point, Point)>) -> Option<(Point, Point)> {
    boxes.reduce(|(lo, hi), (a, b)| {
        (
            std::array::from_fn(|i| lo[i].min(a[i])),
            std::array::from_fn(|i| hi[i].max(b[i])),
        )
    })
}

/// An object's extent, a block's from what it draws, and an OPO object's (a wall's, a door's)
/// from its built copy, which is what it draws.
pub(crate) fn bounds_of(doc: &Document, object: &Object) -> Option<(Point, Point)> {
    let instance = match &object.shape {
        Shape::Opo(_) => doc.opo_object(object.id)?.instance(),
        _ => object.shape.as_instance(),
    };
    let Some(instance) = instance else {
        return object.shape.bounds();
    };
    around(
        doc.instance_shapes(&instance)
            .iter()
            .filter_map(|(shape, _)| shape.bounds()),
    )
}

/// The middle of a box.
pub(crate) fn middle((low, high): (Point, Point)) -> Point {
    std::array::from_fn(|i| f64::midpoint(low[i], high[i]))
}

/// The middle of the box around what changes when the objects `ids` do, where Rhino's Move, Copy
/// and Scale start when Enter is pressed for a point (measured in Rhino 8): around the objects
/// together, a block by what it draws; or, when they are the objects of parts picked with
/// Ctrl+Shift or of picked control points, around those points.
pub(crate) fn box_centre(cx: &Context<'_>, ids: &[u64]) -> Option<Point> {
    let extent = if of_parts(cx, ids) {
        let points = cx.doc.picked_part_points().ok()?;
        around(points.into_iter().map(|p| (p, p)))
    } else {
        around(
            cx.doc
                .state()
                .objects
                .iter()
                .filter(|o| ids.contains(&o.id))
                .filter_map(|o| bounds_of(cx.doc, o)),
        )
    };
    extent.map(middle)
}

/// Every chosen object deformed by `map`: surfaces and solids face by face, curves by their
/// control points.
pub(crate) fn deform_all(
    cx: &Context<'_>,
    ids: &[u64],
    map: &dyn Fn(Point) -> Point,
    done: &'static str,
) -> Result<Made, Message> {
    let mut made = Made::default();
    // Hidden objects and those on locked layers never move; they count with the objects left.
    let (kept, locked) = movable(cx.doc, ids);
    let ids = kept.as_slice();
    let mut skipped = locked;
    for object in cx
        .doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
    {
        let shape = match &object.shape {
            Shape::Curve(c) => Shape::Curve(c.deformed(map).map_err(|e| failed(&e))?),
            Shape::Body(b) => Shape::Body(b.deformed(map).map_err(|e| failed(&e))?),
            // Each point moved, as Rhino deforms a mesh; a SubD by its cage.
            Shape::Mesh(m) => Shape::Mesh(m.deformed(map)),
            Shape::SubD(s) => Shape::SubD(s.deformed(map)),
            // A block is deformed by exploding it first, as in Rhino; text keeps its shape; an
            // OPO object is rebuilt from its own values, never bent.
            Shape::Instance(_) | Shape::Annotation(_) | Shape::Opo(_) => {
                skipped += 1;
                continue;
            }
        };
        made.replace.push((object.id, shape));
    }
    // Nothing could be edited: an error, so there is no undo step for nothing.
    if made.replace.is_empty() && skipped > 0 {
        return Err(Message::new("error.deform_none"));
    }
    let count = made.replace.len().to_string();
    made.message = Some(if skipped > 0 {
        Message::with(skipped_key(done), vec![count, skipped.to_string()])
    } else {
        Message::with(done, vec![count])
    });
    Ok(made)
}

/// The reply key for a deformation that also left some objects alone: the same words as its
/// `done` key, with the count of objects that cannot be edited this way.
fn skipped_key(done: &'static str) -> &'static str {
    match done {
        "done.bend" => "done.bend_skipped",
        "done.taper" => "done.taper_skipped",
        "done.twist" => "done.twist_skipped",
        "done.flow" => "done.flow_skipped",
        "done.cageedit" => "done.cageedit_skipped",
        _ => done,
    }
}

/// Steps shared by the axis deformations: objects, the axis's start and end.
pub(crate) fn axis_steps(
    cx: &Context<'_>,
    objects_prompt: &'static str,
    last: Option<StepDef>,
) -> Vec<StepDef> {
    let mut steps = vec![StepDef::objects(objects_prompt)];
    if !cx.values.is_empty() {
        steps.push(StepDef::point("prompt.deform.axis_start"));
    }
    if let Some(a) = point(cx, 1) {
        steps.push(StepDef::point("prompt.deform.axis_end").from(a));
    }
    if cx.values.len() >= 3
        && let Some(last) = last
    {
        steps.push(last);
    }
    steps
}

/// Where a point sits along an axis: from 0 at its start to 1 at its end, clamped, and the
/// pieces of the point along and around it.
pub(crate) fn along_axis(p: Point, start: Point, end: Point) -> (f64, Point, Point) {
    let axis = sub(end, start);
    let length = dot(axis, axis).sqrt().max(1e-12);
    let e = axis.map(|v| v / length);
    let d = sub(p, start);
    let s = dot(d, e);
    let foot = plus(start, e, s);
    ((s / length).clamp(0.0, 1.0), foot, sub(p, foot))
}

/// Splits the objects `ids` into those a transform may move and the number it must leave alone:
/// hidden objects, and objects on a locked layer, never move. The number is named in the line
/// the command prints, so nothing is left out in silence.
pub(crate) fn movable(doc: &Document, ids: &[u64]) -> (Vec<u64>, usize) {
    let mut kept = Vec::new();
    let mut left = 0;
    for id in ids {
        let fixed = doc
            .state()
            .objects
            .iter()
            .find(|object| object.id == *id)
            .is_some_and(|object| object.hidden || doc.state().layer_locked(object.layer));
        if fixed {
            left += 1;
        } else {
            kept.push(*id);
        }
    }
    (kept, left)
}

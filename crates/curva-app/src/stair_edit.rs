//! A stair's point grips (spec `docs/specs/stairs.md`): the points of its path, which the walls
//! and slabs' corner grips carry too. Dragging one moves that point of that stair; the stair is
//! built again, its flights and treads following the new path.

use curva_architecture::stairs::{self, PATH};
use curva_document::Document;
use curva_document::opo::OpoObject;
use curva_kernel::{Body, Curve, Point};

/// The points of the selected stairs, each with its stair.
pub(crate) fn selected_points(doc: &Document) -> Vec<(u64, Point)> {
    let mut points = Vec::new();
    for id in doc.selection() {
        let stair = doc.opo_object(id).filter(|o| stairs::is_stair(&o.opo_type));
        for path in stair.into_iter().filter_map(|s| s.inputs.get(PATH)) {
            points.extend(path.iter().map(|&p| (id, p)));
        }
    }
    points
}

/// The stair with the point at `from` moved to `to`. The height stays: a stair is drawn in plan.
fn moved(stair: &OpoObject, from: Point, to: Point) -> OpoObject {
    let mut stair = stair.clone();
    for p in stair.inputs.values_mut().flatten() {
        if *p == from {
            *p = [to[0], to[1], p[2]];
        }
    }
    stair
}

/// Whether `id` is a stair.
pub(crate) fn is_stair(doc: &Document, id: u64) -> bool {
    doc.opo_object(id)
        .is_some_and(|o| stairs::is_stair(&o.opo_type))
}

/// Moves a point of a stair, as one undo step. A corner dragged off its right angle makes the
/// stair another kind: it takes that kind and keeps every value it had, so dragging back restores
/// it. `Ok(false)` when nothing moved; `Err` gives the reason when the new kind cannot be built,
/// and the stair stays as it was.
pub(crate) fn move_point(
    doc: &mut Document,
    id: u64,
    from: Point,
    to: Point,
) -> Result<bool, curva_commands::Message> {
    if !is_stair(doc, id) || (from[0], from[1]) == (to[0], to[1]) {
        return Ok(false);
    }
    let Some(before) = doc.opo_object(id) else {
        return Ok(false);
    };
    let mut next = moved(before, from, to);
    let path = next.inputs.get(PATH).cloned().unwrap_or_default();
    if next.opo_type == stairs::SPIRAL {
        // A spiral keeps its kind; only its radius follows the drag.
        follow_radius(&mut next, doc.state().unit.millimetres());
        doc.edit_opo(id, |stair| *stair = next);
        return Ok(true);
    }
    let kind = stairs::kind_for(&path);
    if kind != next.opo_type {
        let unit = doc.state().unit.millimetres();
        stairs::solids(kind, &path, &next.values, unit).map_err(|e| {
            curva_commands::Message::with("error.stair.kind", vec![kind.to_owned(), e.to_string()])
        })?;
        next.opo_type = kind.to_owned();
    }
    doc.edit_opo(id, |stair| *stair = next);
    Ok(true)
}

/// A spiral's outer diameter is the drawn distance from its centre to its second point, so it
/// follows the drag. Nothing changes for another kind of stair.
fn follow_radius(stair: &mut OpoObject, unit: f64) {
    let Some(path) = stair.inputs.get(PATH) else {
        return;
    };
    if let [centre, edge] = path.as_slice() {
        let radius = (edge[0] - centre[0]).hypot(edge[1] - centre[1]);
        stair.values.insert(
            "outer_diameter".to_owned(),
            (2.0 * radius * unit / 1000.0).into(),
        );
    }
}

/// What the drag shows while it lasts: the path as a line, and the stair when the new path is one
/// it can have.
pub(crate) fn preview(doc: &Document, id: u64, from: Point, to: Point) -> (Vec<Curve>, Vec<Body>) {
    let Some(mut stair) = doc.opo_object(id).map(|stair| moved(stair, from, to)) else {
        return (Vec::new(), Vec::new());
    };
    if stair.opo_type == stairs::SPIRAL {
        follow_radius(&mut stair, doc.state().unit.millimetres());
    }
    let Some(path) = stair.inputs.get(PATH) else {
        return (Vec::new(), Vec::new());
    };
    let lines = Curve::polyline(path.clone(), false).into_iter().collect();
    let unit = doc.state().unit.millimetres();
    // A path the stair cannot be built on keeps the stair it was before the drag, which was built;
    // the stair does not vanish while it is dragged.
    let solids = stairs::solids(&stair.opo_type, path, &stair.values, unit)
        .or_else(|_| {
            let before = doc.opo_object(id)?;
            let kept = before.inputs.get(PATH)?;
            stairs::solids(&before.opo_type, kept, &before.values, unit)
        })
        .unwrap_or_default();
    (lines, solids)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_stair() -> (Document, u64) {
        let mut doc = Document::default();
        let mut stair = OpoObject::new(stairs::STRAIGHT)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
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
    fn a_corner_dragged_off_its_right_angle_changes_kind_and_back() {
        let mut doc = Document::default();
        let mut stair = OpoObject::new(stairs::L_SHAPED).with_input(
            PATH,
            vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]],
        );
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
        let values = doc.opo_object(id).expect("the stair").values.clone();
        let (corner, off) = ([3000.0, 0.0, 0.0], [4500.0, -1500.0, 0.0]);
        assert!(move_point(&mut doc, id, corner, off).is_ok_and(|moved| moved));
        let walk = doc.opo_object(id).expect("the stair");
        assert_eq!(walk.opo_type, stairs::WALKLINE);
        assert_eq!(walk.values, values);
        assert!(move_point(&mut doc, id, off, corner).is_ok_and(|moved| moved));
        let back = doc.opo_object(id).expect("the stair");
        assert_eq!(back.opo_type, stairs::L_SHAPED);
        assert_eq!(back.values, values);
    }

    #[test]
    fn a_selected_stair_shows_its_points_and_one_drags() {
        let (mut doc, id) = one_stair();
        assert!(selected_points(&doc).is_empty());
        doc.select(&[id]);
        assert_eq!(selected_points(&doc).len(), 2);
        let (from, to) = ([4000.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
        let (lines, solids) = preview(&doc, id, from, to);
        assert_eq!(lines.len(), 1);
        assert!(!solids.is_empty());
        assert!(move_point(&mut doc, id, from, to).is_ok_and(|moved| moved));
        assert_eq!(doc.opo_object(id).expect("the stair").inputs[PATH][1], to);
        doc.undo();
        assert_eq!(doc.opo_object(id).expect("the stair").inputs[PATH][1], from);
    }
}

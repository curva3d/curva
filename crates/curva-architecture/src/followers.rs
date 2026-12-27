//! Followers: the slabs and roofs whose outline is their walls' outline. When a change moves,
//! re-thicknesses, re-types, re-heights or deletes walls, each follower made from them takes its new
//! outline inside that same undo step. The document calls [`update`] once per change, through its
//! follower hook. A follower whose walls no longer close keeps its last outline, and one line on the
//! command bar says so, once for the change.

use crate::roofs::ROOF_TYPE;
use crate::slab_walls::{
    FOLLOWS, courtyards_of, holes_for_record, outline_for_record, record_of, record_value,
};
use crate::slabs;
use crate::slabs::SLAB_TYPE;
use curva_document::Document;
use curva_document::Shape;
use curva_document::follows_walls::FollowsWalls;
use curva_document::follows_walls::{Courtyard, hole_after_overhang};
use curva_document::opo::BOUNDARY;
use curva_kernel::Point;

/// The kinds of follower, by OPO type: a slab or a roof made from walls.
const KINDS: &[&str] = &[SLAB_TYPE, ROOF_TYPE];

/// The follower hook: updates each follower whose walls the change touched, and says whether any
/// outline changed. Its outlines are set without a record of their own, so they are one step with
/// the change that moved their walls.
pub fn update(doc: &mut Document, touched: &[u64]) -> bool {
    // Spaces first: a slab from a space is worked out from its space's new boundary.
    let spaces = crate::slab_spaces::update(doc, touched);
    let followers: Vec<(u64, FollowsWalls, Vec<Courtyard>)> =
        doc.state()
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo) if KINDS.contains(&opo.opo_type.as_str()) => record_of(&opo.values)
                    .map(|record| (object.id, record, courtyards_of(&opo.values))),
                _ => None,
            })
            .filter(|(_, record, courtyards)| {
                record.walls.iter().any(|wall| touched.contains(wall))
                    || courtyards
                        .iter()
                        .any(|c| c.walls.iter().any(|wall| touched.contains(wall)))
            })
            .collect();
    let mut changed = false;
    let mut gap = None;
    for (id, record, courtyards) in followers {
        match outline_for_record(doc, &record) {
            Ok(loops) => {
                if let Some(outline) = loops.into_iter().next() {
                    set_boundary(doc, id, outline);
                    changed = true;
                }
            }
            Err(message) => {
                gap = gap.or(Some(message));
                continue;
            }
        }
        // Each courtyard's hole goes to the slab or roof as its hole inputs; an eave going out over it shrinks it
        // by the follower's own offset, which is the overhang of a roof and zero for a slab.
        match holes_for_record(doc, &courtyards) {
            Ok(holes) => {
                let holes: Vec<Vec<Point>> = holes
                    .iter()
                    .map(|hole| hole_after_overhang(hole, record.offset))
                    .collect();
                set_holes(doc, id, &holes);
            }
            Err(message) => gap = gap.or(Some(message)),
        }
    }
    if let Some(message) = gap {
        curva_document::log_file::say("ui.followers_gap", Vec::new(), &message);
    }
    changed || spaces
}

/// Puts the courtyard holes on a follower as its hole inputs, replacing any it had, without recording a step.
fn set_holes(doc: &mut Document, id: u64, holes: &[Vec<Point>]) {
    let Some(mut object) = doc.opo_object(id).cloned() else {
        return;
    };
    object.inputs.retain(|key, _| !key.starts_with("hole "));
    for (n, hole) in holes.iter().enumerate() {
        object.inputs.insert(slabs::hole(n), hole.clone());
    }
    doc.replace_shape(id, Shape::Opo(object));
}

/// The followers (slab, roof) whose walls include any of `walls`, named once each, slab first. Deleting walls
/// does not run the follower hook, so these keep their last outline; the delete says so, naming them.
#[must_use]
pub fn followers_of_walls(doc: &Document, walls: &[u64]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();
    for object in &doc.state().objects {
        let Shape::Opo(opo) = &object.shape else {
            continue;
        };
        let name = match opo.opo_type.as_str() {
            SLAB_TYPE => "the slab",
            ROOF_TYPE => "the roof",
            _ => continue,
        };
        let Some(record) = record_of(&opo.values) else {
            continue;
        };
        if record.walls.iter().any(|wall| walls.contains(wall)) && !names.contains(&name) {
            names.push(name);
        }
    }
    names.sort_by_key(|name| *name != "the slab");
    names
}

/// Puts the walls a change made in the records of the followers that named the old wall. Each entry is an old
/// wall and the walls it became, in order: a split or a trim gives its pieces, a join gives the wall that kept
/// its place. A wall that is not in a record changes nothing. The command makes this part of its own undo step,
/// and the hook that follows rebuilds the outlines from the new walls.
pub fn remap_walls(doc: &mut Document, remap: &[(u64, Vec<u64>)]) {
    let affected: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| match &object.shape {
            Shape::Opo(opo) if KINDS.contains(&opo.opo_type.as_str()) => {
                record_of(&opo.values).map(|record| (object.id, record))
            }
            _ => None,
        })
        .filter(|(_, record)| {
            record
                .walls
                .iter()
                .any(|wall| remap.iter().any(|(old, _)| old == wall))
        })
        .map(|(id, _)| id)
        .collect();
    for id in affected {
        let Some(record) = doc.opo_object(id).and_then(|o| record_of(&o.values)) else {
            continue;
        };
        let mut walls: Vec<u64> = Vec::new();
        for wall in &record.walls {
            let became: Vec<u64> = match remap.iter().find(|(old, _)| old == wall) {
                Some((_, to)) => to.clone(),
                None => vec![*wall],
            };
            for id in became {
                if !walls.contains(&id) {
                    walls.push(id);
                }
            }
        }
        let updated = FollowsWalls { walls, ..record };
        doc.edit_opo(id, |o| {
            o.values.insert(FOLLOWS.to_owned(), record_value(&updated));
        });
    }
}

/// Puts `outline` on a follower without recording a step: the change that called the hook is the
/// step, and an undo of it restores the follower too.
fn set_boundary(doc: &mut Document, id: u64, outline: Vec<Point>) {
    let Some(mut object) = doc.opo_object(id).cloned() else {
        return;
    };
    object.inputs.insert(BOUNDARY.to_owned(), outline);
    doc.replace_shape(id, Shape::Opo(object));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walls::WALL_TYPE;
    use curva_document::floor_area::Measure;
    use curva_document::opo::{OpoObject, PATH};
    use serde_json::json;

    /// A wall of `thickness_m` metres, from `a` to `b`, in millimetres.
    fn wall(a: Point, b: Point, thickness_m: f64) -> OpoObject {
        let mut object = OpoObject::new(WALL_TYPE).with_input(PATH, vec![a, b]);
        let mut values = serde_json::Map::new();
        values.insert("layers".into(), json!([{ "thickness": thickness_m }]));
        values.insert("unconnected_height".into(), json!(3.0));
        object.values = values;
        object
    }

    /// A follower of `record`, with the outline it has now.
    fn follower(kind: &str, record: &FollowsWalls, outline: Vec<Point>) -> OpoObject {
        let mut object = OpoObject::new(kind).with_input(BOUNDARY, outline);
        object
            .values
            .insert(FOLLOWS.to_owned(), record_value(record));
        object
    }

    /// An 8000 by 6000 mm house of four 300 mm walls, with a slab and a roof (500 mm overhang)
    /// following them. Returns the document, the walls, the slab and the roof.
    fn house() -> (Document, Vec<u64>, u64, u64) {
        curva_document::set_follower_hook(update);
        let mut doc = Document::default();
        let p = |x: f64, y: f64| [x, y, 0.0];
        let corners = [
            (p(0.0, 0.0), p(8000.0, 0.0)),
            (p(8000.0, 0.0), p(8000.0, 6000.0)),
            (p(8000.0, 6000.0), p(0.0, 6000.0)),
            (p(0.0, 6000.0), p(0.0, 0.0)),
        ];
        let walls: Vec<u64> = corners
            .into_iter()
            .map(|(a, b)| doc.add_opo(wall(a, b, 0.3)))
            .collect();
        let slab_record = FollowsWalls {
            walls: walls.clone(),
            measure: Measure::Outer,
            offset: 0.0,
        };
        let roof_record = FollowsWalls {
            walls: walls.clone(),
            measure: Measure::Outer,
            offset: 500.0,
        };
        let slab_outline =
            outline_for_record(&doc, &slab_record).expect("the walls close")[0].clone();
        let roof_outline =
            outline_for_record(&doc, &roof_record).expect("the walls close")[0].clone();
        let slab = doc.add_opo(follower(SLAB_TYPE, &slab_record, slab_outline));
        let roof = doc.add_opo(follower(ROOF_TYPE, &roof_record, roof_outline));
        (doc, walls, slab, roof)
    }

    fn extent(doc: &Document, id: u64) -> (f64, f64) {
        let outline = doc
            .opo_object(id)
            .and_then(|o| o.inputs.get(BOUNDARY))
            .expect("an outline");
        let xs = outline.iter().map(|p| p[0]);
        let max = xs.clone().fold(f64::MIN, f64::max);
        let min = xs.fold(f64::MAX, f64::min);
        (min, max)
    }

    #[test]
    fn a_wall_thicker_by_100_mm_widens_its_slab_and_roof_together_and_one_undo_puts_both_back() {
        let (mut doc, walls, slab, roof) = house();
        let (slab_before, roof_before) = (extent(&doc, slab), extent(&doc, roof));
        // The east wall grows from 300 to 400 mm: its outer face moves out by 50 mm.
        doc.edit_opo(walls[1], |object| {
            object
                .values
                .insert("layers".into(), json!([{ "thickness": 0.4 }]));
        });
        let (slab_after, roof_after) = (extent(&doc, slab), extent(&doc, roof));
        assert!(
            (slab_after.1 - slab_before.1 - 50.0).abs() < 1e-6,
            "slab {slab_after:?}"
        );
        assert!(
            (roof_after.1 - roof_before.1 - 50.0).abs() < 1e-6,
            "roof {roof_after:?}"
        );
        assert!(doc.undo(), "the change is one undo step");
        assert_eq!(extent(&doc, slab), slab_before);
        assert_eq!(extent(&doc, roof), roof_before);
    }

    #[test]
    #[ignore = "waiting for check/wall-day-review: a moved wall lengthens its neighbours there"]
    fn moving_a_wall_moves_its_slab_and_roof_and_one_undo_puts_both_back() {
        let (mut doc, walls, slab, roof) = house();
        let (slab_before, roof_before) = (extent(&doc, slab), extent(&doc, roof));
        // The east wall moves 500 mm east; with its neighbours lengthened, the outer face moves too.
        doc.edit_opo(walls[1], |object| {
            for point in object.inputs.get_mut(PATH).into_iter().flatten() {
                point[0] += 500.0;
            }
        });
        assert!((extent(&doc, slab).1 - slab_before.1 - 500.0).abs() < 1e-6);
        assert!((extent(&doc, roof).1 - roof_before.1 - 500.0).abs() < 1e-6);
        assert!(doc.undo());
        assert_eq!(extent(&doc, slab), slab_before);
        assert_eq!(extent(&doc, roof), roof_before);
    }

    #[test]
    fn deleting_a_wall_leaves_the_slab_and_roof_with_their_last_outline_and_names_them() {
        let (mut doc, walls, slab, roof) = house();
        let before = extent(&doc, slab);
        assert_eq!(
            followers_of_walls(&doc, &walls[..1]),
            vec!["the slab", "the roof"]
        );
        assert!(followers_of_walls(&doc, &[999_999]).is_empty());
        doc.remove(&walls[..1]);
        assert_eq!(extent(&doc, slab), before);
        assert!(doc.opo_object(roof).is_some());
    }

    #[test]
    fn a_split_wall_keeps_both_followers_and_a_piece_made_thicker_moves_both_and_one_undo_each() {
        let (mut doc, walls, slab, roof) = house();
        let (slab_before, roof_before) = (extent(&doc, slab), extent(&doc, roof));
        let split_before = doc.state().clone();
        // The east wall is split at its middle, as the command does: its first half keeps its id, the far half is
        // a new wall, and the followers' records take both, all in one change.
        let east = walls[1];
        let far = doc.add_opo(wall([8000.0, 3000.0, 0.0], [8000.0, 6000.0, 0.0], 0.3));
        let mut first = doc.opo_object(east).cloned().expect("the east wall");
        first.inputs.insert(
            PATH.to_owned(),
            vec![[8000.0, 0.0, 0.0], [8000.0, 3000.0, 0.0]],
        );
        doc.replace_shape(east, Shape::Opo(first));
        remap_walls(&mut doc, &[(east, vec![east, far])]);
        doc.record_change(split_before);
        assert_eq!(
            extent(&doc, slab),
            slab_before,
            "the split changes no outline"
        );
        assert_eq!(
            extent(&doc, roof),
            roof_before,
            "the split changes no outline"
        );
        let kept = record_of(&doc.opo_object(roof).expect("the roof").values).expect("a record");
        assert_eq!(kept.walls.len(), 5, "the roof's record takes the far half");
        // The far half made 100 mm thicker: its outer face moves 50 mm out, and the slab and roof's east faces with it.
        doc.edit_opo(far, |object| {
            object
                .values
                .insert("layers".into(), json!([{ "thickness": 0.4 }]));
        });
        assert!(
            (extent(&doc, slab).1 - (slab_before.1 + 50.0)).abs() < 1e-6,
            "slab {:?}",
            extent(&doc, slab)
        );
        assert!(
            (extent(&doc, roof).1 - (roof_before.1 + 50.0)).abs() < 1e-6,
            "roof {:?}",
            extent(&doc, roof)
        );
        assert!(doc.undo(), "the thickening is one undo step");
        assert_eq!(
            extent(&doc, slab),
            slab_before,
            "one undo takes the thickening back"
        );
        assert_eq!(extent(&doc, roof), roof_before);
    }

    fn loop_area(points: &[Point]) -> f64 {
        let n = points.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (points[i], points[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        twice.abs() / 2.0
    }

    #[test]
    fn a_courtyard_leaves_its_hole_in_the_slab_and_the_roof_and_one_undo_takes_it_back() {
        use crate::slab_walls::courtyards_value;
        use curva_document::follows_walls::COURTYARDS_KEY;
        let (mut doc, _walls, slab, roof) = house();
        let p = |x: f64, y: f64| [x, y, 0.0];
        let before = doc.state().clone();
        let court: Vec<u64> = [
            (p(3000.0, 2000.0), p(5000.0, 2000.0)),
            (p(5000.0, 2000.0), p(5000.0, 4000.0)),
            (p(5000.0, 4000.0), p(3000.0, 4000.0)),
            (p(3000.0, 4000.0), p(3000.0, 2000.0)),
        ]
        .into_iter()
        .map(|(a, b)| doc.add_opo(wall(a, b, 0.2)))
        .collect();
        let courtyard = Courtyard {
            point: p(4000.0, 3000.0),
            walls: court,
        };
        for id in [slab, roof] {
            let mut object = doc.opo_object(id).cloned().expect("a follower");
            object.values.insert(
                COURTYARDS_KEY.to_owned(),
                courtyards_value(std::slice::from_ref(&courtyard)),
            );
            doc.replace_shape(id, Shape::Opo(object));
        }
        doc.record_change(before);
        // The slab's hole is the courtyard's inner face, 1800 by 1800 mm; the roof's eaves (500 mm) shrink it
        // to 800 by 800 mm.
        let hole_of = |id: u64| {
            doc.opo_object(id)
                .and_then(|o| o.inputs.get(&slabs::hole(0)).cloned())
                .expect("a hole")
        };
        assert!(
            (loop_area(&hole_of(slab)) - 3.24e6).abs() < 1.0,
            "{}",
            loop_area(&hole_of(slab))
        );
        assert!(
            (loop_area(&hole_of(roof)) - 0.64e6).abs() < 1.0,
            "{}",
            loop_area(&hole_of(roof))
        );
        assert!(doc.undo(), "the courtyard is one undo step");
        assert!(
            doc.opo_object(slab)
                .expect("the slab")
                .inputs
                .get(&slabs::hole(0))
                .is_none()
        );
    }
}

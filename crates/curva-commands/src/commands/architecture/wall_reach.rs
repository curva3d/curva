//! `ExtendUp`, `ExtendDown` and `Unextend` (spec `docs/specs/opo-walls-and-doors.md`, after VisualARQ's): pick walls and
//! either the level they reach (`ExtendUp` to the level above, `ExtendDown` to the level below), or the objects picked to
//! be reached (slabs, roofs, columns, curtain walls). `Unextend` gives back the wall's own height. The wall rebuilds, as a
//! path change does, and follows its objects when they change; where they are deleted it keeps its last height.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef};
use curva_architecture::builder::wall_path;
use curva_architecture::follow::{self, reach_now};
use curva_architecture::walls::WALL_TYPE;

/// The walls among the selection, so that their top or bottom can follow another.
fn walls_in(cx: &Context<'_>) -> Result<Vec<u64>, Message> {
    let walls: Vec<u64> = objects(cx, 0)
        .iter()
        .copied()
        .filter(|&wall| {
            cx.doc
                .opo_object(wall)
                .is_some_and(|object| object.opo_type == WALL_TYPE)
        })
        .collect();
    if walls.is_empty() {
        return Err(Message::new("error.wallreach.no_wall"));
    }
    Ok(walls)
}

/// The walls among the selection that stand on a level, so that their top or bottom can follow it.
fn walls_on_a_level(cx: &Context<'_>) -> Result<Vec<u64>, Message> {
    let walls: Vec<u64> = walls_in(cx)?
        .into_iter()
        .filter(|&wall| cx.doc.opo_object(wall).is_some_and(|o| o.level.is_some()))
        .collect();
    if walls.is_empty() {
        return Err(Message::new("error.wallreach.no_level"));
    }
    Ok(walls)
}

/// The edits that make each wall follow the `targets` on its way up or down, each with the height it
/// reaches now, so that it keeps that height when they are deleted. Refused when a target is one of
/// the walls, or a wall that follows one of them, directly or through others: they would follow each other.
fn follow_edits(
    cx: &Context<'_>,
    walls: &[u64],
    targets: &[u64],
    up: bool,
) -> Result<Vec<Edit>, Message> {
    let mut pending: Vec<u64> = targets.to_vec();
    let mut seen = std::collections::HashSet::new();
    while let Some(target) = pending.pop() {
        if walls.contains(&target) {
            return Err(Message::new("error.wallreach.cycle"));
        }
        if !seen.insert(target) {
            continue;
        }
        if let Some(object) = cx.doc.opo_object(target)
            && object.opo_type == WALL_TYPE
        {
            pending.extend(follow::ids(&object.values, follow::FOLLOW_UP));
            pending.extend(follow::ids(&object.values, follow::FOLLOW_DOWN));
        }
    }
    let unit = cx.doc.state().unit.millimetres();
    Ok(walls
        .iter()
        .map(|&wall| {
            let now = wall_path(cx.doc, wall)
                .ok()
                .and_then(|path| reach_now(cx.doc, targets, &path, path.first()?[2], up, unit));
            Edit::WallFollow(wall, up, targets.to_vec(), now)
        })
        .collect())
}

/// The one-line note when the height a wall reaches varies along it: it is taken flat, at one of them.
fn flat_note(cx: &Context<'_>, walls: &[u64], targets: &[u64], up: bool) -> Option<Message> {
    let unit = cx.doc.state().unit.millimetres();
    let uneven = walls.iter().any(|&wall| {
        wall_path(cx.doc, wall).ok().is_some_and(|path| {
            path.first()
                .is_some_and(|first| follow::is_uneven(cx.doc, targets, &path, first[2], up, unit))
        })
    });
    uneven.then(|| {
        Message::new(if up {
            "done.wallreach.flat_top"
        } else {
            "done.wallreach.flat_bottom"
        })
    })
}

/// Makes a wall's top follow the level above, or the objects picked.
#[derive(Default)]
pub struct ExtendUp;

impl Recipe for ExtendUp {
    const NAME: &'static str = "extendup";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallreach.walls").at_least(1),
            StepDef::objects("prompt.wallreach.follow").optional(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let targets = objects(cx, 1);
        if targets.is_empty() {
            let walls = walls_on_a_level(cx)?;
            return Ok(Made {
                edits: walls
                    .into_iter()
                    .map(|wall| Edit::WallReach(wall, true))
                    .collect(),
                ..Made::default()
            });
        }
        let walls = walls_in(cx)?;
        Ok(Made {
            edits: follow_edits(cx, &walls, targets, true)?,
            message: flat_note(cx, &walls, targets, true),
            ..Made::default()
        })
    }
}

/// Makes a wall's bottom follow the level below, or the objects picked.
#[derive(Default)]
pub struct ExtendDown;

impl Recipe for ExtendDown {
    const NAME: &'static str = "extenddown";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.wallreach.walls").at_least(1),
            StepDef::objects("prompt.wallreach.follow").optional(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let targets = objects(cx, 1);
        if targets.is_empty() {
            let walls = walls_on_a_level(cx)?;
            return Ok(Made {
                edits: walls
                    .into_iter()
                    .map(|wall| Edit::WallReachDown(wall, true))
                    .collect(),
                ..Made::default()
            });
        }
        let walls = walls_in(cx)?;
        Ok(Made {
            edits: follow_edits(cx, &walls, targets, false)?,
            message: flat_note(cx, &walls, targets, false),
            ..Made::default()
        })
    }
}

/// Gives a wall its own height again: its top and bottom stop following the level or the objects.
#[derive(Default)]
pub struct Unextend;

impl Recipe for Unextend {
    const NAME: &'static str = "unextend";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallreach.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walls = walls_in(cx)?;
        let edits = walls
            .into_iter()
            .flat_map(|wall| {
                [
                    Edit::WallReach(wall, false),
                    Edit::WallReachDown(wall, false),
                    Edit::WallFollow(wall, true, Vec::new(), None),
                    Edit::WallFollow(wall, false, Vec::new(), None),
                ]
            })
            .collect();
        Ok(Made {
            edits,
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;

    /// The volume of the one wall's built solid, in the model's unit cubed.
    fn volume(doc: &Document) -> f64 {
        let volumes: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.as_instance())
            .flat_map(|i| doc.instance_shapes(&i))
            .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
            .collect();
        assert_eq!(volumes.len(), 1, "{volumes:?}");
        volumes[0]
    }

    /// The volume of a 5 m long, 230 mm thick wall of `height` millimetres.
    fn wall_of(height: f64) -> f64 {
        5000.0 * 230.0 * height
    }

    #[test]
    fn extend_up_and_unextend_change_the_wall_between_the_level_and_its_own_height() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).unwrap();
        doc.add_level("First floor", 2600.0).unwrap();
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        // A new wall reaches the level above by default.
        assert!((volume(&doc) - wall_of(2600.0)).abs() < 5e5);
        let wall = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .expect("the wall");
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "unextend");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        assert!(
            (volume(&doc) - wall_of(3000.0)).abs() < 5e5,
            "{}",
            volume(&doc)
        );
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extendup");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "");
        assert!(
            (volume(&doc) - wall_of(2600.0)).abs() < 5e5,
            "{}",
            volume(&doc)
        );
    }

    #[test]
    fn extend_down_reaches_the_level_below_and_unextend_gives_the_own_height_back() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 2600.0).unwrap();
        doc.set_current_level(first);
        crate::commands::run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        let wall = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .expect("the wall");
        // Its own height is 3000 mm from 2600: the top is at 5600, and its bottom is the level below.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extenddown");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "");
        assert!(
            (volume(&doc) - wall_of(5600.0)).abs() < 5e5,
            "{}",
            volume(&doc)
        );
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "unextend");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        assert!(
            (volume(&doc) - wall_of(3000.0)).abs() < 5e5,
            "{}",
            volume(&doc)
        );
    }

    /// The volume of a wall's own built solids, in the model's unit cubed.
    fn wall_volume(doc: &Document, wall: u64) -> f64 {
        curva_architecture::follow::bodies(doc, wall)
            .iter()
            .map(|body| body.volume().unwrap())
            .sum()
    }

    /// A 5 m wall from 0,0 to 5000,0 drawn with the wall command; its id.
    fn the_wall(doc: &mut Document) -> u64 {
        crate::commands::run(doc, &["wall", "0,0", "5000,0", ""]);
        doc.state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .expect("the wall")
    }

    /// A slab with the given outline, built.
    fn slab(doc: &mut Document, outline: Vec<[f64; 3]>) -> u64 {
        let id = doc.add_opo(
            curva_document::opo::OpoObject::new(curva_architecture::slabs::SLAB_TYPE)
                .with_input(curva_architecture::slabs::BOUNDARY, outline),
        );
        doc.refresh_history();
        id
    }

    /// The wall picks `target` to follow with `command`, the way a person does: the command, the wall,
    /// Enter, the object, Enter.
    fn follow(doc: &mut Document, command: &str, wall: u64, target: u64) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, command);
        doc.select(&[wall]);
        processor.submit(doc, "");
        doc.select(&[target]);
        processor.submit(doc, "");
        doc.refresh_history();
    }

    /// A flat slab at `z` mm over the wall, from x -1000 to 6000 and y -1000 to 1000.
    fn flat_slab_at(doc: &mut Document, z: f64) -> u64 {
        slab(
            doc,
            vec![
                [-1000.0, -1000.0, z],
                [6000.0, -1000.0, z],
                [6000.0, 1000.0, z],
                [-1000.0, 1000.0, z],
            ],
        )
    }

    #[test]
    fn a_wall_under_a_slab_reaches_its_underside() {
        let mut doc = Document::default();
        let wall = the_wall(&mut doc);
        let slab = flat_slab_at(&mut doc, 4000.0);
        follow(&mut doc, "extendup", wall, slab);
        assert!(
            (wall_volume(&doc, wall) - wall_of(4000.0)).abs() < 5e5,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn a_wall_under_a_pitched_roof_stops_at_the_lowest_point_it_reaches() {
        let mut doc = Document::default();
        let wall = the_wall(&mut doc);
        // The underside rises from 3500 mm at x -500 to 4500 mm at x 5500, so at the wall's start it is
        // 3583.3 mm: the lowest point the wall's samples reach.
        let roof = slab(
            &mut doc,
            vec![
                [-500.0, -1000.0, 3500.0],
                [-500.0, 1000.0, 3500.0],
                [5500.0, 1000.0, 4500.0],
                [5500.0, -1000.0, 4500.0],
            ],
        );
        follow(&mut doc, "extendup", wall, roof);
        assert!(
            (wall_volume(&doc, wall) - wall_of(3500.0 + 500.0 / 6000.0 * 1000.0)).abs() < 2e6,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn a_wall_half_under_a_slab_rises_flat_to_the_underside_it_meets() {
        // A flat top cannot split: the half the slab does not cover rises with the rest, to the
        // underside, rather than poking through the slab. This is the limit the reply names.
        let mut doc = Document::default();
        let wall = the_wall(&mut doc);
        let slab = slab(
            &mut doc,
            vec![
                [-1000.0, -1000.0, 4000.0],
                [2500.0, -1000.0, 4000.0],
                [2500.0, 1000.0, 4000.0],
                [-1000.0, 1000.0, 4000.0],
            ],
        );
        follow(&mut doc, "extendup", wall, slab);
        assert!(
            (wall_volume(&doc, wall) - wall_of(4000.0)).abs() < 5e5,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn a_wall_follows_its_slab_when_the_slab_is_raised() {
        let mut doc = Document::default();
        let wall = the_wall(&mut doc);
        let slab = flat_slab_at(&mut doc, 4000.0);
        follow(&mut doc, "extendup", wall, slab);
        doc.edit_opo(slab, |o| {
            o.inputs.insert(
                curva_architecture::slabs::BOUNDARY.to_owned(),
                vec![
                    [-1000.0, -1000.0, 5000.0],
                    [6000.0, -1000.0, 5000.0],
                    [6000.0, 1000.0, 5000.0],
                    [-1000.0, 1000.0, 5000.0],
                ],
            );
        });
        doc.refresh_history();
        assert!(
            (wall_volume(&doc, wall) - wall_of(5000.0)).abs() < 5e5,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn a_wall_keeps_its_last_top_when_the_followed_slab_is_deleted() {
        let mut doc = Document::default();
        let wall = the_wall(&mut doc);
        let slab = flat_slab_at(&mut doc, 4000.0);
        follow(&mut doc, "extendup", wall, slab);
        doc.remove(&[slab]);
        doc.refresh_history();
        assert!(
            (wall_volume(&doc, wall) - wall_of(4000.0)).abs() < 5e5,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn undo_brings_back_the_walls_own_height() {
        let mut doc = Document::default();
        let wall = the_wall(&mut doc);
        let slab = flat_slab_at(&mut doc, 4000.0);
        follow(&mut doc, "extendup", wall, slab);
        assert!(doc.undo());
        doc.refresh_history();
        assert!(
            (wall_volume(&doc, wall) - wall_of(3000.0)).abs() < 5e5,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn a_wall_under_a_slab_in_a_model_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        crate::commands::run(&mut doc, &["wall", "0,0", "5,0", ""]);
        let wall = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|&id| doc.opo_object(id).is_some_and(|o| o.opo_type == WALL_TYPE))
            .expect("the wall");
        let slab = slab(
            &mut doc,
            vec![
                [-1.0, -1.0, 4.0],
                [6.0, -1.0, 4.0],
                [6.0, 1.0, 4.0],
                [-1.0, 1.0, 4.0],
            ],
        );
        follow(&mut doc, "extendup", wall, slab);
        // 5 m by 0.23 m by 4 m, in cubic metres.
        assert!(
            (wall_volume(&doc, wall) - 5.0 * 0.23 * 4.0).abs() < 0.01,
            "{}",
            wall_volume(&doc, wall)
        );
    }

    #[test]
    fn objects_that_follow_each_other_are_refused() {
        let mut doc = Document::default();
        let first = the_wall(&mut doc);
        let second = the_wall(&mut doc);
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extendup");
        doc.select(&[first]);
        processor.submit(&mut doc, "");
        doc.select(&[second]);
        processor.submit(&mut doc, "");
        doc.refresh_history();
        // The first wall now follows the second; the second may not follow the first back.
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extendup");
        doc.select(&[second]);
        processor.submit(&mut doc, "");
        doc.select(&[first]);
        processor.submit(&mut doc, "");
        assert!(processor.log().iter().any(|l| l.contains("follow")));
    }
}

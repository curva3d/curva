//! `ExtendUp`, `ExtendDown` and `Unextend` (spec `docs/specs/opo-walls-and-doors.md`, after VisualARQ's): pick walls and
//! either the level they reach (`ExtendUp` to the level above, `ExtendDown` to the level below), or the objects picked to
//! be reached (slabs, roofs, columns, curtain walls). `Unextend` gives back the wall's own height. The wall rebuilds, as a
//! path change does, and follows its objects when they change; where they are deleted it keeps its last height.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef};
use curva_architecture::builder::wall_path;
use curva_architecture::follow::reach_now;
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
/// reaches now, so that it keeps that height when they are deleted.
fn follow_edits(cx: &Context<'_>, walls: &[u64], targets: &[u64], up: bool) -> Vec<Edit> {
    walls
        .iter()
        .map(|&wall| {
            let now = wall_path(cx.doc, wall)
                .ok()
                .and_then(|path| reach_now(cx.doc, targets, &path, path.first()?[2], up));
            Edit::WallFollow(wall, up, targets.to_vec(), now)
        })
        .collect()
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
            edits: follow_edits(cx, &walls, targets, true),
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
            edits: follow_edits(cx, &walls, targets, false),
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
}

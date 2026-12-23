//! `ExtendUp` and `Unextend` (spec `docs/specs/opo-walls-and-doors.md`, after VisualARQ's): pick
//! walls on a level, and each one's top follows the level above (`ExtendUp`) or keeps its own
//! height again (`Unextend`). The wall rebuilds, as a path change does.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef};
use curva_architecture::walls::WALL_TYPE;

/// The walls among the selection that stand on a level, so that their top can follow another.
fn walls_on_a_level(cx: &Context<'_>) -> Result<Vec<u64>, Message> {
    let mut walls = Vec::new();
    for wall in objects(cx, 0).iter().copied() {
        let Some(object) = cx.doc.opo_object(wall) else {
            continue;
        };
        if object.opo_type != WALL_TYPE {
            continue;
        }
        if object.level.is_some() {
            walls.push(wall);
        }
    }
    if walls.is_empty() {
        return Err(Message::new("error.wallreach.no_level"));
    }
    Ok(walls)
}

/// Makes a wall's top follow the level above.
#[derive(Default)]
pub struct ExtendUp;

impl Recipe for ExtendUp {
    const NAME: &'static str = "extendup";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallreach.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walls = walls_on_a_level(cx)?;
        Ok(Made {
            edits: walls
                .into_iter()
                .map(|wall| Edit::WallReach(wall, true))
                .collect(),
            ..Made::default()
        })
    }
}

/// Makes a wall's bottom follow the level below, as ExtendUp makes its top follow the level above.
#[derive(Default)]
pub struct ExtendDown;

impl Recipe for ExtendDown {
    const NAME: &'static str = "extenddown";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallreach.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walls = walls_on_a_level(cx)?;
        Ok(Made {
            edits: walls
                .into_iter()
                .map(|wall| Edit::WallReachDown(wall, true))
                .collect(),
            ..Made::default()
        })
    }
}

/// Gives a wall its own height again, when its top followed the level above.
#[derive(Default)]
pub struct Unextend;

impl Recipe for Unextend {
    const NAME: &'static str = "unextend";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallreach.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walls = walls_on_a_level(cx)?;
        Ok(Made {
            edits: walls
                .into_iter()
                .flat_map(|wall| {
                    [
                        Edit::WallReach(wall, false),
                        Edit::WallReachDown(wall, false),
                    ]
                })
                .collect(),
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

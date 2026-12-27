//! The selections that start from picked walls, which VisualARQ has as the options of `SelWalls`
//! (behaviour notes 24 and 41, marked "to confirm" there): the walls that join the picked ones,
//! and the doors and windows in them. Each takes the walls first, then adds what it selects.
//!
//! Two walls join when an end of one lies within the model's tolerance of an end of the other.
//! Only the walls that join the picked ones are taken, not the walls that join those, which the
//! notes leave to confirm. Doors and windows are in a wall when they are hosted by it.

use super::support::{adding, selectable_where};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_architecture::doors::DOOR_TYPE;
use curva_architecture::walls::WALL_TYPE;
use curva_architecture::windows::WINDOW_TYPE;
use curva_document::Document;
use curva_document::opo::PATH;

/// Both ends of a wall's path, if the object is a wall with one.
fn ends(doc: &Document, id: u64) -> Option<([f64; 3], [f64; 3])> {
    let object = doc.opo_object(id).filter(|o| o.opo_type == WALL_TYPE)?;
    let path = object.inputs.get(PATH).filter(|path| path.len() >= 2)?;
    Some((*path.first()?, *path.last()?))
}

/// Whether two points lie within `tolerance` of each other.
fn near(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    let squared: f64 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum();
    squared.sqrt() <= tolerance
}

/// The walls that join the picked walls, the picked ones included: the walls with an end within
/// the model's tolerance of an end of a picked wall.
pub(crate) fn connected_walls(doc: &Document, picked: &[u64]) -> Vec<u64> {
    let tolerance = doc.state().unit.tolerance();
    let picked_ends: Vec<([f64; 3], [f64; 3])> =
        picked.iter().filter_map(|&id| ends(doc, id)).collect();
    selectable_where(doc, |object| {
        if picked.contains(&object.id) {
            return true;
        }
        let Some((first, last)) = ends(doc, object.id) else {
            return false;
        };
        picked_ends.iter().any(|&(a, b)| {
            [first, last]
                .iter()
                .any(|&end| near(end, a, tolerance) || near(end, b, tolerance))
        })
    })
}

/// The doors or windows of one type hosted by the picked walls.
pub(crate) fn contained(doc: &Document, picked: &[u64], opo_type: &str) -> Vec<u64> {
    let hosted: Vec<u64> = picked
        .iter()
        .flat_map(|&wall| doc.hosted_by(wall))
        .collect();
    selectable_where(doc, |object| {
        hosted.contains(&object.id)
            && doc
                .opo_object(object.id)
                .is_some_and(|o| o.opo_type == opo_type)
    })
}

/// `SelConnectedWalls`: asks for walls, and selects the walls that join them.
#[derive(Default)]
pub struct SelConnectedWalls;

impl Recipe for SelConnectedWalls {
    const NAME: &'static str = "SelConnectedWalls";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.selconnectedwalls.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0).to_vec();
        Ok(adding(cx.doc, connected_walls(cx.doc, &picked)))
    }
}

/// `SelContainedDoors`: asks for walls, and selects the doors in them.
#[derive(Default)]
pub struct SelContainedDoors;

impl Recipe for SelContainedDoors {
    const NAME: &'static str = "SelContainedDoors";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.selcontaineddoors.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0).to_vec();
        Ok(adding(cx.doc, contained(cx.doc, &picked, DOOR_TYPE)))
    }
}

/// `SelContainedWindows`: asks for walls, and selects the windows in them.
#[derive(Default)]
pub struct SelContainedWindows;

impl Recipe for SelContainedWindows {
    const NAME: &'static str = "SelContainedWindows";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.selcontainedwindows.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = objects(cx, 0).to_vec();
        Ok(adding(cx.doc, contained(cx.doc, &picked, WINDOW_TYPE)))
    }
}

#[cfg(test)]
mod tests {
    use super::{connected_walls, contained};
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_architecture::windows::WINDOW_TYPE;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_document::Document;

    /// A wall along x from `a` to `b`, with its path as its input.
    fn wall(doc: &mut Document, a: [f64; 3], b: [f64; 3]) -> u64 {
        doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, vec![a, b]))
    }

    #[test]
    fn connected_walls_takes_the_walls_that_join_the_picked_one() {
        let mut doc = Document::default();
        let first = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let joined = wall(&mut doc, [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]);
        let apart = wall(&mut doc, [9000.0, 0.0, 0.0], [9000.0, 3000.0, 0.0]);
        let found = connected_walls(&doc, &[first]);
        assert!(found.contains(&first));
        assert!(found.contains(&joined));
        assert!(!found.contains(&apart));
    }

    #[test]
    fn connected_walls_does_not_go_on_to_the_walls_that_join_those() {
        let mut doc = Document::default();
        let first = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let joined = wall(&mut doc, [4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]);
        let beyond = wall(&mut doc, [4000.0, 3000.0, 0.0], [0.0, 3000.0, 0.0]);
        let found = connected_walls(&doc, &[first]);
        assert!(found.contains(&joined));
        assert!(!found.contains(&beyond));
    }

    #[test]
    fn contained_takes_the_doors_and_windows_hosted_by_the_picked_walls() {
        let mut doc = Document::default();
        let picked = wall(&mut doc, [0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]);
        let other = wall(&mut doc, [0.0, 5000.0, 0.0], [4000.0, 5000.0, 0.0]);
        let door = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(picked, 1500.0)));
        let window = doc.add_opo(OpoObject::new(WINDOW_TYPE).hosted(Host::new(picked, 3000.0)));
        let elsewhere = doc.add_opo(OpoObject::new(DOOR_TYPE).hosted(Host::new(other, 1500.0)));
        let doors = contained(&doc, &[picked], DOOR_TYPE);
        assert_eq!(doors, [door]);
        assert!(!doors.contains(&elsewhere));
        assert_eq!(contained(&doc, &[picked], WINDOW_TYPE), [window]);
    }
}

//! The check after a wall's height changes: the openings it hosts that are taller than it now is.
//! It warns; it does not change the openings, which keep their own sizes.

use crate::walls::WALL_TYPE;
use curva_document::Document;
use curva_document::opo::OpoObject;

/// The height an opening is built to, in metres: a door's nominal height, a window's height.
fn opening_height(opening: &OpoObject) -> Option<f64> {
    ["nominal_height", "height"]
        .iter()
        .find_map(|key| opening.values.get(*key).and_then(serde_json::Value::as_f64))
}

/// How many openings `wall` hosts are taller than the wall's height, in metres. Zero for an
/// object that is not a wall, or a wall with no height of its own.
#[must_use]
pub fn taller_openings(doc: &Document, wall: u64) -> usize {
    let Some(object) = doc.opo_object(wall) else {
        return 0;
    };
    if object.opo_type != WALL_TYPE {
        return 0;
    }
    let Some(height) = object
        .values
        .get("unconnected_height")
        .and_then(serde_json::Value::as_f64)
    else {
        return 0;
    };
    doc.hosted_by(wall)
        .into_iter()
        .filter_map(|id| doc.opo_object(id))
        .filter(|opening| opening_height(opening).is_some_and(|h| h > height))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doors::DOOR_TYPE;
    use curva_document::opo::Host;

    fn wall_of_height(doc: &mut Document, height: f64) -> u64 {
        let mut wall = OpoObject::new(WALL_TYPE);
        wall.values
            .insert("unconnected_height".into(), serde_json::json!(height));
        doc.add_opo(wall)
    }

    fn door_on(doc: &mut Document, wall: u64, height: f64) {
        let mut door = OpoObject::new(DOOR_TYPE).hosted(Host::new(wall, 500.0));
        door.values
            .insert("nominal_height".into(), serde_json::json!(height));
        doc.add_opo(door);
    }

    #[test]
    fn a_2100_door_in_a_wall_lowered_to_2000_is_counted_and_not_in_a_3000_wall() {
        let mut doc = Document::default();
        let wall = wall_of_height(&mut doc, 3.0);
        door_on(&mut doc, wall, 2.1);
        assert_eq!(taller_openings(&doc, wall), 0);
        doc.edit_opo(wall, |w| {
            w.values
                .insert("unconnected_height".into(), serde_json::json!(2.0));
        });
        assert_eq!(taller_openings(&doc, wall), 1);
    }

    #[test]
    fn an_opening_exactly_the_wall_height_is_not_taller() {
        let mut doc = Document::default();
        let wall = wall_of_height(&mut doc, 2.1);
        door_on(&mut doc, wall, 2.1);
        assert_eq!(taller_openings(&doc, wall), 0);
    }
}

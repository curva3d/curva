//! What a wall, a door, a window or a slab is made from, and what follows it, for "Made from" and
//! "Used by" in Properties (`docs/specs/ui-frame.md` §5). Nothing here is kept in the model: it is
//! read from what the objects already hold, so it is always as they are now.

use crate::builder::TOUCHING;
use crate::{doors, joins, settings, windows};
use curva_document::opo::{BOUNDARY, OpoObject, PATH};
use curva_document::{Document, Shape};

/// One thing an architectural object is made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MadeFrom {
    /// The path it was drawn along, with this many points.
    Path(usize),
    /// The outline it was drawn round, with this many points.
    Outline(usize),
    /// The level it stands on, by id.
    Base(u64),
    /// The level its top follows, by id.
    Top(u64),
    /// The wall it is in, by id.
    Host(u64),
    /// The walls it joins at its corners and along it, by id.
    Joined(Vec<u64>),
}

/// What object `id` is made from, in the order a person would change it: what was drawn, the
/// levels, then other objects. Empty for anything that is no architectural object.
#[must_use]
pub fn made_from(doc: &Document, id: u64) -> Vec<MadeFrom> {
    let Some(opo) = doc.opo_object(id) else {
        return Vec::new();
    };
    let points = |slot: &str| opo.inputs.get(slot).map(Vec::len).filter(|n| *n > 0);
    let mut from = Vec::new();
    from.extend(opo.host.map(|host| MadeFrom::Host(host.wall)));
    from.extend(points(PATH).map(MadeFrom::Path));
    from.extend(points(BOUNDARY).map(MadeFrom::Outline));
    let levels = &doc.state().levels;
    if let Some(on) = opo.level.filter(|on| levels.get(on.id).is_some()) {
        from.push(MadeFrom::Base(on.id));
        let above = on.reaches_above.then(|| levels.above(on.id)).flatten();
        from.extend(above.map(|level| MadeFrom::Top(level.id)));
    }
    let joined = joins::joined(doc, id, TOUCHING / doc.state().unit.millimetres());
    if !joined.is_empty() {
        from.push(MadeFrom::Joined(joined));
    }
    from
}

/// The dimensions tied to object `id`, by id: they follow it.
#[must_use]
pub fn dimensions_of(doc: &Document, id: u64) -> Vec<u64> {
    let objects = doc.state().objects.iter();
    objects
        .filter(|object| object.ties.iter().flatten().any(|tie| tie.object == id))
        .map(|object| object.id)
        .collect()
}

/// The objects dimension `id` is tied to, each once, in the order of its points.
#[must_use]
pub fn measured_by(doc: &Document, id: u64) -> Vec<u64> {
    let Some(object) = doc.state().object(id) else {
        return Vec::new();
    };
    if !matches!(object.shape, Shape::Annotation(_)) {
        return Vec::new();
    }
    let mut measured = Vec::new();
    for tie in object.ties.iter().flatten() {
        if !measured.contains(&tie.object) && doc.state().object(tie.object).is_some() {
            measured.push(tie.object);
        }
    }
    measured
}

/// A door's or window's width and height in millimetres, its type's where it has none of its own.
#[must_use]
pub fn opening_size(opo: &OpoObject) -> Option<[f64; 2]> {
    let names = match opo.opo_type.as_str() {
        doors::DOOR_TYPE => ["nominal_width", "nominal_height"],
        windows::WINDOW_TYPE => ["width", "height"],
        _ => return None,
    };
    let metres = |name: &str| {
        let own = opo.values.get(name).cloned();
        own.or_else(|| settings::default_of(opo, name))?.as_f64()
    };
    Some([
        metres(names[0])? * crate::convert::MM,
        metres(names[1])? * crate::convert::MM,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walls::WALL_TYPE;
    use curva_document::opo::Host;
    use curva_kernel::Point;

    fn wall(doc: &mut Document, path: Vec<Point>) -> u64 {
        doc.add_opo(OpoObject::new(WALL_TYPE).with_input(PATH, path))
    }

    #[test]
    fn a_wall_is_made_from_its_path_and_the_walls_it_joins() {
        let mut doc = Document::default();
        let first = wall(&mut doc, vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        let corner = wall(&mut doc, vec![[5000.0, 0.0, 0.0], [5000.0, 4000.0, 0.0]]);
        // It joins the corner's far end, not the first wall.
        wall(&mut doc, vec![[5000.0, 4000.0, 0.0], [0.0, 4000.0, 0.0]]);
        let expected = [MadeFrom::Path(2), MadeFrom::Joined(vec![corner])];
        assert_eq!(made_from(&doc, first), expected);
    }

    #[test]
    fn a_wall_names_the_level_it_stands_on_and_the_one_it_reaches() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let upper = doc.add_level("Upper", 3000.0).expect("a level");
        let id = wall(&mut doc, vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        assert!(doc.put_on_level(id, Some(ground)));
        doc.edit_opo(id, |opo| {
            if let Some(level) = &mut opo.level {
                level.reaches_above = true;
            }
        });
        let expected = [
            MadeFrom::Path(2),
            MadeFrom::Base(ground),
            MadeFrom::Top(upper),
        ];
        assert_eq!(made_from(&doc, id), expected);
    }

    #[test]
    fn a_door_is_made_from_its_wall_and_says_its_size() {
        let mut doc = Document::default();
        let host = wall(&mut doc, vec![[0.0; 3], [5000.0, 0.0, 0.0]]);
        let door = OpoObject::new(doors::DOOR_TYPE).hosted(Host::new(host, 2000.0));
        let size = opening_size(&door).expect("a door has a size");
        assert!(size.iter().all(|side| *side > 500.0), "{size:?}");
        let own = door.clone().with_value("nominal_width", 1.2.into());
        assert_eq!(opening_size(&own).map(|size| size[0]), Some(1200.0));
        let id = doc.add_opo(door);
        assert_eq!(made_from(&doc, id), [MadeFrom::Host(host)]);
        assert_eq!(doc.hosted_by(host), [id]);
    }
}

//! Levels, the named floors of a building (spec `docs/specs/levels.md`, #1258). A level has one
//! number, its height above the model's zero, in the model's unit. They are part of the model:
//! saved with it, and undone with it. A model starts with none.

use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::{Document, Shape, Unit};
use serde::{Deserialize, Serialize};

/// How far above the highest level a new one is offered, in millimetres.
const STOREY_MM: f64 = 3000.0;

/// A named floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// Identifies it for as long as the document lasts; walls name it by this.
    pub id: u64,
    /// Its name, as the Levels panel shows it. No two levels share one, in any case.
    pub name: String,
    /// Its height above the model's zero, in the model's unit.
    pub elevation: f64,
}

/// A wall's or slab's place on a level: its path or outline is at the level's height.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnLevel {
    /// The level, by id.
    pub id: u64,
    /// Whether its top follows the next level up, rather than the wall's own height.
    pub reaches_above: bool,
}

/// The model's levels and the one new walls are drawn on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Levels {
    /// The levels, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    list: Vec<Level>,
    /// The id the next level receives.
    #[serde(default)]
    next: u64,
    /// The level new walls are drawn on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current: Option<u64>,
}

impl Levels {
    /// Whether the model has never had a level, so that files can leave all this out.
    #[must_use]
    pub fn is_unused(&self) -> bool {
        self.list.is_empty() && self.next == 0
    }

    /// Whether there is no level.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The level with this id.
    #[must_use]
    pub fn get(&self, id: u64) -> Option<&Level> {
        self.list.iter().find(|level| level.id == id)
    }

    /// The level called `name`, in any case.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&Level> {
        let name = name.trim().to_lowercase();
        self.list.iter().find(|l| l.name.to_lowercase() == name)
    }

    /// Every level, highest first, as the panel lists them.
    #[must_use]
    pub fn highest_first(&self) -> Vec<&Level> {
        let mut levels: Vec<&Level> = self.list.iter().collect();
        levels.sort_by(|a, b| b.elevation.total_cmp(&a.elevation));
        levels
    }

    /// The next level higher than this one: where a wall on it reaches.
    #[must_use]
    pub fn above(&self, id: u64) -> Option<&Level> {
        let from = self.get(id)?.elevation;
        self.list
            .iter()
            .filter(|level| level.elevation > from)
            .min_by(|a, b| a.elevation.total_cmp(&b.elevation))
    }

    /// The level a plain object stands on at this height: the highest level at or below it, or the
    /// lowest level when it is below them all.
    #[must_use]
    pub fn standing_on(&self, z: f64) -> Option<&Level> {
        let at_or_below = self
            .list
            .iter()
            .filter(|level| level.elevation <= z)
            .max_by(|a, b| a.elevation.total_cmp(&b.elevation));
        at_or_below.or_else(|| {
            self.list
                .iter()
                .min_by(|a, b| a.elevation.total_cmp(&b.elevation))
        })
    }

    /// The level new walls are drawn on.
    #[must_use]
    pub fn current(&self) -> Option<&Level> {
        self.current.and_then(|id| self.get(id))
    }

    /// The height a new level is offered: a storey above the highest, or zero for the first.
    #[must_use]
    pub fn offered_elevation(&self, unit: Unit) -> f64 {
        self.highest_first()
            .first()
            .map_or(0.0, |top| top.elevation + STOREY_MM / unit.millimetres())
    }
}

impl Document {
    /// Adds a level and returns its id, or `None` when the name is empty or taken, or the height
    /// is not a number. The first level becomes the current one.
    pub fn add_level(&mut self, name: &str, elevation: f64) -> Option<u64> {
        let name = name.trim();
        let levels = &mut self.state.levels;
        if name.is_empty() || !elevation.is_finite() || levels.named(name).is_some() {
            return None;
        }
        let id = levels.next;
        levels.next += 1;
        levels.list.push(Level {
            id,
            name: name.to_owned(),
            elevation,
        });
        levels.current.get_or_insert(id);
        Some(id)
    }

    /// Renames a level. False when there is no such level, or the name is empty or another's.
    pub fn rename_level(&mut self, id: u64, name: &str) -> bool {
        let name = name.trim();
        let levels = &mut self.state.levels;
        if name.is_empty() || levels.named(name).is_some_and(|other| other.id != id) {
            return false;
        }
        let Some(level) = levels.list.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        name.clone_into(&mut level.name);
        true
    }

    /// The walls and slabs on a level.
    #[must_use]
    pub fn walls_on_level(&self, id: u64) -> Vec<u64> {
        let on = |o: &OpoObject| o.level.is_some_and(|l| l.id == id);
        self.state
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Opo(x) if on(x)))
            .map(|o| o.id)
            .collect()
    }

    /// Changes a level's height and moves the walls and slabs on it; doors follow at the next
    /// refresh. False when there is no such level or the height is not a number.
    pub fn set_level_elevation(&mut self, id: u64, elevation: f64) -> bool {
        if !elevation.is_finite() {
            return false;
        }
        let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        let rise = elevation - level.elevation;
        level.elevation = elevation;
        let walls = self.walls_on_level(id);
        self.translate(&walls, [0.0, 0.0, rise]);
        true
    }

    /// Deletes a level with no walls or slabs on it. When it was the current one, the next lower level takes
    /// its place, or else the lowest left.
    pub fn remove_level(&mut self, id: u64) -> bool {
        if !self.walls_on_level(id).is_empty() {
            return false;
        }
        let levels = &mut self.state.levels;
        let Some(gone) = levels.get(id).map(|l| l.elevation) else {
            return false;
        };
        levels.list.retain(|l| l.id != id);
        if levels.current == Some(id) {
            let order = levels.highest_first();
            let below = order.iter().find(|l| l.elevation <= gone);
            levels.current = below.or(order.last()).map(|l| l.id);
        }
        true
    }

    /// Makes a level the current one. False when there is no such level.
    pub fn set_current_level(&mut self, id: u64) -> bool {
        let found = self.state.levels.get(id).is_some();
        if found {
            self.state.levels.current = Some(id);
        }
        found
    }

    /// Puts a wall or slab on a level, or takes it off with `None`, as one undo step. One already on
    /// a level moves to the new one, keeping its offset. One with no level stays where it is: the
    /// difference becomes its offset, and a wall keeps its own height. False when `id` is no object
    /// with a path or an outline, or there is no such level.
    pub fn put_on_level(&mut self, id: u64, level: Option<u64>) -> bool {
        let elevation = level
            .and_then(|l| self.state.levels.get(l))
            .map(|l| l.elevation);
        let drawn = self
            .opo_object(id)
            .is_some_and(|o| o.inputs.contains_key(PATH) || o.inputs.contains_key(BOUNDARY));
        if !drawn || level.is_some() != elevation.is_some() {
            return false;
        }
        // Offsets are stored in metres.
        let metres = self.state.unit.millimetres() / 1000.0;
        self.edit_opo(id, |wall| match (level, elevation) {
            (Some(level), Some(elevation)) => Self::place_on_level(wall, level, elevation, metres),
            _ => wall.level = None,
        });
        true
    }

    /// The elevation of the level a plain object stands on: the one at or below its lowest point, or
    /// the lowest level, or zero when there is no level at all.
    fn standing_elevation(&self, id: u64) -> f64 {
        let lowest = self
            .state
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.bounds())
            .map_or(0.0, |(lo, _)| lo[2]);
        self.state
            .levels
            .standing_on(lowest)
            .map_or(0.0, |level| level.elevation)
    }

    /// Copies objects to each of the levels as one undo step. Each wall, slab, column or beam is
    /// copied with the doors and windows picked in it. One with a level keeps its height above it;
    /// one without moves by the gap between the level it stands on and the target, and then belongs
    /// to the target, as a plain curve or solid does. A door or window is copied only with its wall.
    /// Returns the new ids, level by level. Levels that are not there are skipped.
    pub fn copy_to_levels(&mut self, ids: &[u64], levels: &[u64]) -> Vec<u64> {
        let before = self.state.clone();
        let metres = self.state.unit.millimetres() / 1000.0;
        let owners: Vec<u64> = ids
            .iter()
            .copied()
            .filter(|&id| self.hosted_wall(id).is_none())
            .collect();
        let mut out = Vec::new();
        for &level in levels {
            let Some(elevation) = self.state.levels.get(level).map(|l| l.elevation) else {
                continue;
            };
            for &owner in &owners {
                let on_level = self.opo_object(owner).and_then(|o| o.level).is_some();
                let shift = if on_level {
                    0.0
                } else {
                    elevation - self.standing_elevation(owner)
                };
                let mut group = vec![owner];
                group.extend(self.doors_in(owner).into_iter().filter(|d| ids.contains(d)));
                let copies = self.copy(&group, [0.0, 0.0, shift]);
                for &copy in &copies {
                    let drawn = self
                        .opo_object(copy)
                        .filter(|o| o.inputs.contains_key(PATH) || o.inputs.contains_key(BOUNDARY));
                    if let Some(mut object) = drawn.cloned() {
                        Self::place_on_level(&mut object, level, elevation, metres);
                        self.replace_shape(copy, Shape::Opo(object));
                    }
                }
                out.extend(copies);
            }
        }
        self.refresh_history();
        if self.state != before {
            self.record_change(before);
        }
        out
    }

    /// The wall a door or window is in, if it is one.
    pub fn hosted_wall(&self, id: u64) -> Option<u64> {
        self.opo_object(id)?.host.map(|h| h.wall)
    }

    /// The doors and windows in a wall.
    fn doors_in(&self, wall: u64) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .map(|o| o.id)
            .filter(|&id| self.hosted_wall(id) == Some(wall))
            .collect()
    }

    /// How many of these are doors or windows whose wall is not among them: those are left out of a
    /// copy to a level.
    #[must_use]
    pub fn unwalled_hosted(&self, ids: &[u64]) -> usize {
        ids.iter()
            .filter(|&&id| self.hosted_wall(id).is_some_and(|w| !ids.contains(&w)))
            .count()
    }

    /// Puts a drawn object on a level without recording an undo step: its geometry goes to the
    /// level's elevation, and when it was not on a level its height above the level becomes its
    /// offset.
    fn place_on_level(wall: &mut OpoObject, level: u64, elevation: f64, metres: f64) {
        let was = wall.level;
        // A wall stands on its path; a slab hangs from its outline.
        let (slot, offset_name) = if wall.inputs.contains_key(PATH) {
            (PATH, "base_offset")
        } else {
            (BOUNDARY, "elevation_offset")
        };
        let drawn = wall.inputs.get(slot).and_then(|points| points.first());
        let base = drawn.map_or(elevation, |p| p[2]);
        for p in wall.inputs.values_mut().flatten() {
            p[2] = elevation;
        }
        if was.is_none() {
            let own = wall.values.get(offset_name).and_then(|v| v.as_f64());
            let offset = own.unwrap_or(0.0) + (base - elevation) * metres;
            if offset.abs() > 1e-9 {
                wall.values.insert(offset_name.into(), offset.into());
            } else {
                wall.values.remove(offset_name);
            }
        }
        wall.level = Some(OnLevel {
            id: level,
            reaches_above: was.is_some_and(|l| l.reaches_above),
        });
    }

    /// Rescales every level's height, as a change of unit that keeps real sizes does.
    pub(crate) fn scale_levels(&mut self, factor: f64) {
        for level in &mut self.state.levels.list {
            level.elevation *= factor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_go_to_each_level_keeping_their_height_above_it_and_one_undo_takes_them_all_back() {
        let (mut doc, ground, first, roof) = house();
        // A wall whose base is 500 mm above the ground: its offset from the ground is 0.5 m.
        let wall = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 0.0, 500.0], [5000.0, 0.0, 500.0]]),
        );
        assert!(doc.put_on_level(wall, Some(ground)));
        let before = doc.state().objects.len();
        let copies = doc.copy_to_levels(&[wall], &[first, roof]);
        assert_eq!(copies.len(), 2);
        let on_first = doc.opo_object(copies[0]).expect("a copy");
        assert_eq!(on_first.level.map(|l| l.id), Some(first));
        assert_eq!(on_first.inputs[PATH][0][2], 3000.0);
        assert_eq!(on_first.values["base_offset"], 0.5);
        let on_roof = doc.opo_object(copies[1]).expect("a copy");
        assert_eq!(on_roof.level.map(|l| l.id), Some(roof));
        assert_eq!(on_roof.inputs[PATH][0][2], 6000.0);
        assert!(doc.undo(), "one undo step");
        assert_eq!(doc.state().objects.len(), before, "the copies are gone");
    }

    #[test]
    fn a_plain_curve_copied_to_a_level_goes_up_by_the_height_between_the_level_it_stands_on_and_it()
    {
        let (mut doc, ground, first, _roof) = house();
        doc.set_current_level(ground);
        // A line on the ground floor, at height 0, copied to the first floor at 3000 mm: it lands at
        // 3000, not on top of the original.
        let line = doc
            .add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]).expect("a line"));
        let copies = doc.copy_to_levels(&[line], &[first]);
        assert_eq!(copies.len(), 1);
        assert_eq!(
            doc.state().objects.len(),
            2,
            "the original stays where it is"
        );
        let copy = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == copies[0])
            .expect("the copy");
        let Shape::Curve(curve) = &copy.shape else {
            panic!("the copy is a curve");
        };
        assert_eq!(curve.divided(1).expect("its points")[0][2], 3000.0);
    }

    #[test]
    fn a_plain_object_on_the_ground_moves_up_to_the_first_floor_whatever_level_is_current() {
        let (mut doc, _ground, first, _roof) = house();
        doc.set_current_level(first);
        let line = doc
            .add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]).expect("a line"));
        let copies = doc.copy_to_levels(&[line], &[first]);
        let copy = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == copies[0])
            .expect("the copy");
        let Shape::Curve(curve) = &copy.shape else {
            panic!("the copy is a curve");
        };
        assert_eq!(curve.divided(1).expect("its points")[0][2], 3000.0);
    }

    fn house() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let roof = doc.add_level("Roof", 6000.0).unwrap();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        (doc, ground, first, roof)
    }

    #[test]
    fn a_model_starts_with_no_levels_and_offers_zero_then_three_metres_more() {
        let mut doc = Document::default();
        assert!(doc.state().levels.is_unused());
        assert_eq!(doc.state().levels.offered_elevation(Unit::Millimetres), 0.0);
        doc.add_level("Ground floor", 500.0).unwrap();
        let levels = &doc.state().levels;
        assert_eq!(levels.offered_elevation(Unit::Millimetres), 3500.0);
        assert_eq!(
            levels.current().map(|l| l.name.as_str()),
            Some("Ground floor")
        );
    }

    #[test]
    fn levels_are_listed_highest_first_and_know_the_one_above() {
        let (doc, ground, first, roof) = house();
        let levels = &doc.state().levels;
        let ids: Vec<u64> = levels.highest_first().iter().map(|l| l.id).collect();
        assert_eq!(ids, [roof, first, ground]);
        assert_eq!(levels.above(ground).map(|l| l.id), Some(first));
        assert_eq!(levels.above(first).map(|l| l.id), Some(roof));
        assert_eq!(levels.above(roof), None);
    }

    #[test]
    fn two_levels_never_share_a_name() {
        let (mut doc, ground, first, _) = house();
        assert_eq!(doc.add_level(" roof ", 9000.0), None);
        assert_eq!(doc.add_level("  ", 9000.0), None);
        assert_eq!(doc.add_level("Attic", f64::NAN), None);
        assert!(!doc.rename_level(first, "Ground Floor"));
        assert!(doc.rename_level(ground, "ground floor"), "its own name");
    }

    #[test]
    fn deleting_the_current_level_picks_the_one_below() {
        let (mut doc, ground, first, roof) = house();
        assert!(doc.set_current_level(first));
        assert!(doc.remove_level(first));
        assert_eq!(doc.state().levels.current().map(|l| l.id), Some(ground));
        assert!(doc.remove_level(ground));
        assert_eq!(doc.state().levels.current().map(|l| l.id), Some(roof));
        assert!(doc.remove_level(roof));
        assert_eq!(doc.state().levels.current(), None);
        assert!(!doc.remove_level(roof));
    }

    #[test]
    fn a_change_of_height_is_undone() {
        let (mut doc, _, first, _) = house();
        let before = doc.state().clone();
        assert!(doc.set_level_elevation(first, 3500.0));
        doc.record_change(before);
        assert!(doc.undo());
        assert_eq!(
            doc.state().levels.get(first).map(|l| l.elevation),
            Some(3000.0)
        );
    }

    #[test]
    fn a_wall_joining_a_level_stays_where_it_is_and_moves_between_levels() {
        let (mut doc, ground, first, _) = house();
        let wall =
            OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 200.0], [5.0, 0.0, 200.0]]);
        let id = doc.add_opo(wall);
        assert!(doc.put_on_level(id, Some(first)));
        let on = doc.opo_object(id).unwrap();
        assert_eq!(on.inputs[PATH][0][2], 3000.0);
        assert!((on.values["base_offset"].as_f64().unwrap() + 2.8).abs() < 1e-9);
        assert_eq!(on.level.map(|l| l.reaches_above), Some(false));
        assert!(doc.put_on_level(id, Some(ground)));
        let on = doc.opo_object(id).unwrap();
        assert_eq!(on.inputs[PATH][0][2], 0.0);
        assert!(
            (on.values["base_offset"].as_f64().unwrap() + 2.8).abs() < 1e-9,
            "kept"
        );
        assert!(!doc.put_on_level(id, Some(99)));
        assert!(doc.undo());
        assert_eq!(doc.opo_object(id).unwrap().inputs[PATH][0][2], 3000.0);
    }

    #[test]
    fn levels_are_saved_and_a_model_without_them_writes_nothing() {
        let (doc, ..) = house();
        let text = serde_json::to_string(doc.state()).unwrap();
        let back: crate::State = serde_json::from_str(&text).unwrap();
        assert_eq!(back.levels, doc.state().levels);
        let plain = serde_json::to_string(Document::default().state()).unwrap();
        assert!(!plain.contains("\"levels\""));
    }

    #[test]
    fn changing_the_unit_with_scaling_keeps_each_level_at_its_real_height() {
        let (mut doc, _, first, _) = house();
        doc.set_unit(Unit::Metres, true);
        let height = doc.state().levels.get(first).map(|l| l.elevation);
        assert_eq!(height, Some(3.0));
    }
}

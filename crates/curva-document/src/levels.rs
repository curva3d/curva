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

    /// Changes a level's height as [`Self::set_level_elevation_settling`] does, and says nothing else.
    /// False when there is no such level or the height is not a number.
    pub fn set_level_elevation(&mut self, id: u64, elevation: f64) -> bool {
        self.set_level_elevation_settling(id, elevation).is_some()
    }

    /// Changes a level's height, and moves the walls and slabs on it. Returns how many walls that
    /// reached the level above kept the height they had, as their own: the level they reached is
    /// gone, or none is above them now. None when the height is refused.
    pub fn set_level_elevation_settling(&mut self, id: u64, elevation: f64) -> Option<usize> {
        let before = self.reaching_walls();
        if !self.set_elevation_only(id, elevation) {
            return None;
        }
        Some(self.settle_reaching_walls(&before))
    }

    /// The walls that reach the level above, each with that level's id and the height the wall has
    /// now, in millimetres. Taken before a level moves or goes, so a wall can keep it.
    fn reaching_walls(&self) -> Vec<(u64, u64, f64)> {
        let unit_mm = self.state.unit.millimetres();
        let mut found = Vec::new();
        for level in &self.state.levels.list {
            for wall in self.walls_on_level(level.id) {
                let Some(object) = self.opo_object(wall) else {
                    continue;
                };
                let Some(on) = object.level.filter(|on| on.reaches_above) else {
                    continue;
                };
                let Some(above) = self.state.levels.above(on.id) else {
                    continue;
                };
                let Some(height) =
                    Self::reach_height_mm(object, above.elevation * unit_mm, unit_mm)
                else {
                    continue;
                };
                found.push((wall, above.id, height));
            }
        }
        found
    }

    /// Each wall from `before` whose level now has no level above, or whose level above went, takes
    /// the height it had as its own height, and stops reaching. Returns how many.
    fn settle_reaching_walls(&mut self, before: &[(u64, u64, f64)]) -> usize {
        let mut kept = 0;
        for &(wall, target, height) in before {
            let Some(on) = self.opo_object(wall).and_then(|w| w.level) else {
                continue;
            };
            let target_gone = self.state.levels.get(target).is_none();
            let none_above = self.state.levels.above(on.id).is_none();
            if !target_gone && !none_above {
                continue;
            }
            self.edit_opo(wall, |w| {
                w.values.insert("top_mode".into(), "unconnected".into());
                // The height is stored in metres.
                w.values
                    .insert("unconnected_height".into(), (height / 1000.0).into());
                w.level = Some(OnLevel {
                    id: on.id,
                    reaches_above: false,
                });
            });
            kept += 1;
        }
        kept
    }

    /// The height a wall reaching a level at `above_mm` has, in millimetres: the level's height, less
    /// the wall's base, plus its offsets. The architecture's own rule. Path points are in the model's
    /// unit, so the base is taken to millimetres.
    fn reach_height_mm(wall: &OpoObject, above_mm: f64, unit_mm: f64) -> Option<f64> {
        let base = wall.inputs.get(PATH)?.first()?[2] * unit_mm;
        // The offsets are stored in metres.
        let offset = |name: &str| {
            wall.values
                .get(name)
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                * 1000.0
        };
        Some(above_mm + offset("top_offset") - base - offset("base_offset"))
    }

    /// Moves the level and the walls and slabs on it; doors follow at the next refresh. False when
    /// there is no such level or the height is not a number.
    fn set_elevation_only(&mut self, id: u64, elevation: f64) -> bool {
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

    /// Deletes a level with no walls or slabs on it, and no sub-levels. False when it has any, or does
    /// not exist.
    pub fn remove_level(&mut self, id: u64) -> bool {
        self.remove_level_settling(id).is_some()
    }

    /// Deletes a level as [`Self::remove_level`] does, and returns how many walls that reached it kept
    /// the height they had, as their own. None when the level is not deleted.
    pub fn remove_level_settling(&mut self, id: u64) -> Option<usize> {
        let before = self.reaching_walls();
        if !self.remove_level_only(id) {
            return None;
        }
        Some(self.settle_reaching_walls(&before))
    }

    /// Deletes a level with no walls or slabs on it. When it was the current one, the next lower level takes
    /// its place, or else the lowest left.
    fn remove_level_only(&mut self, id: u64) -> bool {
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
        self.edit_opo(id, |wall| {
            let (Some(level), Some(elevation)) = (level, elevation) else {
                wall.level = None;
                return;
            };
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
        });
        true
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

#[cfg(test)]
mod reach_tests {
    use super::*;

    /// A first floor at 3 m with a top at 6.5 m, and a wall on it reaching the top: 3.5 m high.
    fn reaching_wall(unit: Unit) -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let first = doc.add_level("First floor", 3.0).unwrap();
        let top = doc.add_level("Top", 6.5).unwrap();
        let id = doc.add_opo(
            OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 3.0], [5.0, 0.0, 3.0]]),
        );
        doc.edit_opo(id, |w| {
            w.level = Some(OnLevel {
                id: first,
                reaches_above: true,
            });
        });
        (doc, first, top, id)
    }

    #[test]
    fn a_wall_reaching_a_level_keeps_its_height_when_that_level_is_deleted_and_undo_brings_it_back()
    {
        let (mut doc, _first, top, id) = reaching_wall(Unit::Millimetres);
        let before = doc.state().clone();
        assert_eq!(doc.remove_level_settling(top), Some(1));
        let wall = doc.opo_object(id).unwrap();
        assert!((wall.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
        doc.record_change(before);
        assert!(doc.undo());
        assert_eq!(
            doc.opo_object(id).unwrap().level.map(|l| l.reaches_above),
            Some(true)
        );
    }

    #[test]
    fn a_wall_reaching_a_level_in_a_metre_model_keeps_its_height_when_that_level_goes() {
        let (mut doc, _first, top, id) = reaching_wall(Unit::Metres);
        assert_eq!(doc.remove_level_settling(top), Some(1));
        let wall = doc.opo_object(id).unwrap();
        assert!((wall.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
    }

    #[test]
    fn a_wall_keeps_its_height_when_its_level_is_moved_above_all_others() {
        let (mut doc, first, _top, id) = reaching_wall(Unit::Millimetres);
        assert_eq!(doc.set_level_elevation_settling(first, 7000.0), Some(1));
        let wall = doc.opo_object(id).unwrap();
        assert!((wall.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
        assert_eq!(wall.level.map(|l| l.reaches_above), Some(false));
    }

    #[test]
    fn a_wall_still_reaching_a_level_above_keeps_reaching() {
        let (mut doc, first, _top, id) = reaching_wall(Unit::Millimetres);
        assert_eq!(doc.set_level_elevation_settling(first, 3200.0), Some(0));
        assert_eq!(
            doc.opo_object(id).unwrap().level.map(|l| l.reaches_above),
            Some(true)
        );
    }

    #[test]
    fn a_column_reaching_a_level_keeps_its_height_when_that_level_goes() {
        let mut doc = Document::default();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        let top = doc.add_level("Top", 6500.0).unwrap();
        let id = doc.add_opo(OpoObject::new("column").with_input(
            PATH,
            vec![[1000.0, 1000.0, 3000.0], [1000.0, 1000.0, 3000.0]],
        ));
        doc.edit_opo(id, |c| {
            c.level = Some(OnLevel {
                id: first,
                reaches_above: true,
            });
        });
        assert_eq!(doc.remove_level_settling(top), Some(1));
        let column = doc.opo_object(id).unwrap();
        assert!((column.values["unconnected_height"].as_f64().unwrap() - 3.5).abs() < 1e-9);
        assert_eq!(column.level.map(|l| l.reaches_above), Some(false));
    }
}

//! Levels, the named floors of a building (spec `docs/specs/levels.md`, #1258). A level has one
//! number, its height above the model's zero, in the model's unit. They are part of the model:
//! saved with it, and undone with it. A model starts with none.

use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::{Document, Shape, Unit};
use serde::{Deserialize, Serialize};

/// How far above the highest level a new one is offered, in millimetres.
const STOREY_MM: f64 = 3000.0;

/// A column's OPO type: its two points are its foot and its top, so a column that reaches the level
/// above keeps its top there.
use crate::opo::COLUMN_TYPE;

/// A named floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// Identifies it for as long as the document lasts; walls name it by this.
    pub id: u64,
    /// Its name, as the Levels panel shows it. No two levels share one, in any case.
    pub name: String,
    /// Its height above the model's zero, in the model's unit.
    pub elevation: f64,
    /// The cut plane height of the level, in the model's unit above its elevation. A file from before it
    /// has zero, and a new level starts at 1400 mm.
    #[serde(default = "default_cut_height")]
    pub cut_height: f64,
}

/// The cut plane height a level starts with, in millimetres.
pub const CUT_HEIGHT_MM: f64 = 1400.0;

/// A level from before this field has none: zero, which is not used until a level is given one.
fn default_cut_height() -> f64 {
    0.0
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
    /// The levels, oldest first.
    pub fn list(&self) -> &[Level] {
        &self.list
    }

    /// Adds a level and returns its id, or `None` when the name is empty or taken, or the height
    /// is not a number. The first level becomes the current one.
    pub fn add(&mut self, name: &str, elevation: f64) -> Option<u64> {
        let name = name.trim();
        if name.is_empty() || !elevation.is_finite() || self.named(name).is_some() {
            return None;
        }
        let id = self.next;
        self.next += 1;
        // No cut height: the document's own add (Document::add_level) sets the default one.
        self.list.push(Level {
            id,
            name: name.to_owned(),
            elevation,
            cut_height: 0.0,
        });
        self.current.get_or_insert(id);
        Some(id)
    }

    /// Sets the cut height of a level; returns false when there is no level with that id. Used when
    /// a file's levels are added to a document, so their cut heights come with them.
    pub fn set_cut_height(&mut self, id: u64, cut_height: f64) -> bool {
        match self.list.iter_mut().find(|level| level.id == id) {
            Some(level) => {
                level.cut_height = cut_height;
                true
            }
            None => false,
        }
    }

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
        let per_mm = self.state.unit.millimetres();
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
            cut_height: CUT_HEIGHT_MM / per_mm,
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

    /// The name of a column whose top a move of level `id` to `elevation` would put at or below its
    /// base, when there is one. Such a move is refused, and nothing changes.
    #[must_use]
    pub fn level_move_blocked(&self, id: u64, elevation: f64) -> Option<String> {
        let current = self.state.levels.get(id)?.elevation;
        let rise = elevation - current;
        let above_moved = self.state.levels.above(id).map(|l| l.elevation);
        for object in &self.state.objects {
            let Shape::Opo(column) = &object.shape else {
                continue;
            };
            if column.opo_type != COLUMN_TYPE {
                continue;
            }
            let Some(on) = column.level.filter(|l| l.reaches_above).map(|l| l.id) else {
                continue;
            };
            let Some(path) = column.inputs.get(PATH) else {
                continue;
            };
            let base = path.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
            let (base, top) = if on == id {
                // The column moves with its level, and its top stays on the level above.
                (base + rise, above_moved)
            } else if self.state.levels.above(on).map(|l| l.id) == Some(id) {
                // The column's top is on this level, which moves.
                (base, Some(elevation))
            } else {
                continue;
            };
            if top.is_some_and(|top| top <= base) {
                return Some(format!("column {}", object.id));
            }
        }
        None
    }

    /// Changes a level's height and moves every object on it (walls, slabs, columns and beams, and
    /// their doors at the next refresh); a column that reaches the level above keeps its top on that
    /// level. False when there is no such level or the height is not a number.
    pub fn set_level_elevation(&mut self, id: u64, elevation: f64) -> bool {
        if !elevation.is_finite() || self.level_move_blocked(id, elevation).is_some() {
            return false;
        }
        let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        let rise = elevation - level.elevation;
        level.elevation = elevation;
        let walls = self.walls_on_level(id);
        self.translate_all(&walls, [0.0, 0.0, rise]);
        self.columns_reach_the_levels(id);
        true
    }

    /// Each column that reaches the level above has its top on that level: after `moved` changes
    /// height, the columns on it, and the columns on the level below it, are put back on the level
    /// above, so a foot moved up shortens its column rather than lifting its top.
    fn columns_reach_the_levels(&mut self, moved: u64) {
        let columns: Vec<(u64, u64)> = self
            .state
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Opo(x) if x.opo_type == COLUMN_TYPE => {
                    x.level.filter(|l| l.reaches_above).map(|l| (o.id, l.id))
                }
                _ => None,
            })
            .collect();
        for (column, on) in columns {
            let above = self.state.levels.above(on).map(|l| l.id);
            if on != moved && above != Some(moved) {
                continue;
            }
            self.top_on_level_above(column, on);
        }
    }

    /// Puts the top of column `column`, which stands on level `on`, on the level above `on`. Does
    /// nothing when there is no level above.
    fn top_on_level_above(&mut self, column: u64, on: u64) {
        let Some(top) = self.state.levels.above(on).map(|l| l.elevation) else {
            return;
        };
        self.edit_opo(column, |o| {
            if let Some(path) = o.inputs.get_mut(PATH)
                && path.len() == 2
            {
                path[1][2] = top;
            }
        });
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

    /// A copy moved up or down by `rise` belongs to the storey at its new height: a copy keeps its
    /// original's level otherwise, and so moves with that storey when the storey is changed. A
    /// copy at no storey's height is taken off its level and keeps its height.
    pub(crate) fn relevel_copies(&mut self, ids: &[u64], copies: &[u64], rise: f64) {
        if rise == 0.0 {
            return;
        }
        // The same order `copy_with` makes the copies in: the objects in model order.
        let originals: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|object| ids.contains(&object.id))
            .map(|object| object.id)
            .collect();
        for (&original, &copy) in originals.iter().zip(copies) {
            let Some(level) = self.opo_object(original).and_then(|o| o.level) else {
                continue;
            };
            let Some(elevation) = self.state.levels.get(level.id).map(|l| l.elevation) else {
                continue;
            };
            let target = elevation + rise;
            // A rise typed in the model's unit may be rounded (3.28 ft for a storey at 3.28084 ft), so
            // a storey within half a millimetre counts, and the nearest one wins.
            let tolerance = 0.5 / self.state.unit.millimetres();
            let storey = self
                .state
                .levels
                .list
                .iter()
                .filter(|l| (l.elevation - target).abs() <= tolerance)
                .min_by(|a, b| {
                    (a.elevation - target)
                        .abs()
                        .total_cmp(&(b.elevation - target).abs())
                })
                .map(|l| l.id);
            self.put_on_level(copy, storey);
            // A column copy that reaches the level above reaches the one above its new storey.
            let reaches = self.opo_object(copy).is_some_and(|o| {
                o.opo_type == COLUMN_TYPE && o.level.is_some_and(|l| l.reaches_above)
            });
            if let Some(on) = storey.filter(|_| reaches) {
                self.top_on_level_above(copy, on);
            }
        }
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
        // A locked or hidden object keeps its level, and the level command says so.
        if self.count_left(&[id]).is_empty() {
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
            // Every point moves with the storey, so a column keeps its height and a sloped beam its
            // slope; a flat wall or slab lands on the storey exactly as before.
            let shift = elevation - base;
            for p in wall.inputs.values_mut().flatten() {
                p[2] += shift;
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
    fn a_column_reaching_the_level_above_keeps_its_top_on_it_when_either_level_moves() {
        // Ground 0, first floor 3000, roof 6000 (in millimetres). A column stands on the first floor
        // and reaches the roof: foot 3000, top 6000.
        let (mut doc, _, first, roof) = house();
        let mut column = OpoObject::new(COLUMN_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 3000.0], [0.0, 0.0, 6000.0]]);
        column.level = Some(OnLevel {
            id: first,
            reaches_above: true,
        });
        let id = doc.add_opo(column);
        let path = |doc: &Document| doc.opo_object(id).expect("the column").inputs[PATH].clone();

        // The first floor rises by 500: the foot rises with it, and the top stays on the roof.
        assert!(doc.set_level_elevation(first, 3500.0));
        assert_eq!(path(&doc)[0][2], 3500.0, "the foot moves with its level");
        assert_eq!(path(&doc)[1][2], 6000.0, "the top stays on the roof");

        // The roof rises by 400: the top follows it.
        assert!(doc.set_level_elevation(roof, 6400.0));
        assert_eq!(path(&doc)[1][2], 6400.0, "the top follows the roof");
        assert_eq!(
            path(&doc)[0][2],
            3500.0,
            "the foot stays on the first floor"
        );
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

    #[test]
    fn a_new_level_starts_with_its_cut_height_and_an_old_one_has_none() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let cut = doc.state().levels.get(ground).unwrap().cut_height;
        assert!((cut - CUT_HEIGHT_MM / doc.state().unit.millimetres()).abs() < 1e-9);
        let old: Level = serde_json::from_str(r#"{"id":3,"name":"Old","elevation":0.0}"#).unwrap();
        assert_eq!(old.cut_height, 0.0);
    }
}

#[cfg(test)]
mod shift_with_storey_tests {
    use super::OnLevel;
    const COLUMN_TYPE: &str = "IfcColumn";
    use crate::Document;
    use crate::opo::{OpoObject, PATH};

    #[test]
    fn a_column_and_a_sloped_beam_copied_up_a_storey_keep_their_height_and_slope() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        let mut column =
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        column.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let mut beam =
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 600.0]]);
        beam.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let column = doc.add_opo(column);
        let beam = doc.add_opo(beam);
        let moved = doc.copy(&[column, beam], [0.0, 0.0, 3000.0]);
        let on = doc.opo_object(moved[0]).unwrap();
        // This fix is about the points; the copy's level is set elsewhere, so it is not checked here.
        let _ = first;
        assert_eq!(on.inputs[PATH][0][2], 3000.0);
        assert_eq!(
            on.inputs[PATH][1][2], 6000.0,
            "the column keeps its 3 m height"
        );
        let slope = doc.opo_object(moved[1]).unwrap();
        assert_eq!(slope.inputs[PATH][1][2] - slope.inputs[PATH][0][2], 600.0);
    }
}

#[cfg(test)]
mod copy_level_tests {
    use super::{COLUMN_TYPE, OnLevel};
    use crate::Document;
    use crate::Unit;
    use crate::opo::{OpoObject, PATH};

    /// A wall on the ground floor, 5000 long, with its path at the ground's height.
    fn ground_wall(doc: &mut Document, ground: u64, length: f64) -> u64 {
        let wall = doc.add_opo(
            OpoObject::new("wall").with_input(PATH, vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(wall, Some(ground)));
        wall
    }

    #[test]
    fn a_copy_moved_up_a_storey_belongs_to_that_storey_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3500.0).unwrap();
        let wall = ground_wall(&mut doc, ground, 5000.0);
        let copy = doc.copy(&[wall], [0.0, 0.0, 3500.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert_eq!(on.level.map(|l| l.id), Some(first));
        assert_eq!(on.inputs[PATH][0][2], 3500.0);
        assert!(doc.walls_on_level(first).contains(&copy));
        assert!(!doc.walls_on_level(ground).contains(&copy));
        // Changing the ground floor leaves the copy where the first floor is.
        assert!(doc.set_level_elevation(ground, 500.0));
        assert_eq!(doc.opo_object(copy).unwrap().inputs[PATH][0][2], 3500.0);
    }

    #[test]
    fn a_copy_moved_to_no_storey_is_taken_off_its_level_and_keeps_its_height_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        doc.add_level("First floor", 3.5).unwrap();
        let wall = ground_wall(&mut doc, ground, 5.0);
        let copy = doc.copy(&[wall], [0.0, 0.0, 2.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert!(on.level.is_none(), "2 m is no storey's height");
        assert_eq!(on.inputs[PATH][0][2], 2.0);
        assert!(!doc.walls_on_level(ground).contains(&copy));
    }

    /// A column on the ground floor, from its floor to the first floor, reaching it.
    fn ground_column(doc: &mut Document, ground: u64, top: f64) -> u64 {
        let mut column =
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, top]]);
        column.level = Some(OnLevel {
            id: ground,
            reaches_above: true,
        });
        doc.add_opo(column)
    }

    #[test]
    fn a_column_copied_up_a_storey_stands_on_it_and_reaches_the_next_in_millimetres() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        doc.add_level("Roof", 6500.0).unwrap();
        let column = ground_column(&mut doc, ground, 3000.0);
        let copy = doc.copy(&[column], [0.0, 0.0, 3000.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert_eq!(on.level.map(|l| l.id), Some(first));
        assert_eq!(
            on.inputs[PATH][0][2], 3000.0,
            "the foot is on the first floor"
        );
        assert_eq!(
            on.inputs[PATH][1][2], 6500.0,
            "the top is on the roof, not 6000 above"
        );
    }

    #[test]
    fn a_column_copied_up_a_storey_reaches_the_next_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3.0).unwrap();
        doc.add_level("Roof", 6.5).unwrap();
        let column = ground_column(&mut doc, ground, 3.0);
        let copy = doc.copy(&[column], [0.0, 0.0, 3.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert_eq!(on.level.map(|l| l.id), Some(first));
        assert_eq!(on.inputs[PATH][0][2], 3.0);
        assert_eq!(on.inputs[PATH][1][2], 6.5, "the top is on the roof, 6.5 m");
    }

    #[test]
    fn a_rise_typed_in_feet_and_rounded_still_lands_a_copy_on_the_storey_it_is_meant_for() {
        // In a feet model a storey one metre up is at 3.28084 ft. Typed as 3.28 ft, the copy's
        // rise misses it by less than half a millimetre, and it still lands on the first floor.
        let mut doc = Document::default();
        doc.set_unit(Unit::Feet, false);
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3.28084).unwrap();
        let mut column = OpoObject::new("IfcColumn")
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 9.84252]]);
        column.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let id = doc.add_opo(column);
        let copy = doc.copy(&[id], [0.0, 0.0, 3.28])[0];
        assert_eq!(
            doc.opo_object(copy).unwrap().level.map(|l| l.id),
            Some(first)
        );
    }

    #[test]
    fn a_level_moved_past_a_reaching_columns_base_is_refused_and_nothing_changes() {
        // A column stands on ground (0) and reaches the first floor (3000). Raising ground to 3500
        // would put its base above its top.
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let _first = doc.add_level("First floor", 3000.0).unwrap();
        let mut column =
            OpoObject::new("IfcColumn").with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        column.level = Some(OnLevel {
            id: ground,
            reaches_above: true,
        });
        let column = doc.add_opo(column);
        assert_eq!(
            doc.level_move_blocked(ground, 3500.0),
            Some(format!("column {column}"))
        );
        assert!(!doc.set_level_elevation(ground, 3500.0));
        assert_eq!(
            doc.state().levels.get(ground).map(|l| l.elevation),
            Some(0.0)
        );
        assert_eq!(
            doc.level_move_blocked(ground, 2000.0),
            None,
            "a lower move is fine"
        );
    }

    #[test]
    fn a_beam_copied_up_a_storey_stands_at_the_storey_it_lands_on() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        let mut beam =
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        beam.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let id = doc.add_opo(beam);
        let copy = doc.copy(&[id], [0.0, 0.0, 3000.0])[0];
        let on = doc.opo_object(copy).unwrap();
        assert_eq!(on.level.map(|l| l.id), Some(first));
        assert_eq!(
            on.inputs[PATH][0][2], 3000.0,
            "both ends move up to the first floor"
        );
        assert_eq!(on.inputs[PATH][1][2], 3000.0);
    }

    #[test]
    fn a_column_and_a_sloped_beam_copied_up_a_storey_keep_their_height_and_slope() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let first = doc.add_level("First floor", 3000.0).unwrap();
        let mut column =
            OpoObject::new("IfcColumn").with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        column.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let mut beam =
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 600.0]]);
        beam.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let column = doc.add_opo(column);
        let beam = doc.add_opo(beam);
        let copies = doc.copy(&[column, beam], [0.0, 0.0, 3000.0]);
        let on_column = doc.opo_object(copies[0]).unwrap();
        assert_eq!(on_column.level.map(|l| l.id), Some(first));
        assert_eq!(
            on_column.inputs[PATH][0][2], 3000.0,
            "the foot is on the first floor"
        );
        assert_eq!(
            on_column.inputs[PATH][1][2], 6000.0,
            "the top keeps its 3 m height"
        );
        let on_beam = doc.opo_object(copies[1]).unwrap();
        assert_eq!(on_beam.inputs[PATH][0][2], 3000.0);
        assert_eq!(
            on_beam.inputs[PATH][1][2], 3600.0,
            "the beam keeps its 600 mm rise"
        );
    }
}

#[cfg(test)]
mod copy_tests {
    use super::{COLUMN_TYPE, OnLevel};
    use crate::opo::{OpoObject, PATH};
    use crate::{Document, ProfileCurve};

    #[test]
    fn a_column_with_its_own_profile_copied_up_a_storey_joins_that_storey_and_keeps_its_profile() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3000.0).expect("a level");
        let square = ProfileCurve::from_points(
            &[[0.0, 0.0], [230.0, 0.0], [230.0, 230.0], [0.0, 230.0]],
            true,
        )
        .expect("a square profile");
        let profile = doc
            .add_own_profile("Column 230", square, Vec::new(), [115.0, 115.0])
            .expect("a new profile");
        let mut column =
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        column.own_profile = Some(profile);
        column.level = Some(OnLevel {
            id: ground,
            reaches_above: false,
        });
        let id = doc.add_opo(column);
        let copies = doc.copy(&[id], [1000.0, 0.0, 3000.0]);
        let copy = doc
            .opo_object(copies[0])
            .expect("the copy is an OPO object");
        assert_eq!(
            copy.level.map(|l| l.id),
            Some(first),
            "the copy joins the storey it was copied to"
        );
        assert_eq!(copy.own_profile, Some(profile), "it keeps its own profile");
        assert_eq!(copy.opo_type, COLUMN_TYPE);
    }
}

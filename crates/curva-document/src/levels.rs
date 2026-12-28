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
    /// The cut plane height of the level, in the model's unit above its elevation. A file from before it
    /// has zero, and a new level starts at 1400 mm.
    #[serde(default = "default_cut_height")]
    pub cut_height: f64,
    /// Whether it is hidden: its walls, slabs and other objects on it are not drawn. A level
    /// that is shown (the default) draws as before.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// The top offset of the level, in the model's unit, added to its elevation for the level's
    /// top. A file from before it has zero; a new level starts at 0 mm, so nothing moves for slabs or walls until it is typed.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub top_offset: f64,
    /// The bottom offset of the level, in the model's unit, added to its elevation for its
    /// underside, which is where a wall reaching the level below stops. A file from before it has
    /// zero; a new level starts at -290 mm, the thickness of the built-in slab, so a wall below meets a slab on the level above.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bottom_offset: f64,
    /// The level this one is a sub-level of, if any: it moves with that level, and a wall reaching the
    /// level above does not count it. A file from before the field has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
}

impl Level {
    /// The underside of the level: its elevation plus its bottom offset. The one place that works
    /// this out, so a wall reaching the level above stops at the same height the panel shows.
    #[must_use]
    pub fn underside(&self) -> f64 {
        self.elevation + self.bottom_offset
    }
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

/// The cut plane height a level starts with, in millimetres.
pub const CUT_HEIGHT_MM: f64 = 1400.0;

/// The top offset a new level starts with, in millimetres.
pub const TOP_OFFSET_MM: f64 = 0.0;

/// The bottom offset a new level starts with, in millimetres: minus the built-in slab's thickness
/// (60 + 30 + 200), so one number decides where a wall below stops and where the slab above starts.
pub const BOTTOM_OFFSET_MM: f64 = -290.0;

/// A level from before this field has none: zero, which is not used until a level is given one.
fn default_cut_height() -> f64 {
    0.0
}

/// Whether a flag is off, for `skip_serializing_if`: a default flag is left out of the file.
fn is_false(flag: &bool) -> bool {
    !*flag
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
    /// The levels hidden before Isolate was used, so Show All brings back what was shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hidden_before_isolate: Option<Vec<u64>>,
    /// The saved level states, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    states: Vec<LevelState>,
}

/// A saved state: the hidden flag of each level by id. A level added since it was saved is not in
/// it, so restoring keeps that level's own flag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelState {
    /// Its name. No two states share one.
    pub name: String,
    /// Each covered level's id and whether it was hidden.
    pub hidden: Vec<(u64, bool)>,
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
            hidden: false,
            parent: None,
            top_offset: 0.0,
            bottom_offset: 0.0,
        });
        self.current.get_or_insert(id);
        Some(id)
    }

    /// Sets the cut height of a level; returns false when there is no level with that id. Used when
    /// a file's levels are added to a document, so their cut heights come with them.
    /// Sets the top and bottom offsets of a level, in the model's unit. Refuses a value that is not a
    /// number, and an unknown level.
    /// The parent of a level, when it is a sub-level of a full level that exists. A parent that is
    /// missing, is the level itself, or is itself a sub-level counts as none, so a circle reads as
    /// no parent at all.
    #[must_use]
    pub fn parent_of(&self, id: u64) -> Option<u64> {
        let parent = self.get(id)?.parent?;
        if parent == id {
            return None;
        }
        self.get(parent)?.parent.is_none().then_some(parent)
    }

    /// The sub-levels of a level, in the order of the list.
    #[must_use]
    pub fn sub_levels_of(&self, id: u64) -> Vec<u64> {
        self.list
            .iter()
            .filter(|level| self.parent_of(level.id) == Some(id))
            .map(|level| level.id)
            .collect()
    }

    /// Makes a level a sub-level of a full level, or none. Refused for an unknown level or parent,
    /// a parent that is itself a sub-level, a level that is its own parent, and a level that has
    /// sub-levels of its own.
    pub fn set_parent(&mut self, id: u64, parent: Option<u64>) -> bool {
        if self.get(id).is_none() {
            return false;
        }
        if let Some(p) = parent {
            let full = self.get(p).is_some_and(|l| l.parent.is_none());
            if p == id || !full || !self.sub_levels_of(id).is_empty() {
                return false;
            }
        }
        match self.list.iter_mut().find(|level| level.id == id) {
            Some(level) => {
                level.parent = parent;
                true
            }
            None => false,
        }
    }

    pub fn set_offsets(&mut self, id: u64, top: f64, bottom: f64) -> bool {
        if !top.is_finite() || !bottom.is_finite() {
            return false;
        }
        match self.list.iter_mut().find(|level| level.id == id) {
            Some(level) => {
                level.top_offset = top;
                level.bottom_offset = bottom;
                true
            }
            None => false,
        }
    }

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
        self.list.is_empty() && self.states.is_empty()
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

    /// Whether the level is hidden. False for an unknown id.
    #[must_use]
    pub fn is_hidden(&self, id: u64) -> bool {
        self.get(id).is_some_and(|level| level.hidden)
    }

    /// Hides or shows a level. False when there is no such level, or when it is the current one
    /// and would be hidden: new walls go on the current level, so it stays shown.
    pub fn set_hidden(&mut self, id: u64, hidden: bool) -> bool {
        if hidden && self.current == Some(id) {
            return false;
        }
        match self.list.iter_mut().find(|level| level.id == id) {
            Some(level) => {
                level.hidden = hidden;
                true
            }
            None => false,
        }
    }

    /// Shows only this level, and makes it the current one, so new walls are seen. Every other
    /// level is hidden. False when there is no such level.
    pub fn isolate(&mut self, id: u64) -> bool {
        if self.get(id).is_none() {
            return false;
        }
        if self.hidden_before_isolate.is_none() {
            let hidden = self
                .list
                .iter()
                .filter(|l| l.hidden)
                .map(|l| l.id)
                .collect();
            self.hidden_before_isolate = Some(hidden);
        }
        for level in &mut self.list {
            level.hidden = level.id != id;
        }
        self.current = Some(id);
        true
    }

    /// Shows every level again. After Isolate, the levels hidden before it are hidden again,
    /// so what was visible before Isolate comes back.
    pub fn show_all(&mut self) {
        let before = self.hidden_before_isolate.take();
        for level in &mut self.list {
            level.hidden = before.as_ref().is_some_and(|ids| ids.contains(&level.id));
        }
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
            .filter(|level| level.elevation > from && self.parent_of(level.id).is_none())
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
            hidden: false,
            parent: None,
            top_offset: TOP_OFFSET_MM / per_mm,
            bottom_offset: BOTTOM_OFFSET_MM / per_mm,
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
    /// Sets the top and bottom offsets of a level, in the model's unit. Refuses a value that is not a
    /// number, and an unknown level, and changes nothing then.
    pub fn set_level_offsets(&mut self, id: u64, top: f64, bottom: f64) -> bool {
        self.state.levels.set_offsets(id, top, bottom)
    }

    /// Makes a level a sub-level of a full level, or none; see [`Levels::set_parent`].
    pub fn set_level_parent(&mut self, id: u64, parent: Option<u64>) -> bool {
        self.state.levels.set_parent(id, parent)
    }

    pub fn set_level_elevation(&mut self, id: u64, elevation: f64) -> bool {
        if !elevation.is_finite() {
            return false;
        }
        let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        let rise = elevation - level.elevation;
        level.elevation = elevation;
        // The sub-levels move with their parent, by the same rise, with what stands on them.
        let subs = self.state.levels.sub_levels_of(id);
        for sub in &subs {
            if let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == *sub) {
                level.elevation += rise;
            }
        }
        for level in std::iter::once(id).chain(subs) {
            let walls = self.walls_on_level(level);
            self.translate_all(&walls, [0.0, 0.0, rise]);
        }
        true
    }

    /// Deletes a level with no walls or slabs on it. When it was the current one, the next lower level takes
    /// its place, or else the lowest left.
    /// Whether a level holds objects, or any of its sub-levels does. Such a level cannot be removed.
    #[must_use]
    pub fn level_holds_objects(&self, id: u64) -> bool {
        std::iter::once(id)
            .chain(self.state.levels.sub_levels_of(id))
            .any(|level| !self.walls_on_level(level).is_empty())
    }

    pub fn remove_level(&mut self, id: u64) -> bool {
        if self.level_holds_objects(id) {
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

    /// Hides or shows a level, as one undo step. False when there is no such level.
    pub fn set_level_hidden(&mut self, id: u64, hidden: bool) -> bool {
        self.state.levels.set_hidden(id, hidden)
    }

    /// Saves the hidden flag of every level under a name. False when the name is empty or taken.
    pub fn save_level_state(&mut self, name: &str) -> bool {
        let name = name.trim();
        let levels = &mut self.state.levels;
        if name.is_empty() || levels.states.iter().any(|s| s.name == name) {
            return false;
        }
        let hidden = levels.list.iter().map(|l| (l.id, l.hidden)).collect();
        levels.states.push(LevelState {
            name: name.to_owned(),
            hidden,
        });
        true
    }

    /// Restores a saved state's hidden flags for the levels it covers. The current level stays
    /// shown, as it cannot be hidden. Levels it does not cover keep their flags. False when there
    /// is no such state. The caller records the change, so one undo takes it back.
    pub fn restore_level_state(&mut self, name: &str) -> bool {
        let levels = &mut self.state.levels;
        let Some(state) = levels.states.iter().find(|s| s.name == name).cloned() else {
            return false;
        };
        for (id, hidden) in state.hidden {
            let current = levels.current == Some(id);
            if let Some(level) = levels.list.iter_mut().find(|l| l.id == id) {
                level.hidden = hidden && !current;
            }
        }
        true
    }

    /// Deletes a saved state. False when there is none by that name.
    pub fn delete_level_state(&mut self, name: &str) -> bool {
        let states = &mut self.state.levels.states;
        let before = states.len();
        states.retain(|s| s.name != name);
        states.len() != before
    }

    /// The saved states' names, oldest first.
    #[must_use]
    pub fn level_state_names(&self) -> Vec<String> {
        self.state
            .levels
            .states
            .iter()
            .map(|s| s.name.clone())
            .collect()
    }

    /// Shows only this level, as one undo step. False when there is no such level.
    pub fn isolate_level(&mut self, id: u64) -> bool {
        self.state.levels.isolate(id)
    }

    /// Shows every level, as one undo step.
    pub fn show_all_levels(&mut self) {
        self.state.levels.show_all();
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
            level.top_offset *= factor;
            level.bottom_offset *= factor;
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

    #[test]
    fn a_new_level_starts_with_its_cut_height_and_an_old_one_has_none() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).unwrap();
        let cut = doc.state().levels.get(ground).unwrap().cut_height;
        assert!((cut - CUT_HEIGHT_MM / doc.state().unit.millimetres()).abs() < 1e-9);
        let old: Level = serde_json::from_str(r#"{"id":3,"name":"Old","elevation":0.0}"#).unwrap();
        assert_eq!(old.cut_height, 0.0);
    }

    #[test]
    fn isolate_shows_one_level_and_hides_the_others_then_show_all_clears_them() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.0).expect("a level");
        let roof = doc.add_level("Roof", 6.0).expect("a level");
        assert!(doc.isolate_level(first));
        assert!(doc.state().levels.is_hidden(ground));
        assert!(!doc.state().levels.is_hidden(first));
        assert!(doc.state().levels.is_hidden(roof));
        doc.show_all_levels();
        assert!(!doc.state().levels.is_hidden(ground));
        assert!(!doc.state().levels.is_hidden(roof));
    }

    #[test]
    fn the_current_level_cannot_be_hidden_and_isolate_makes_its_level_current() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.0).expect("a level");
        // The first level added is current.
        assert!(!doc.set_level_hidden(ground, true));
        assert!(!doc.state().levels.is_hidden(ground));
        assert!(doc.set_current_level(first));
        assert!(doc.set_level_hidden(ground, true));
        assert!(doc.isolate_level(ground));
        assert_eq!(doc.state().levels.current().map(|l| l.id), Some(ground));
        assert!(!doc.state().levels.is_hidden(ground));
    }

    #[test]
    fn hiding_an_unknown_level_changes_nothing() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        assert!(!doc.set_level_hidden(ground + 99, true));
        assert!(!doc.isolate_level(ground + 99));
        assert!(!doc.state().levels.is_hidden(ground));
    }

    /// A wall on the first level, and the document with the first level hidden.
    fn wall_on_hidden_level() -> (Document, u64, u64) {
        let mut doc = Document::default();
        let _ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.0).expect("a level");
        let mut wall = crate::opo::OpoObject::new("IfcWall")
            .with_input(crate::opo::PATH, vec![[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]);
        wall.level = Some(crate::levels::OnLevel {
            id: first,
            reaches_above: false,
        });
        let id = doc.add_opo(wall);
        assert!(doc.set_level_hidden(first, true));
        (doc, first, id)
    }

    #[test]
    fn an_object_on_a_hidden_level_cannot_be_picked_or_shown() {
        // Untested in the cloud until the run: written without a build on this PC.
        // Picking uses `selectable`, and snapping and drawing use `is_shown`. `select` by id
        // does not filter, so it is not claimed here.
        let (doc, _first, id) = wall_on_hidden_level();
        assert!(!doc.selectable().contains(&id), "not pickable");
        let object = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the wall");
        assert!(
            !doc.state().is_shown(object),
            "not drawn, and not snapped to"
        );
    }

    #[test]
    fn undo_brings_a_hidden_level_back() {
        // Untested in the cloud until the run: written without a build on this PC.
        let mut doc = Document::default();
        let _ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3.0).expect("a level");
        let before = doc.state().clone();
        assert!(doc.set_level_hidden(first, true));
        doc.record_change(before);
        assert!(doc.state().levels.is_hidden(first));
        assert!(doc.undo());
        assert!(!doc.state().levels.is_hidden(first), "the level is back");
    }
}

#[cfg(test)]
mod offset_tests {
    use crate::Document;
    use crate::levels::{Level, Levels};

    #[test]
    fn a_new_level_starts_with_the_offsets_and_an_old_file_reads_zero() {
        let mut doc = Document::default();
        let id = doc.add_level("Ground", 0.0).unwrap();
        let level = doc.state().levels.get(id).unwrap();
        assert!(level.top_offset.abs() < 1e-9, "{}", level.top_offset);
        assert!(
            (level.bottom_offset + 350.0).abs() < 1e-9,
            "{}",
            level.bottom_offset
        );
        let old: Level =
            serde_json::from_str(r#"{"id":1,"name":"Old","elevation":3.0,"cut_height":1.4}"#)
                .unwrap();
        assert_eq!(old.top_offset, 0.0);
        assert_eq!(old.bottom_offset, 0.0);
        assert_eq!(old.underside(), 3.0);
    }

    #[test]
    fn offsets_are_saved_and_read_back_and_a_zero_offset_is_not_written() {
        let mut levels = Levels::default();
        let id = levels.add("Mezzanine", 3.0).unwrap();
        assert!(levels.set_offsets(id, 0.2, -0.35));
        let text = serde_json::to_string(&levels).unwrap();
        let back: Levels = serde_json::from_str(&text).unwrap();
        let level = back.get(id).unwrap();
        assert_eq!((level.top_offset, level.bottom_offset), (0.2, -0.35));
        assert!((level.underside() - 2.65).abs() < 1e-9);
        let mut zero = Levels::default();
        zero.add("Ground", 0.0);
        assert!(
            !serde_json::to_string(&zero)
                .unwrap()
                .contains("bottom_offset")
        );
    }

    #[test]
    fn a_value_that_is_not_a_number_or_an_unknown_level_changes_nothing() {
        let mut levels = Levels::default();
        let id = levels.add("Ground", 0.0).unwrap();
        assert!(!levels.set_offsets(id, f64::NAN, 0.0));
        assert!(!levels.set_offsets(99, 0.0, 0.0));
        assert_eq!(levels.get(id).unwrap().top_offset, 0.0);
    }
}

#[cfg(test)]
mod offset_undo_tests {
    use crate::Document;

    #[test]
    fn undo_brings_the_offsets_of_a_level_back_in_one_step() {
        let mut doc = Document::default();
        let first = doc.add_level("First", 3.0).expect("a level");
        let before = doc.state().clone();
        assert!(doc.set_level_offsets(first, -0.05, -0.29));
        doc.record_change(before);
        assert!(doc.undo());
        let level = doc.state().levels.get(first).expect("the level");
        assert_eq!((level.top_offset, level.bottom_offset), (0.0, -0.29));
    }
}

#[cfg(test)]
mod sublevel_tests {
    use crate::Document;
    use crate::levels::{Levels, OnLevel};
    use crate::opo::OpoObject;

    /// Ground at 0, first floor at 3000, and a mezzanine at 1500 that is a sub-level of ground.
    fn house() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let first = doc.add_level("First", 3000.0).expect("a level");
        let mezz = doc.add_level("Mezzanine", 1500.0).expect("a level");
        assert!(doc.set_level_parent(mezz, Some(ground)));
        (doc, ground, first, mezz)
    }

    fn wall_on(doc: &mut Document, level: u64) {
        let mut wall = OpoObject::new("IfcWall");
        wall.level = Some(OnLevel {
            id: level,
            reaches_above: false,
        });
        doc.add_opo(wall);
    }

    #[test]
    fn a_sub_level_is_not_the_one_a_wall_reaches_and_moves_with_its_parent() {
        let (mut doc, ground, first, mezz) = house();
        assert_eq!(doc.state().levels.above(ground).map(|l| l.id), Some(first));
        assert!(doc.set_level_elevation(ground, 100.0));
        assert_eq!(
            doc.state().levels.get(mezz).map(|l| l.elevation),
            Some(1600.0)
        );
        assert_eq!(
            doc.state().levels.get(first).map(|l| l.elevation),
            Some(3000.0)
        );
    }

    #[test]
    fn a_circle_or_a_missing_parent_reads_as_no_parent() {
        let levels: Levels = serde_json::from_str(
            r#"{"list":[
                {"id":1,"name":"A","elevation":0.0,"cut_height":0.0,"parent":2},
                {"id":2,"name":"B","elevation":1.0,"cut_height":0.0,"parent":1},
                {"id":3,"name":"C","elevation":2.0,"cut_height":0.0,"parent":9}],"next":4}"#,
        )
        .expect("levels");
        assert_eq!(levels.parent_of(1), None);
        assert_eq!(levels.parent_of(2), None);
        assert_eq!(levels.parent_of(3), None);
    }

    #[test]
    fn a_parent_that_is_a_sub_level_or_a_circle_is_refused() {
        let (mut doc, ground, _first, mezz) = house();
        let loft = doc.add_level("Loft", 4500.0).expect("a level");
        assert!(!doc.set_level_parent(loft, Some(mezz)), "a sub-level");
        assert!(!doc.set_level_parent(ground, Some(ground)), "itself");
        assert!(!doc.set_level_parent(ground, Some(loft)), "has sub-levels");
    }

    #[test]
    fn a_level_with_objects_or_with_sub_levels_that_hold_objects_is_not_removed() {
        let (mut doc, ground, _first, mezz) = house();
        wall_on(&mut doc, mezz);
        assert!(
            doc.level_holds_objects(ground),
            "its sub-level holds a wall"
        );
        assert!(!doc.remove_level(ground));
        assert!(!doc.remove_level(mezz));
        let spare = doc.add_level("Spare", 6000.0).expect("a level");
        assert!(doc.remove_level(spare), "an empty level goes");
    }
}

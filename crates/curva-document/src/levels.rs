//! Levels, the named floors of a building (spec `docs/specs/levels.md`, #1258). A level has one
//! number, its height above the model's zero, in the model's unit. They are part of the model:
//! saved with it, and undone with it. A model starts with none.

use crate::object::ObjectLevel;
use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::{Document, Shape, Unit};

mod duplicate;
mod several;
mod states;
mod switches;
use serde::{Deserialize, Serialize};
pub use several::LevelRun;
use std::collections::BTreeSet;

/// How far above the highest level a new one is offered, in millimetres.
const STOREY_MM: f64 = 3000.0;

/// How many pieces a building boundary is sampled in, for the test of a point inside it.
const BOUNDARY_SEGMENTS: usize = 64;

/// `base - Copy 01`, or `02`, `03`… the first that `taken` does not refuse.
fn copy_name(taken: impl Fn(&str) -> bool, base: &str) -> String {
    (1..)
        .map(|n| format!("{base} - Copy {n:02}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// The area a closed ring encloses in plan, unsigned (shoelace formula).
#[must_use]
pub fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let twice: f64 = (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() / 2.0
}

/// Whether a point lies inside a closed ring in plan (even–odd rule). A ring of under three points
/// encloses nothing.
#[must_use]
pub fn point_in_ring(ring: &[[f64; 2]], p: [f64; 2]) -> bool {
    if ring.len() < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// A named floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// Identifies it for as long as the document lasts; walls name it by this.
    pub id: u64,
    /// Its name, as the Levels panel shows it. No two levels share one, in any case.
    pub name: String,
    /// Its height above the model's zero, in the model's unit.
    pub elevation: f64,
    /// The level this one is a sub-level of, by id; `None` for a level of the model. A sub-level
    /// moves with its parent, one step deep only (spec `level-model.md`, part 2). A file from before
    /// sub-levels has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<u64>,
    /// For a sub-level, its height above its parent's elevation, in the model's unit. It stays the
    /// same when the parent moves, so the sub-level's elevation follows it.
    #[serde(default)]
    pub offset: f64,
    /// The building the level belongs to, by id; `None` for a level of the model, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub building: Option<u64>,
    /// Whether it is hidden: its walls, slabs and other objects on it are not drawn. A level
    /// that is shown (the default) draws as before.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hidden: bool,
    /// Whether it is locked: its objects are not picked or edited. Absent means unlocked.
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
    /// The cut plane height of the level, in the model's unit above its elevation. A file from before it
    /// has zero, and a new level starts at 1400 mm.
    #[serde(default = "default_cut_height")]
    pub cut_height: f64,
    /// The top offset, in the model's unit: moves the upper limit of the level, so that a slab or wall
    /// reaching into the level above is cut where this says. A negative number moves it down.
    #[serde(default = "default_top_offset")]
    pub top_offset: f64,
    /// The bottom offset, in the model's unit: moves the lower limit the same way.
    #[serde(default = "default_bottom_offset")]
    pub bottom_offset: f64,
}

/// The cut plane height a level starts with, in millimetres.
pub const CUT_HEIGHT_MM: f64 = 1400.0;
/// The top offset a level starts with, in millimetres.
pub const TOP_OFFSET_MM: f64 = -350.0;
/// The bottom offset a level starts with, in millimetres.
pub const BOTTOM_OFFSET_MM: f64 = -50.0;

/// A level from before these fields has none: zero, which is not used until a level is given one.
fn default_cut_height() -> f64 {
    0.0
}

fn default_top_offset() -> f64 {
    0.0
}

fn default_bottom_offset() -> f64 {
    0.0
}

/// A saved level state: which levels are hidden and locked, by id, as they stood when it was saved.
/// Restoring it touches only those levels, so a level added since keeps its own state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LevelState {
    /// The state's name; no two states share one.
    pub name: String,
    /// Each level the state covers: its id, whether it was hidden, and whether it was locked.
    pub levels: Vec<(u64, bool, bool)>,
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
    /// Levels whose walls, slabs and plain objects stay where they are when the level moves. None by
    /// default: objects follow their level.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    fixed_levels: BTreeSet<u64>,
    /// Objects that stay where they are when their level moves. None by default.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    fixed_objects: BTreeSet<u64>,
    /// The levels, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    list: Vec<Level>,
    /// The id the next level receives.
    #[serde(default)]
    next: u64,
    /// The level new walls are drawn on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    current: Option<u64>,
    /// The buildings the levels may belong to (spec `level-model.md`, part 4). A file from before
    /// buildings has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    buildings: Vec<Building>,
    /// The id the next building receives.
    #[serde(default, skip_serializing_if = "is_zero")]
    next_building: u64,
    /// The saved level states, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    states: Vec<LevelState>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// The height a wall reaching a level at `above_mm` has, in millimetres: the level's height, less the
/// wall's base, plus its offsets. The architecture's own rule (`curva-architecture`'s levels). Path
/// points are in the model's unit, so the base is taken to millimetres.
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

/// A building: a name, a base height, and its own levels. Its boundary is an optional closed
/// curve, by object id, used for drawing and for picking the building a new object goes to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    /// Identifies it for as long as the document lasts.
    pub id: u64,
    /// Its name. No two buildings share one.
    pub name: String,
    /// Its base height above the model's zero, in the model's unit. Its levels stand above it.
    pub base: f64,
    /// The closed curve that bounds it, if one is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<u64>,
}

impl Levels {
    /// Whether the model has never had a level, so that files can leave all this out.
    #[must_use]
    pub fn is_unused(&self) -> bool {
        self.list.is_empty()
            && self.next == 0
            && self.buildings.is_empty()
            && self.states.is_empty()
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

    /// Whether the level is hidden, or, for a sub-level, its parent is. False for an unknown id.
    #[must_use]
    pub fn is_hidden(&self, id: u64) -> bool {
        self.get(id).is_some_and(|level| {
            level.hidden
                || level
                    .parent
                    .and_then(|parent| self.get(parent))
                    .is_some_and(|parent| parent.hidden)
        })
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
        // The level and the levels it stands on stay shown: a sub-level is hidden by a hidden parent.
        let mut shown = vec![id];
        let mut at = id;
        while let Some(parent) = self.get(at).and_then(|l| l.parent) {
            if shown.contains(&parent) {
                break;
            }
            shown.push(parent);
            at = parent;
        }
        for level in &mut self.list {
            level.hidden = !shown.contains(&level.id);
        }
        self.current = Some(id);
        true
    }

    /// Shows every level again.
    pub fn show_all(&mut self) {
        for level in &mut self.list {
            level.hidden = false;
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
            .filter(|level| level.elevation > from)
            .min_by(|a, b| a.elevation.total_cmp(&b.elevation))
    }

    /// Every level, oldest first.
    #[must_use]
    pub fn all(&self) -> &[Level] {
        &self.list
    }

    /// The buildings, in the order they were added.
    #[must_use]
    pub fn buildings(&self) -> &[Building] {
        &self.buildings
    }

    /// The level new walls are drawn on.
    #[must_use]
    pub fn current(&self) -> Option<&Level> {
        self.current.and_then(|id| self.get(id))
    }

    /// The height a new level in `building` is offered: a storey above the highest level of that
    /// building, or the ground when it has none. `None` is the levels outside any building.
    #[must_use]
    pub fn offered_elevation_in(&self, building: Option<u64>, unit: Unit) -> f64 {
        self.list
            .iter()
            .filter(|l| l.building == building && l.parent.is_none())
            .map(|l| l.elevation)
            .fold(None, |top: Option<f64>, e| {
                Some(top.map_or(e, |t| t.max(e)))
            })
            .map_or(0.0, |top| top + STOREY_MM / unit.millimetres())
    }
    #[must_use]
    /// The height a new level is offered: a storey above the highest, or zero for the first.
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
            cut_height: CUT_HEIGHT_MM / per_mm,
            top_offset: TOP_OFFSET_MM / per_mm,
            bottom_offset: BOTTOM_OFFSET_MM / per_mm,
            id,
            name: name.to_owned(),
            elevation,
            parent: None,
            offset: 0.0,
            building: None,
            locked: false,
            hidden: false,
        });
        levels.current.get_or_insert(id);
        Some(id)
    }

    /// Adds a sub-level of `parent`, `offset` above the parent's elevation, and returns its id. None
    /// when the parent is missing or is itself a sub-level (one step deep only), the name is empty or
    /// taken, or the offset is not a number.
    pub fn add_sub_level(&mut self, parent: u64, name: &str, offset: f64) -> Option<u64> {
        if !offset.is_finite() {
            return None;
        }
        let base = self.state.levels.get(parent)?;
        if base.parent.is_some() {
            return None;
        }
        let elevation = base.elevation + offset;
        let building = base.building;
        let id = self.add_level(name, elevation)?;
        if let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) {
            level.parent = Some(parent);
            level.building = building;
            level.offset = offset;
        }
        Some(id)
    }

    /// Adds a building with a name and a base height, and returns its id. None when the name is empty
    /// or taken, or the base is not a number.
    pub fn add_building(&mut self, name: &str, base: f64) -> Option<u64> {
        let name = name.trim();
        let levels = &mut self.state.levels;
        if name.is_empty() || !base.is_finite() || levels.buildings.iter().any(|b| b.name == name) {
            return None;
        }
        let id = levels.next_building;
        levels.next_building += 1;
        levels.buildings.push(Building {
            id,
            name: name.to_owned(),
            base,
            boundary: None,
        });
        Some(id)
    }

    /// Puts a level into a building, or out of any building (`None`). False when either is missing.
    pub fn put_level_in_building(&mut self, level: u64, building: Option<u64>) -> bool {
        let levels = &mut self.state.levels;
        if building.is_some_and(|b| !levels.buildings.iter().any(|x| x.id == b)) {
            return false;
        }
        match levels.list.iter_mut().find(|l| l.id == level) {
            Some(l) => {
                l.building = building;
                true
            }
            None => false,
        }
    }

    /// Changes a building's base height and moves its levels, and the objects on them, by the same
    /// amount. Sub-levels move with their parents. The caller records the change once, so one undo
    /// takes them back. False when there is no such building or the base is not a number.
    pub fn set_building_base(&mut self, id: u64, base: f64) -> bool {
        if !base.is_finite() {
            return false;
        }
        let Some(building) = self.state.levels.buildings.iter_mut().find(|b| b.id == id) else {
            return false;
        };
        let rise = base - building.base;
        building.base = base;
        // Only the levels that are not sub-levels: a sub-level moves with its parent.
        let roots: Vec<(u64, f64)> = self
            .state
            .levels
            .list
            .iter()
            .filter(|l| l.building == Some(id) && l.parent.is_none())
            .map(|l| (l.id, l.elevation))
            .collect();
        for (level, elevation) in roots {
            self.set_level_elevation(level, elevation + rise);
        }
        true
    }

    /// Sets or clears a building's boundary curve, by object id. False when there is no such
    /// building, or the curve is not an object of the model.
    pub fn set_building_boundary(&mut self, id: u64, curve: Option<u64>) -> bool {
        if curve.is_some_and(|c| !self.state.objects.iter().any(|o| o.id == c)) {
            return false;
        }
        match self.state.levels.buildings.iter_mut().find(|b| b.id == id) {
            Some(b) => {
                b.boundary = curve;
                true
            }
            None => false,
        }
    }

    /// Locks or unlocks a level. False when there is no such level.
    pub fn set_level_locked(&mut self, id: u64, locked: bool) -> bool {
        match self.state.levels.list.iter_mut().find(|l| l.id == id) {
            Some(level) => {
                level.locked = locked;
                true
            }
            None => false,
        }
    }

    /// The plan ring of a building's boundary, sampled along its curve, or `None` when the building
    /// has no boundary or the curve is gone.
    #[must_use]
    pub fn building_ring(&self, building: &Building) -> Option<Vec<[f64; 2]>> {
        let curve_id = building.boundary?;
        let object = self.state.objects.iter().find(|o| o.id == curve_id)?;
        let Shape::Curve(curve) = &object.shape else {
            return None;
        };
        let points = curve.divided(BOUNDARY_SEGMENTS).ok()?;
        Some(points.iter().map(|p| [p[0], p[1]]).collect())
    }

    /// The level a new object at this plan point goes on. Outside every building boundary it is the
    /// current level, as before. Inside a building's boundary it is the current level when that is in
    /// the building, else the building's lowest level, else the current level again. None only when
    /// the model has no levels.
    #[must_use]
    pub fn level_for_plan_point(&self, plan: [f64; 2]) -> Option<&Level> {
        let levels = &self.state.levels;
        let current = levels.current();
        // Where boundaries overlap, the smallest one holds the point.
        let inside = levels
            .buildings()
            .iter()
            .filter_map(|b| {
                let ring = self.building_ring(b)?;
                point_in_ring(&ring, plan).then(|| (ring_area(&ring), b.id))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, building)) = inside else {
            return current;
        };
        match current {
            Some(c) if c.building == Some(building) => Some(c),
            // The building's level nearest in height to the current one: drawing on the third floor
            // of a block stays on a third floor.
            _ => {
                let height = current.map_or(0.0, |c| c.elevation);
                levels
                    .list
                    .iter()
                    .filter(|l| l.building == Some(building))
                    .min_by(|a, b| {
                        (a.elevation - height)
                            .abs()
                            .total_cmp(&(b.elevation - height).abs())
                    })
                    .or(current)
            }
        }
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

    /// The plain objects (not walls, slabs or other OPO objects) on a level.
    #[must_use]
    pub fn plain_on_level(&self, id: u64) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .filter(|o| !matches!(o.shape, Shape::Opo(_)) && o.level.is_some_and(|l| l.id == id))
            .map(|o| o.id)
            .collect()
    }

    /// Moves the level and the walls, slabs and plain objects on it; doors follow at the next refresh.
    /// False when there is no such level or the height is not a number.
    fn set_elevation_only(&mut self, id: u64, elevation: f64) -> bool {
        if !elevation.is_finite() {
            return false;
        }
        let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        let rise = elevation - level.elevation;
        level.elevation = elevation;
        let parent = level.parent;
        if let Some(parent) = parent
            .and_then(|p| self.state.levels.get(p))
            .map(|p| p.elevation)
            && let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id)
        {
            level.offset = elevation - parent;
        }
        self.move_level_objects(id, rise);
        // A level's sub-levels move with it, each keeping its offset (one step deep only).
        let children: Vec<(u64, f64)> = self
            .state
            .levels
            .list
            .iter()
            .filter(|l| l.parent == Some(id))
            .map(|l| (l.id, l.offset))
            .collect();
        for (child, offset) in children {
            let Some(child_level) = self.state.levels.list.iter_mut().find(|l| l.id == child)
            else {
                continue;
            };
            let child_rise = elevation + offset - child_level.elevation;
            child_level.elevation = elevation + offset;
            self.move_level_objects(child, child_rise);
        }
        true
    }

    /// Moves the walls, slabs and plain objects on a level up by `rise`.
    fn move_level_objects(&mut self, id: u64, rise: f64) {
        if !self.state.levels.linked(id) {
            return;
        }
        let mut moved = self.walls_on_level(id);
        moved.extend(self.plain_on_level(id));
        moved.retain(|&object| self.state.levels.moves_with_level(object));
        self.translate(&moved, [0.0, 0.0, rise]);
    }

    /// Deletes a level with no walls, slabs or plain objects on it, and no sub-levels. False when it
    /// has any, or does not exist.
    pub fn remove_level(&mut self, id: u64) -> bool {
        self.remove_level_settling(id).is_some()
    }

    /// Deletes a level as [`Self::remove_level`] does, and returns how many walls that reached it kept
    /// the height they had, as their own: the level they reached is gone, or none is above them now.
    /// None when the level is not deleted.
    pub fn remove_level_settling(&mut self, id: u64) -> Option<usize> {
        let before = self.reaching_walls();
        if !self.remove_level_only(id) {
            return None;
        }
        Some(self.settle_reaching_walls(&before))
    }

    /// Changes a level's height, as [`Self::set_level_elevation_settling`] does, and says nothing
    /// else. False when there is no such level or the height is not a number.
    pub fn set_level_elevation(&mut self, id: u64, elevation: f64) -> bool {
        self.set_level_elevation_settling(id, elevation).is_some()
    }

    /// Changes a level's height as [`Self::set_level_elevation`] does, and returns how many walls that
    /// reached a level above kept the height they had, as their own: the level they reached is gone,
    /// or none is above them now. None when the height is refused.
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
        for level in self.state.levels.all() {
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
                let Some(height) = reach_height_mm(object, above.elevation * unit_mm, unit_mm)
                else {
                    continue;
                };
                found.push((wall, above.id, height));
            }
        }
        found
    }

    /// After a level moved or went: a wall from `before` whose level now has no level above, or whose
    /// level above went, takes the height it had as its own height and stops reaching. Returns how many.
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

    /// Deletes a level with no walls, slabs or plain objects on it. When it was the current one, the
    /// next lower level takes its place, or else the lowest left.
    fn remove_level_only(&mut self, id: u64) -> bool {
        if !self.walls_on_level(id).is_empty() || !self.plain_on_level(id).is_empty() {
            return false;
        }
        // A level with sub-levels is not deleted while they stand on it.
        if self.state.levels.list.iter().any(|l| l.parent == Some(id)) {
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

    /// Shows only this level, as one undo step. False when there is no such level.
    pub fn isolate_level(&mut self, id: u64) -> bool {
        self.state.levels.isolate(id)
    }

    /// Shows every level, as one undo step.
    pub fn show_all_levels(&mut self) {
        self.state.levels.show_all();
    }

    /// An object's height above its level, in the model's unit, whatever it keeps it as: a wall or
    /// slab keeps it in metres in its own values, a plain object in metres in its level. `None` when
    /// it stands on no level or there is no such object.
    #[must_use]
    pub fn level_offset(&self, id: u64) -> Option<f64> {
        let object = self.state.objects.iter().find(|o| o.id == id)?;
        let metres = match &object.shape {
            Shape::Opo(opo) => {
                opo.level?;
                let name = if opo.inputs.contains_key(PATH) {
                    "base_offset"
                } else {
                    "elevation_offset"
                };
                opo.values.get(name).and_then(|v| v.as_f64()).unwrap_or(0.0)
            }
            _ => object.level?.offset,
        };
        Some(metres * 1000.0 / self.state.unit.millimetres())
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

    /// Puts a plain object on a level, keeping its height: its offset is its lowest point above the
    /// level's elevation, and its geometry does not move. `None` takes it off its level. The caller
    /// records the change as one undo step. False when `id` is no plain object, or there is no such
    /// level.
    pub fn put_object_on_level(&mut self, id: u64, level: Option<u64>) -> bool {
        let Some(object) = self.state.objects.iter().find(|o| o.id == id) else {
            return false;
        };
        if matches!(object.shape, Shape::Opo(_)) {
            return false;
        }
        let stood = match level {
            None => None,
            Some(level) => {
                let Some(elevation) = self.state.levels.get(level).map(|l| l.elevation) else {
                    return false;
                };
                let Some((low, _)) = object.shape.bounds() else {
                    return false;
                };
                Some(ObjectLevel {
                    id: level,
                    offset: (low[2] - elevation) * self.state.unit.millimetres() / 1000.0,
                })
            }
        };
        let Some(object) = self.state.objects.iter_mut().find(|o| o.id == id) else {
            return false;
        };
        std::sync::Arc::make_mut(object).level = stood;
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
mod switch_copy_tests;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod tests;

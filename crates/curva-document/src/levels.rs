//! Levels, the named floors of a building (spec `docs/specs/levels.md`, #1258). A level has one
//! number, its height above the model's zero, in the model's unit. They are part of the model:
//! saved with it, and undone with it. A model starts with none.

use crate::object::ObjectLevel;
use crate::opo::{BOUNDARY, OpoObject, PATH};
use crate::{Document, Shape, Unit};
use serde::{Deserialize, Serialize};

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
        for level in &mut self.list {
            level.hidden = level.id != id;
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

    /// The names and elevations that `Document::add_levels` would make, without making them: the
    /// Levels panel shows them before Create. A name already taken takes the next free number, so
    /// `count` names are always made. A pattern without `%<startNumber>%` gets the number after it.
    #[must_use]
    pub fn plan_several(
        &self,
        count: usize,
        pattern: &str,
        first: u32,
        storey: f64,
        up: bool,
        start: f64,
    ) -> Vec<(String, f64)> {
        let mut taken: Vec<String> = self.list.iter().map(|l| l.name.clone()).collect();
        let mut out = Vec::with_capacity(count);
        let mut number = first;
        for i in 0..count {
            let mut name = name_for(pattern, number);
            while taken.iter().any(|t| t == name.trim()) {
                number += 1;
                name = name_for(pattern, number);
            }
            taken.push(name.trim().to_owned());
            number += 1;
            let step = if up { i } else { count - 1 - i };
            out.push((name, start + step as f64 * storey));
        }
        out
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
            locked: false,
        });
        levels.current.get_or_insert(id);
        Some(id)
    }

    /// Adds `count` levels at once: each is `storey` above the one before, in the model's unit,
    /// going up from `start` (the first is the lowest) or down from it (the first is the highest),
    /// as `Levels::plan_several` names them. The cut plane height and offsets are the current
    /// level's, or the starting ones. Each joins `building`. One undo step's worth. Returns the ids.
    pub fn add_levels(
        &mut self,
        count: usize,
        pattern: &str,
        first: u32,
        storey: f64,
        up: bool,
        start: f64,
        building: Option<u64>,
    ) -> Vec<u64> {
        let per_mm = self.state.unit.millimetres();
        let (cut, top, bottom) = self.state.levels.current().map_or(
            (
                CUT_HEIGHT_MM / per_mm,
                TOP_OFFSET_MM / per_mm,
                BOTTOM_OFFSET_MM / per_mm,
            ),
            |l| (l.cut_height, l.top_offset, l.bottom_offset),
        );
        let plan = self
            .state
            .levels
            .plan_several(count, pattern, first, storey, up, start);
        let mut made = Vec::new();
        for (name, elevation) in plan {
            let Some(id) = self.add_level(&name, elevation) else {
                continue;
            };
            if let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) {
                level.cut_height = cut;
                level.top_offset = top;
                level.bottom_offset = bottom;
            }
            self.put_level_in_building(id, building);
            made.push(id);
        }
        made
    }

    /// Sets a level's top and bottom offsets, in the model's unit. False when there is no such level or
    /// a number is not finite.
    pub fn set_level_offsets(&mut self, id: u64, top: f64, bottom: f64) -> bool {
        if !top.is_finite() || !bottom.is_finite() {
            return false;
        }
        let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) else {
            return false;
        };
        level.top_offset = top;
        level.bottom_offset = bottom;
        true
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
        let id = self.add_level(name, elevation)?;
        if let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) {
            level.parent = Some(parent);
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

    /// Saves the hidden and locked flags of every level as a named state. False when the name is
    /// empty or already taken.
    pub fn save_level_state(&mut self, name: &str) -> bool {
        let name = name.trim();
        let levels = &mut self.state.levels;
        if name.is_empty() || levels.states.iter().any(|s| s.name == name) {
            return false;
        }
        let covered = levels
            .list
            .iter()
            .map(|l| (l.id, l.hidden, l.locked))
            .collect();
        levels.states.push(LevelState {
            name: name.to_owned(),
            levels: covered,
        });
        true
    }

    /// Restores a saved state: the flags of the levels it covers. The current level stays shown, as
    /// it cannot be hidden; levels it does not cover keep their flags. The caller records the change
    /// once, so one undo takes it back. False when there is no such state.
    pub fn restore_level_state(&mut self, name: &str) -> bool {
        let levels = &mut self.state.levels;
        let Some(state) = levels.states.iter().find(|s| s.name == name).cloned() else {
            return false;
        };
        for (id, hidden, locked) in state.levels {
            let current = levels.current == Some(id);
            if let Some(level) = levels.list.iter_mut().find(|l| l.id == id) {
                level.hidden = hidden && !current;
                level.locked = locked;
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

    /// Copies a level: the same height, building, parent, offset and flags, named `<name> - Copy 01`
    /// (then 02…, the first free). Its objects are not copied. Returns the copy's id, or `None` when
    /// there is no such level.
    pub fn duplicate_level(&mut self, id: u64) -> Option<u64> {
        let levels = &mut self.state.levels;
        let source = levels.list.iter().find(|l| l.id == id)?.clone();
        let name = copy_name(|n| levels.named(n).is_some(), &source.name);
        let new_id = levels.next;
        levels.next += 1;
        levels.list.push(Level {
            id: new_id,
            name,
            ..source
        });
        Some(new_id)
    }

    /// Copies a building with its levels and sub-levels, in the same heights and settings. The copy
    /// is named `<name> - Copy 01` (then 02…), and shares the boundary curve. Returns the copy's id,
    /// or `None` when there is no such building.
    pub fn duplicate_building(&mut self, id: u64) -> Option<u64> {
        let levels = &mut self.state.levels;
        let source = levels.buildings.iter().find(|b| b.id == id)?.clone();
        let name = copy_name(
            |n| levels.buildings.iter().any(|b| b.name == n),
            &source.name,
        );
        let new_building = levels.next_building;
        levels.next_building += 1;
        levels.buildings.push(Building {
            id: new_building,
            name,
            ..source
        });
        // The levels of the building that are not sub-levels first, so a copied sub-level can name
        // its copied parent.
        let members: Vec<Level> = levels
            .list
            .iter()
            .filter(|l| l.building == Some(id))
            .cloned()
            .collect();
        let mut copies: Vec<(u64, u64)> = Vec::new();
        for level in members.iter().filter(|l| l.parent.is_none()) {
            let new_id = levels.next;
            levels.next += 1;
            copies.push((level.id, new_id));
            levels.list.push(Level {
                cut_height: level.cut_height,
                top_offset: level.top_offset,
                bottom_offset: level.bottom_offset,
                id: new_id,
                building: Some(new_building),
                ..level.clone()
            });
        }
        for level in members.iter().filter(|l| l.parent.is_some()) {
            let parent = level
                .parent
                .and_then(|p| copies.iter().find(|(old, _)| *old == p));
            let new_id = levels.next;
            levels.next += 1;
            levels.list.push(Level {
                cut_height: level.cut_height,
                top_offset: level.top_offset,
                bottom_offset: level.bottom_offset,
                id: new_id,
                building: Some(new_building),
                parent: parent.map(|(_, new)| *new),
                ..level.clone()
            });
        }
        Some(new_building)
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

    /// Changes a level's height and moves the walls, slabs and plain objects on it; doors follow at
    /// the next refresh. False when there is no such level or the height is not a number.
    pub fn set_level_elevation(&mut self, id: u64, elevation: f64) -> bool {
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
        {
            if let Some(level) = self.state.levels.list.iter_mut().find(|l| l.id == id) {
                level.offset = elevation - parent;
            }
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
        let mut moved = self.walls_on_level(id);
        moved.extend(self.plain_on_level(id));
        self.translate(&moved, [0.0, 0.0, rise]);
    }

    /// Deletes a level with no walls, slabs or plain objects on it. When it was the current one, the
    /// next lower level takes its place, or else the lowest left.
    pub fn remove_level(&mut self, id: u64) -> bool {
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
                    offset: low[2] - elevation,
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
    fn a_metre_model_stores_the_starting_offsets_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        let id = doc.add_level("Ground floor", 0.0).unwrap();
        let level = doc.state().levels.get(id).unwrap();
        assert!((level.cut_height - 1.4).abs() < 1e-9);
        assert!((level.top_offset + 0.35).abs() < 1e-9);
        assert!((level.bottom_offset + 0.05).abs() < 1e-9);
        let ids = doc.add_levels(2, "Floor %<startNumber>%", 1, 3.0, true, 3.0, None);
        assert_eq!(doc.state().levels.get(ids[1]).unwrap().elevation, 6.0);
    }

    #[test]
    fn asking_for_five_makes_five_when_a_name_is_taken() {
        let mut doc = Document::default();
        doc.add_level("Level 2", 0.0).unwrap();
        let ids = doc.add_levels(5, "Level %<startNumber>%", 1, 3000.0, true, 0.0, None);
        assert_eq!(ids.len(), 5);
        let names: Vec<String> = ids
            .iter()
            .map(|id| doc.state().levels.get(*id).unwrap().name.clone())
            .collect();
        assert_eq!(
            names,
            ["Level 1", "Level 3", "Level 4", "Level 5", "Level 6"]
        );
    }

    #[test]
    fn several_levels_are_numbered_stacked_and_start_with_the_current_offsets() {
        let mut doc = Document::default();
        let ids = doc.add_levels(3, "Level %<startNumber>%", 1, 3000.0, true, 0.0, None);
        assert_eq!(ids.len(), 3);
        let levels = &doc.state().levels;
        assert_eq!(levels.get(ids[0]).unwrap().name, "Level 1");
        assert_eq!(levels.get(ids[2]).unwrap().elevation, 6000.0);
        assert_eq!(levels.get(ids[1]).unwrap().top_offset, TOP_OFFSET_MM);
        let down = doc.add_levels(
            2,
            "Basement %<startNumber>%",
            1,
            3000.0,
            false,
            -3000.0,
            None,
        );
        let levels = &doc.state().levels;
        assert_eq!(
            levels.get(down[0]).unwrap().elevation,
            0.0,
            "going down, the first is the highest"
        );
        assert_eq!(levels.get(down[1]).unwrap().elevation, -3000.0);
        assert_eq!(levels.get(down[1]).unwrap().name, "Basement 2");
    }

    #[test]
    fn offsets_are_stored_and_a_level_from_before_them_has_the_starting_ones() {
        let mut doc = Document::default();
        let id = doc.add_level("Ground floor", 0.0).unwrap();
        assert!(doc.set_level_offsets(id, -300.0, -25.0));
        let level = doc.state().levels.get(id).unwrap();
        assert_eq!((level.top_offset, level.bottom_offset), (-300.0, -25.0));
        assert!(!doc.set_level_offsets(999, 0.0, 0.0));
    }

    #[test]
    fn a_new_level_in_a_building_is_a_storey_above_that_buildings_top() {
        let mut doc = Document::default();
        let tower = doc.add_building("Tower", 0.0).unwrap();
        doc.add_level("Ground floor", 0.0).unwrap();
        doc.add_level("Roof", 9000.0).unwrap();
        doc.put_level_in_building(doc.state().levels.list[0].id, Some(tower));
        let levels = &doc.state().levels;
        assert_eq!(
            levels.offered_elevation_in(Some(tower), Unit::Millimetres),
            3000.0
        );
        assert_eq!(
            levels.offered_elevation_in(None, Unit::Millimetres),
            12000.0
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

    fn plain_box(doc: &mut Document, z: f64) -> u64 {
        let body = curva_kernel::Body::cuboid([0.0, 0.0, z], [1000.0, 1000.0, 500.0]).unwrap();
        doc.add_body(body)
    }

    fn object_level(doc: &Document, id: u64) -> Option<ObjectLevel> {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.level)
    }

    fn lowest(doc: &Document, id: u64) -> f64 {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.shape.bounds().unwrap().0[2]
    }

    #[test]
    fn a_plain_object_on_a_level_keeps_its_height_above_it() {
        let (mut doc, _, first, _) = house();
        let id = plain_box(&mut doc, 3500.0);
        assert!(doc.put_object_on_level(id, Some(first)));
        assert_eq!(
            object_level(&doc, id),
            Some(ObjectLevel {
                id: first,
                offset: 500.0
            })
        );
        assert!(
            (lowest(&doc, id) - 3500.0).abs() < 1e-9,
            "the object does not move"
        );
        assert!(doc.put_object_on_level(id, None));
        assert_eq!(object_level(&doc, id), None);
        assert!(
            !doc.put_object_on_level(99_999, Some(first)),
            "no such object"
        );
    }

    #[test]
    fn raising_a_level_moves_its_plain_objects_and_undo_brings_them_back() {
        let (mut doc, _, first, _) = house();
        let id = plain_box(&mut doc, 3500.0);
        assert!(doc.put_object_on_level(id, Some(first)));
        let before = doc.state().clone();
        assert!(doc.set_level_elevation(first, 3800.0));
        doc.record_change(before);
        assert!(
            (lowest(&doc, id) - 4300.0).abs() < 1e-9,
            "the object rises with its level"
        );
        assert_eq!(object_level(&doc, id).map(|l| l.offset), Some(500.0));
        assert!(doc.undo());
        assert!(
            (lowest(&doc, id) - 3500.0).abs() < 1e-9,
            "undo puts it back"
        );
        assert_eq!(object_level(&doc, id).map(|l| l.offset), Some(500.0));
    }

    #[test]
    fn a_level_with_a_plain_object_on_it_is_not_deleted() {
        let (mut doc, _, first, _) = house();
        let id = plain_box(&mut doc, 3500.0);
        assert!(doc.put_object_on_level(id, Some(first)));
        assert!(
            !doc.remove_level(first),
            "refused while the object is on it"
        );
        assert!(doc.put_object_on_level(id, None));
        assert!(doc.remove_level(first));
    }

    #[test]
    fn changing_the_unit_with_scaling_keeps_each_level_at_its_real_height() {
        let (mut doc, _, first, _) = house();
        doc.set_unit(Unit::Metres, true);
        let height = doc.state().levels.get(first).map(|l| l.elevation);
        assert_eq!(height, Some(3.0));
    }

    #[test]
    fn a_sub_level_moves_with_its_parent_and_keeps_its_offset() {
        let (mut doc, _, first, _) = house();
        let elevation = doc.state().levels.get(first).unwrap().elevation;
        let sub = doc
            .add_sub_level(first, "Mezzanine", 1000.0)
            .expect("a sub-level");
        assert_eq!(doc.state().levels.get(sub).unwrap().parent, Some(first));
        assert!(doc.set_level_elevation(first, elevation + 500.0));
        let moved = doc.state().levels.get(sub).unwrap();
        assert!(
            (moved.elevation - (elevation + 1500.0)).abs() < 1e-9,
            "it moves with its parent"
        );
        assert!((moved.offset - 1000.0).abs() < 1e-9, "its offset stays");
    }

    #[test]
    fn a_sub_level_of_a_sub_level_is_refused_and_a_parent_with_one_is_not_deleted() {
        let (mut doc, _, first, _) = house();
        let sub = doc
            .add_sub_level(first, "Mezzanine", 1000.0)
            .expect("a sub-level");
        assert!(
            doc.add_sub_level(sub, "Deeper", 500.0).is_none(),
            "one step deep only"
        );
        assert!(
            !doc.remove_level(first),
            "a level with a sub-level is not deleted"
        );
    }

    #[test]
    fn a_level_saved_before_sub_levels_opens_with_no_parent() {
        let old: crate::levels::Level =
            serde_json::from_str(r#"{"id":1,"name":"Ground","elevation":0.0}"#).unwrap();
        assert_eq!(old.parent, None);
        assert_eq!(old.offset, 0.0);
        let text = serde_json::to_string(&old).unwrap();
        assert!(
            !text.contains("parent"),
            "a level with no parent writes no parent key"
        );
    }

    #[test]
    fn changing_a_buildings_base_moves_its_levels_and_objects_in_one_undo_step() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("First", 3000.0).unwrap();
        let block = doc.add_building("Block A", 0.0).expect("a building");
        assert!(doc.put_level_in_building(ground, Some(block)));
        assert!(doc.put_level_in_building(first, Some(block)));
        let obj = plain_box(&mut doc, 3500.0);
        assert!(doc.put_object_on_level(obj, Some(first)));
        let before = doc.state().clone();
        assert!(doc.set_building_base(block, 500.0));
        doc.record_change(before);
        assert_eq!(doc.state().levels.get(ground).unwrap().elevation, 500.0);
        assert_eq!(doc.state().levels.get(first).unwrap().elevation, 3500.0);
        assert!(
            (lowest(&doc, obj) - 4000.0).abs() < 1e-9,
            "the object rises with its level"
        );
        assert!(doc.undo());
        assert_eq!(doc.state().levels.get(ground).unwrap().elevation, 0.0);
        assert!(
            (lowest(&doc, obj) - 3500.0).abs() < 1e-9,
            "undo puts it back"
        );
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
    fn a_level_saved_before_buildings_opens_with_none() {
        let old: crate::levels::Level =
            serde_json::from_str(r#"{"id":1,"name":"Ground","elevation":0.0}"#).unwrap();
        assert_eq!(old.building, None);
        let text = serde_json::to_string(&old).unwrap();
        assert!(
            !text.contains("building"),
            "a level with no building writes no building key"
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

    #[test]
    fn a_sub_level_follows_its_hidden_parent_and_a_plain_object_on_it_is_not_shown() {
        let (mut doc, _, first, _) = house();
        let sub = doc
            .add_sub_level(first, "Mezzanine", 1000.0)
            .expect("a sub-level");
        let id = plain_box(&mut doc, 3500.0);
        assert!(doc.put_object_on_level(id, Some(sub)));
        // The current level is the one with the walls; hide the parent, which is not current.
        let ground = doc.state().levels.current.expect("a current level");
        assert_ne!(ground, first, "the parent is not the current level");
        assert!(doc.set_level_hidden(first, true));
        assert!(
            doc.state().levels.is_hidden(sub),
            "the sub-level follows its parent"
        );
        let object = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the box");
        assert!(
            !doc.state().is_shown(object),
            "a plain object on a hidden level is not shown"
        );
    }

    #[test]
    fn a_saved_level_state_restores_its_flags_in_one_undo_step() {
        let (mut doc, ground, first, roof) = house();
        assert!(doc.save_level_state("Plan view"));
        assert!(doc.isolate_level(roof));
        assert!(doc.state().levels.is_hidden(first));
        let before = doc.state().clone();
        assert!(doc.restore_level_state("Plan view"));
        doc.record_change(before);
        assert!(
            !doc.state().levels.is_hidden(first),
            "the state shows it again"
        );
        assert!(!doc.state().levels.is_hidden(ground));
        assert!(doc.undo());
        assert!(
            doc.state().levels.is_hidden(first),
            "undo takes the restore back"
        );
    }

    #[test]
    fn a_level_added_after_a_state_keeps_its_own_flags_when_it_is_restored() {
        let (mut doc, ground, _, _) = house();
        assert!(doc.save_level_state("Plan view"));
        let later = doc.add_level("Later", 9000.0).expect("a level");
        assert!(doc.set_level_hidden(later, true));
        assert!(doc.restore_level_state("Plan view"));
        assert!(
            doc.state().levels.is_hidden(later),
            "not in the state, so it keeps its flag"
        );
        assert!(!doc.state().levels.is_hidden(ground));
    }

    #[test]
    fn a_state_name_is_unique_and_a_missing_one_changes_nothing() {
        let (mut doc, _, _, _) = house();
        assert!(doc.save_level_state("Plan view"));
        assert!(!doc.save_level_state("Plan view"), "the name is taken");
        assert!(!doc.restore_level_state("Nope"));
        assert_eq!(doc.level_state_names(), vec!["Plan view".to_owned()]);
        assert!(doc.delete_level_state("Plan view"));
        assert!(doc.level_state_names().is_empty());
    }

    #[test]
    fn a_point_in_a_building_boundary_takes_its_level_and_one_outside_takes_the_current() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("First", 3000.0).unwrap();
        let block = doc.add_building("Block A", 0.0).unwrap();
        assert!(doc.put_level_in_building(first, Some(block)));
        let square = vec![
            [0.0, 0.0, 0.0],
            [10000.0, 0.0, 0.0],
            [10000.0, 10000.0, 0.0],
            [0.0, 10000.0, 0.0],
        ];
        let curve = curva_kernel::Curve::polyline(square, true).expect("a closed curve");
        let outline = doc.add_on(curve, None);
        assert!(doc.set_building_boundary(block, Some(outline)));
        assert_eq!(
            doc.level_for_plan_point([5000.0, 5000.0]).map(|l| l.id),
            Some(first),
            "inside the boundary: the building's level, as the current one is not in it"
        );
        assert_eq!(
            doc.level_for_plan_point([20000.0, 0.0]).map(|l| l.id),
            Some(ground),
            "outside every boundary: the current level, as before"
        );
    }

    #[test]
    fn the_nearest_level_in_a_building_is_taken_and_the_smaller_boundary_wins() {
        let mut doc = Document::default();
        let outside = doc.add_level("Outside", 4000.0).unwrap();
        let low = doc.add_level("Low", 0.0).unwrap();
        let high = doc.add_level("High", 9000.0).unwrap();
        let block = doc.add_building("Block", 0.0).unwrap();
        assert!(doc.put_level_in_building(low, Some(block)));
        assert!(doc.put_level_in_building(high, Some(block)));
        let big = [
            [0.0, 0.0, 0.0],
            [10000.0, 0.0, 0.0],
            [10000.0, 10000.0, 0.0],
            [0.0, 10000.0, 0.0],
        ];
        let big_curve = doc.add_on(
            curva_kernel::Curve::polyline(big.to_vec(), true).unwrap(),
            None,
        );
        assert!(doc.set_building_boundary(block, Some(big_curve)));
        assert!(doc.set_current_level(outside));
        assert_eq!(
            doc.level_for_plan_point([5000.0, 5000.0]).map(|l| l.id),
            Some(low),
            "the building's level nearest in height to the current one"
        );
        let small_block = doc.add_building("Tower", 0.0).unwrap();
        let tower = doc.add_level("Tower top", 12000.0).unwrap();
        assert!(doc.put_level_in_building(tower, Some(small_block)));
        let small = [
            [0.0, 0.0, 0.0],
            [2000.0, 0.0, 0.0],
            [2000.0, 2000.0, 0.0],
            [0.0, 2000.0, 0.0],
        ];
        let small_curve = doc.add_on(
            curva_kernel::Curve::polyline(small.to_vec(), true).unwrap(),
            None,
        );
        assert!(doc.set_building_boundary(small_block, Some(small_curve)));
        assert_eq!(
            doc.level_for_plan_point([1000.0, 1000.0]).map(|l| l.id),
            Some(tower),
            "where boundaries overlap, the smaller one holds the point"
        );
    }

    #[test]
    fn a_level_and_a_building_duplicate_with_their_heights_and_settings() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).unwrap();
        let first = doc.add_level("First", 3000.0).unwrap();
        let block = doc.add_building("Block", 0.0).unwrap();
        assert!(doc.put_level_in_building(ground, Some(block)));
        assert!(doc.put_level_in_building(first, Some(block)));
        let sub = doc.add_sub_level(first, "Mezzanine", 1200.0).unwrap();
        let copy = doc.duplicate_level(first).expect("a copy");
        let level = doc.state().levels.get(copy).unwrap();
        assert_eq!(level.name, "First - Copy 01");
        assert_eq!(level.elevation, 3000.0, "it keeps its height");
        assert_eq!(level.building, Some(block));
        let second = doc.duplicate_level(first).expect("a second copy");
        assert_eq!(
            doc.state().levels.get(second).unwrap().name,
            "First - Copy 02"
        );

        let building_copy = doc.duplicate_building(block).expect("a building copy");
        let copied = &doc.state().levels;
        assert_eq!(copied.buildings().len(), 2);
        assert_eq!(copied.buildings()[1].name, "Block - Copy 01");
        let in_copy: Vec<&Level> = copied
            .list
            .iter()
            .filter(|l| l.building == Some(building_copy))
            .collect();
        assert_eq!(in_copy.len(), 3, "ground, first and its sub-level");
        let sub_copy = in_copy
            .iter()
            .find(|l| l.name == "Mezzanine")
            .expect("the copied sub-level");
        let parent_copy = in_copy
            .iter()
            .find(|l| l.name == "First")
            .expect("the copied parent");
        assert_eq!(
            sub_copy.parent,
            Some(parent_copy.id),
            "it names its copied parent"
        );
        assert_ne!(sub, sub_copy.id, "a copy, not the same level");
    }

    #[test]
    fn point_in_ring_follows_the_even_odd_rule_and_a_short_ring_holds_nothing() {
        let square = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        assert!(point_in_ring(&square, [2.0, 2.0]));
        assert!(!point_in_ring(&square, [5.0, 2.0]));
        assert!(!point_in_ring(&[[0.0, 0.0], [1.0, 1.0]], [0.5, 0.5]));
    }
}

/// A level's name from a pattern: `%<startNumber>%` is the number, or the number follows the pattern.
fn name_for(pattern: &str, number: u32) -> String {
    if pattern.contains("%<startNumber>%") {
        pattern.replace("%<startNumber>%", &number.to_string())
    } else {
        format!("{pattern} {number}")
    }
}

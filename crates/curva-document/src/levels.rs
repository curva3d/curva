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

mod document;

#[cfg(test)]
mod switch_copy_tests;
#[cfg(test)]
mod switch_tests;
#[cfg(test)]
mod tests;

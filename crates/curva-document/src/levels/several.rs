//! Several levels at once, and the offsets of a level: the plan of a run of levels (its names and
//! heights, shown before Create makes them), the run itself, and the top and bottom offsets.

use super::{BOTTOM_OFFSET_MM, CUT_HEIGHT_MM, Levels, TOP_OFFSET_MM};
use crate::Document;

impl Levels {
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
}

/// What `Document::add_levels` makes: how many, named how, from which number, at what storey height, going up
/// or down, and from which start elevation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelRun<'a> {
    /// How many levels.
    pub count: usize,
    /// The name pattern, with `%<startNumber>%` where the number goes.
    pub pattern: &'a str,
    /// The number the first name takes.
    pub first: u32,
    /// The storey height, in the model's unit.
    pub storey: f64,
    /// Whether the levels go up from the start, or down from it.
    pub up: bool,
    /// The start elevation, in the model's unit.
    pub start: f64,
}

impl Document {
    /// Adds `count` levels at once: each is `storey` above the one before, in the model's unit,
    /// going up from `start` (the first is the lowest) or down from it (the first is the highest),
    /// as `Levels::plan_several` names them. The cut plane height and offsets are the current
    /// level's, or the starting ones. Each joins `building`. One undo step's worth. Returns the ids.
    pub fn add_levels(&mut self, run: LevelRun<'_>, building: Option<u64>) -> Vec<u64> {
        let LevelRun {
            count,
            pattern,
            first,
            storey,
            up,
            start,
        } = run;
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
        self.follow_levels();
        true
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

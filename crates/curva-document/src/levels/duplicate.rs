//! Copies a level and a building, with their levels and sub-levels, under new names.

use super::{Building, Level, copy_name};
use crate::Document;

impl Document {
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
        if !levels.linked(id) {
            levels.set_linked(new_id, false);
        }
        self.follow_levels();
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
        self.follow_levels();
        Some(new_building)
    }
}

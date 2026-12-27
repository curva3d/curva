//! The level operations on a whole document: adding, moving and removing levels, with their undo.

use super::*;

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
            let storey = self
                .state
                .levels
                .list
                .iter()
                .find(|l| (l.elevation - target).abs() < 1e-6)
                .map(|l| l.id);
            self.put_on_level(copy, storey);
        }
    }

    /// Inserts a level `height` above the level `below`, as one undo step. The new level stands at
    /// `below` plus `height`, and every level above `below` moves up by `height` with what stands on
    /// it. None when `below` is no level, the name is empty or taken, or `height` is not above zero.
    pub fn insert_level_above(&mut self, below: u64, name: &str, height: f64) -> Option<u64> {
        let base = self.state.levels.get(below)?.elevation;
        let name = name.trim();
        if !(height.is_finite() && height > 0.0)
            || name.is_empty()
            || self.state.levels.named(name).is_some()
        {
            return None;
        }
        let mark = self.undo_mark();
        let before = self.state.clone();
        let mut above: Vec<(u64, f64)> = self
            .state
            .levels
            .all()
            .iter()
            .filter(|level| level.elevation > base)
            .map(|level| (level.id, level.elevation))
            .collect();
        // Highest first, so that a level is never moved onto one not yet moved.
        above.sort_by(|a, b| b.1.total_cmp(&a.1));
        for (id, elevation) in above {
            self.set_level_elevation_settling(id, elevation + height);
        }
        let id = self.add_level(name, base + height);
        self.squash_undo(mark, before);
        id
    }

    /// Every object on a level: the walls, slabs, columns, beams and roofs on it, the plain objects on
    /// it, and the doors and windows in those walls.
    #[must_use]
    pub fn level_objects(&self, id: u64) -> Vec<u64> {
        let walls = self.walls_on_level(id);
        let mut found = walls.clone();
        found.extend(self.plain_on_level(id));
        found.extend(
            self.state
                .objects
                .iter()
                .filter(|o| match &o.shape {
                    Shape::Opo(x) => x.host.as_ref().is_some_and(|h| walls.contains(&h.wall)),
                    _ => false,
                })
                .map(|o| o.id),
        );
        found.sort_unstable();
        found.dedup();
        found
    }

    /// What stands on a level, counted by kind: walls, slabs, columns, beams, roofs, doors, windows,
    /// other objects and sub-levels, in that order, with the kinds that have none left out.
    #[must_use]
    pub fn level_contents(&self, id: u64) -> Vec<(&'static str, usize)> {
        const KINDS: [&str; 9] = [
            "wall",
            "slab",
            "column",
            "beam",
            "roof",
            "door",
            "window",
            "object",
            "sub-level",
        ];
        let mut counts = [0_usize; 9];
        for object in self.level_objects(id) {
            let kind = match self.state.objects.iter().find(|o| o.id == object) {
                Some(o) => match &o.shape {
                    Shape::Opo(x) => {
                        if x.opo_type == "IfcWall" {
                            0
                        } else if x.opo_type == "IfcSlab" {
                            1
                        } else if x.opo_type == "IfcColumn" {
                            2
                        } else if x.opo_type == "IfcBeam" {
                            3
                        } else if x.opo_type == "IfcRoof" {
                            4
                        } else if x.opo_type == "door-single-swing" {
                            5
                        } else if x.opo_type == "window-casement" {
                            6
                        } else {
                            7
                        }
                    }
                    _ => 7,
                },
                None => 7,
            };
            counts[kind] += 1;
        }
        counts[8] = self
            .state
            .levels
            .all()
            .iter()
            .filter(|l| l.parent == Some(id))
            .count();
        KINDS
            .iter()
            .zip(counts)
            .filter(|(_, n)| *n > 0)
            .map(|(kind, n)| (*kind, n))
            .collect()
    }

    /// Moves the walls, slabs, columns and plain objects on one level to another, each keeping its
    /// height above its level, as one undo step. None when either is no level or they are the same;
    /// else how many objects moved. Doors and windows move with their walls.
    pub fn move_level_objects(&mut self, from: u64, to: u64) -> Option<usize> {
        if from == to || self.state.levels.get(from).is_none() || self.state.levels.get(to).is_none()
        {
            return None;
        }
        let mark = self.undo_mark();
        let before = self.state.clone();
        let mut moved = 0;
        for id in self.walls_on_level(from) {
            moved += usize::from(self.put_on_level(id, Some(to)));
        }
        for id in self.plain_on_level(from) {
            moved += usize::from(self.put_object_on_level(id, Some(to)));
        }
        self.squash_undo(mark, before);
        Some(moved)
    }

    /// Deletes every object on a level, with the doors and windows in its walls, as one undo step.
    /// None when there is no such level; else how many objects were deleted. The level stays.
    pub fn delete_level_objects(&mut self, id: u64) -> Option<usize> {
        self.state.levels.get(id)?;
        let mark = self.undo_mark();
        let before = self.state.clone();
        let ids = self.level_objects(id);
        self.remove(&ids);
        self.squash_undo(mark, before);
        Some(ids.len())
    }

    /// The objects on other levels that stand where one of `ids` stands in plan: the same kind, with
    /// every point of its inputs within a millimetre of the matching point. Those in `ids` are left out.
    #[must_use]
    pub fn same_objects_on_other_levels(&self, ids: &[u64]) -> Vec<u64> {
        let mut found: Vec<u64> = Vec::new();
        for selected in self.state.objects.iter().filter(|o| ids.contains(&o.id)) {
            let Shape::Opo(a) = &selected.shape else {
                continue;
            };
            let Some(level) = a.level.as_ref().map(|l| l.id) else {
                continue;
            };
            for other in &self.state.objects {
                let Shape::Opo(b) = &other.shape else {
                    continue;
                };
                let elsewhere = b.level.as_ref().is_some_and(|l| l.id != level);
                if elsewhere
                    && !ids.contains(&other.id)
                    && !found.contains(&other.id)
                    && Self::same_plan(a, b, 1.0 / self.state.unit.millimetres())
                {
                    found.push(other.id);
                }
            }
        }
        found
    }

    /// Whether two objects are of one kind, with the same inputs, each point within `tolerance` in plan.
    fn same_plan(a: &crate::opo::OpoObject, b: &crate::opo::OpoObject, tolerance: f64) -> bool {
        a.opo_type == b.opo_type
            && a.inputs.len() == b.inputs.len()
            && a.inputs.iter().zip(&b.inputs).all(|((ka, pa), (kb, pb))| {
                ka == kb
                    && pa.len() == pb.len()
                    && pa.iter().zip(pb).all(|(p, q)| {
                        (p[0] - q[0]).abs() <= tolerance && (p[1] - q[1]).abs() <= tolerance
                    })
            })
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

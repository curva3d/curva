//! Copying a storey: a new level, and a copy of what is on the old one, lifted to it. The copies
//! come with their hosts, details and joints the way any copy does (`copy`).

use crate::{Document, Shape};

/// The height a storey gets when a copy is made above the top one with no storey above the source:
/// 3 m, in the model's unit.
const DEFAULT_STOREY_MM: f64 = 3000.0;

/// What a storey copy would do, worked out without changing anything, so a command can report it
/// before it runs.
#[derive(Clone, Debug, PartialEq)]
pub struct StoreyPlan {
    /// The height of the new level.
    pub elevation: f64,
    /// The OPO objects on the old level that will be copied.
    pub ids: Vec<u64>,
    /// Plain objects, which have no level, that stand between the two heights and so stay where
    /// they are.
    pub left_behind: usize,
}

/// What a storey copy made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoreyCopy {
    /// The new level.
    pub level: u64,
    /// The objects copied onto it.
    pub copied: usize,
}

impl Document {
    /// What copying `level` would do: the new height, the objects that go along, and the plain
    /// objects left behind. `elevation` is the new level's height, or `None` for just above the
    /// highest level (the gap to the next storey above `level`, else 3 m). `kinds` names the OPO
    /// types that go along (all, when empty). `None` when there is no such level, or the new level
    /// would be at the source's own elevation.
    #[must_use]
    pub fn plan_storey(
        &self,
        level: u64,
        elevation: Option<f64>,
        kinds: &[&str],
    ) -> Option<StoreyPlan> {
        let source = self.state.levels.get(level)?;
        let unit_mm = self.state.unit.millimetres();
        let elevation = elevation.unwrap_or_else(|| {
            let top = self
                .state
                .levels
                .list()
                .iter()
                .map(|l| l.elevation)
                .fold(f64::MIN, f64::max);
            let step = self
                .state
                .levels
                .above(level)
                .map_or(DEFAULT_STOREY_MM / unit_mm, |above| {
                    above.elevation - source.elevation
                });
            top + step
        });
        if (elevation - source.elevation).abs() < 1e-9 || !elevation.is_finite() {
            return None;
        }
        let wanted: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo)
                    if self.storey_of(opo) == Some(level)
                        && (kinds.is_empty() || kinds.contains(&opo.opo_type.as_str())) =>
                {
                    Some(object.id)
                }
                _ => None,
            })
            .collect();
        // A door or window goes only with its wall: one whose wall is not copied stays where it is,
        // since a copy would keep pointing at the wall below.
        let ids: Vec<u64> = wanted
            .iter()
            .copied()
            .filter(
                |id| match self.opo_object(*id).and_then(|o| o.host.as_ref()) {
                    Some(host) => wanted.contains(&host.wall),
                    None => true,
                },
            )
            .collect();
        let openings_left = wanted.len() - ids.len();
        let (low, high) = (
            source.elevation.min(elevation),
            source.elevation.max(elevation),
        );
        let left_behind = openings_left
            + self
                .state
                .objects
                .iter()
                .filter(|object| !matches!(object.shape, Shape::Opo(_)))
                .filter(|object| {
                    object
                        .shape
                        .bounds()
                        .is_some_and(|(a, b)| b[2] >= low && a[2] <= high)
                })
                .count();
        Some(StoreyPlan {
            elevation,
            ids,
            left_behind,
        })
    }

    /// The level an OPO object is on: its own, or for a door or window, its wall's, since a door
    /// is made with no level of its own and stands on its wall.
    fn storey_of(&self, opo: &crate::opo::OpoObject) -> Option<u64> {
        opo.level.map(|l| l.id).or_else(|| {
            let wall = self.opo_object(opo.host.as_ref()?.wall)?;
            wall.level.map(|l| l.id)
        })
    }

    /// Copies a storey as [`Self::plan_storey`] plans it, and records it as one undo step. The new
    /// level is named `Level N`, for the first N that no level has, as the Levels panel names one.
    pub fn copy_storey(
        &mut self,
        level: u64,
        elevation: Option<f64>,
        kinds: &[&str],
    ) -> Option<StoreyCopy> {
        let before = self.state.clone();
        let made = self.make_storey(level, elevation, kinds)?;
        self.record_change(before);
        Some(made)
    }

    /// As [`Self::copy_storey`], without recording an undo step, for a command whose run is
    /// already one step.
    pub fn make_storey(
        &mut self,
        level: u64,
        elevation: Option<f64>,
        kinds: &[&str],
    ) -> Option<StoreyCopy> {
        let plan = self.plan_storey(level, elevation, kinds)?;
        let source_elevation = self.state.levels.get(level)?.elevation;
        let name = {
            let levels = &self.state.levels;
            let mut n = levels.list().len() + 1;
            while levels.named(&format!("Level {n}")).is_some() {
                n += 1;
            }
            format!("Level {n}")
        };
        let new_level = self.state.levels.add(&name, plan.elevation)?;
        if !plan.ids.is_empty() {
            // The copies are moved up first, so putting them on the new level keeps their height.
            let copies = self.copy(&plan.ids, [0.0, 0.0, plan.elevation - source_elevation]);
            for copy in copies {
                self.put_on_level(copy, Some(new_level));
            }
        }
        Some(StoreyCopy {
            level: new_level,
            copied: plan.ids.len(),
        })
    }
}

#[cfg(test)]
mod storey_tests {
    use crate::Document;
    use crate::opo::{OpoObject, PATH};

    /// A column's OPO type, for the copy test.
    const COLUMN_TYPE: &str = "structure-column";

    fn beam_on(doc: &mut Document, level: u64) -> u64 {
        let beam = doc.add_opo(
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(beam, Some(level)));
        beam
    }

    fn on_level(doc: &Document, level: u64) -> Vec<u64> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id).map(|opo| (o.id, opo)))
            .filter(|(_, opo)| opo.level.is_some_and(|l| l.id == level))
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn a_copied_storey_has_its_members_on_the_new_level_and_the_old_ones_stay() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let beam = beam_on(&mut doc, ground);
        let made = doc
            .copy_storey(ground, Some(3000.0), &[])
            .expect("a new storey");
        assert_eq!(
            doc.state().levels.get(made.level).expect("the level").name,
            "Level 2"
        );
        assert_eq!(made.copied, 1);
        let copies = on_level(&doc, made.level);
        assert_eq!(copies.len(), 1, "one beam copied up");
        let copy = doc.opo_object(copies[0]).expect("the copy");
        assert_eq!(copy.inputs[PATH][0][2], 3000.0);
        assert_eq!(
            doc.opo_object(beam).expect("the original").inputs[PATH][0][2],
            0.0
        );
    }

    #[test]
    fn only_the_kinds_asked_for_are_copied() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        beam_on(&mut doc, ground);
        let column = doc.add_opo(
            OpoObject::new(COLUMN_TYPE)
                .with_input(PATH, vec![[2000.0, 1000.0, 0.0], [2000.0, 1000.0, 2700.0]]),
        );
        assert!(doc.put_on_level(column, Some(ground)));
        let made = doc
            .copy_storey(ground, Some(3000.0), &[COLUMN_TYPE])
            .expect("a new storey");
        assert_eq!(made.copied, 1, "only the column went along");
        assert_eq!(on_level(&doc, made.level).len(), 1);
    }

    #[test]
    fn a_storey_above_the_top_one_takes_the_height_of_the_gap_and_is_one_undo_step() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        doc.add_level("First", 3000.0).expect("a level");
        beam_on(&mut doc, ground);
        let levels_before = doc.state().levels.list().len();
        let made = doc.copy_storey(ground, None, &[]).expect("a new storey");
        // Ground's gap to the next storey is 3000; the top is First at 3000, so the new one is at 6000.
        assert_eq!(
            doc.state()
                .levels
                .get(made.level)
                .expect("the level")
                .elevation,
            6000.0
        );
        doc.undo();
        assert_eq!(
            doc.state().levels.list().len(),
            levels_before,
            "one undo removes the copy"
        );
    }

    #[test]
    fn plain_objects_between_the_two_heights_are_counted_and_stay() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::circle([0.0, 0.0, 1500.0], 500.0).expect("a circle"),
        ));
        doc.add_shape(crate::Shape::Curve(
            curva_kernel::Curve::circle([0.0, 0.0, 5000.0], 500.0).expect("a circle"),
        ));
        let plan = doc.plan_storey(ground, Some(3000.0), &[]).expect("a plan");
        assert_eq!(
            plan.left_behind, 1,
            "the circle at 1.5 m is between 0 and 3 m; the one at 5 m is not"
        );
        assert!(plan.ids.is_empty());
    }

    #[test]
    fn a_door_whose_wall_is_not_copied_stays_and_is_counted() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let wall = doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(wall, Some(ground)));
        let door = doc.add_opo(
            OpoObject::new("door-single-swing")
                .with_input(PATH, vec![[1000.0, 0.0, 0.0], [1900.0, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(door, Some(ground)));
        let host: crate::opo::Host =
            serde_json::from_value(serde_json::json!({ "wall": wall, "distance": 1000.0 }))
                .expect("a host");
        doc.edit_opo(door, |o| o.host = Some(host));
        let plan = doc
            .plan_storey(ground, Some(3000.0), &["door-single-swing"])
            .expect("a plan");
        assert!(plan.ids.is_empty(), "the door goes only with its wall");
        assert_eq!(plan.left_behind, 1, "and is counted as left behind");
    }

    #[test]
    fn a_door_goes_up_with_its_wall_though_it_has_no_level_of_its_own() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let wall = doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(wall, Some(ground)));
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        let host: crate::opo::Host =
            serde_json::from_value(serde_json::json!({ "wall": wall, "distance": 1000.0 }))
                .expect("a host");
        doc.edit_opo(door, |o| o.host = Some(host));
        let made = doc
            .copy_storey(ground, Some(3000.0), &[])
            .expect("a new storey");
        assert_eq!(made.copied, 2, "the wall and its door");
        let copy_of_door = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id).map(|opo| (o.id, opo)))
            .find(|(_, opo)| {
                opo.opo_type == "door-single-swing"
                    && opo.host.as_ref().is_some_and(|h| h.wall != wall)
            })
            .expect("the door copy");
        let host_copy = copy_of_door.1.host.as_ref().expect("a host").wall;
        assert_eq!(
            doc.opo_object(host_copy)
                .expect("the wall copy")
                .level
                .map(|l| l.id),
            Some(made.level)
        );
    }

    #[test]
    fn a_copy_at_the_same_height_is_refused() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        assert!(doc.plan_storey(ground, Some(0.0), &[]).is_none());
    }
}

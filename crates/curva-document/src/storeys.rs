//! Copying a storey: a new level, and a copy of what is on the old one, lifted to it. The copies
//! come with their hosts, details and joints the way any copy does (`copy`), and the whole copy is
//! one undo step.

use crate::{Document, Shape};

/// The height a storey gets when a copy is made above the top one with no storey above the source:
/// 3 m, in the model's unit.
const DEFAULT_STOREY_MM: f64 = 3000.0;

impl Document {
    /// Copies a storey. A new level is made at `elevation`, or just above the highest level when
    /// `elevation` is `None` (the gap to the next storey above `level`, else 3 m). Each object on
    /// `level` whose type is in `kinds` (all, when `kinds` is empty) is copied onto the new level,
    /// its copies made by `copy`. The new level is named `<name> - Copy 01` (then 02…, the first
    /// free). Returns the new level's id, or `None` when there is no such level, or the new level
    /// would be at the source's own elevation. One undo step.
    pub fn copy_storey(
        &mut self,
        level: u64,
        elevation: Option<f64>,
        kinds: &[&str],
    ) -> Option<u64> {
        let source = self.state.levels.get(level)?.clone();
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
        let rise = elevation - source.elevation;
        if rise.abs() < 1e-9 {
            return None;
        }
        let ids: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo)
                    if opo.level.is_some_and(|l| l.id == level)
                        && (kinds.is_empty() || kinds.contains(&opo.opo_type.as_str())) =>
                {
                    Some(object.id)
                }
                _ => None,
            })
            .collect();
        let before = self.state.clone();
        let name = (1..)
            .map(|n| format!("{} - Copy {n:02}", source.name))
            .find(|name| self.state.levels.named(name).is_none())?;
        let new_level = self.state.levels.add(&name, elevation)?;
        if !ids.is_empty() {
            self.copy(&ids, [0.0, 0.0, rise]);
        }
        self.record_change(before);
        Some(new_level)
    }
}

#[cfg(test)]
mod storey_tests {
    use crate::Document;
    use crate::opo::{COLUMN_TYPE, OpoObject, PATH};

    fn beam_on(doc: &mut Document, level: u64) -> u64 {
        let beam = doc.add_opo(
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        assert!(doc.put_on_level(beam, Some(level)));
        beam
    }

    #[test]
    fn a_copied_storey_has_its_members_on_the_new_level_and_the_old_ones_stay() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        let beam = beam_on(&mut doc, ground);
        let new = doc.copy_storey(ground, Some(3000.0), &[]).expect("a new storey");
        assert_eq!(doc.state().levels.get(new).expect("the level").name, "Ground - Copy 01");
        let copies: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.id != beam)
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.level.is_some_and(|l| l.id == new))
            .collect();
        assert_eq!(copies.len(), 1, "one beam copied up");
        assert_eq!(copies[0].inputs[PATH][0][2], 3000.0);
        assert_eq!(doc.opo_object(beam).expect("the original").inputs[PATH][0][2], 0.0);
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
        let new = doc.copy_storey(ground, Some(3000.0), &[COLUMN_TYPE]).expect("a new storey");
        let on_new = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .filter(|o| o.level.is_some_and(|l| l.id == new))
            .count();
        assert_eq!(on_new, 1, "only the column went along");
    }

    #[test]
    fn a_storey_above_the_top_one_takes_the_height_of_the_gap_and_is_one_undo_step() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("a level");
        doc.add_level("First", 3000.0).expect("a level");
        beam_on(&mut doc, ground);
        let levels_before = doc.state().levels.list().len();
        let new = doc.copy_storey(ground, None, &[]).expect("a new storey");
        // Ground's gap to the next storey is 3000; the top is First at 3000, so the new one is at 6000.
        assert_eq!(doc.state().levels.get(new).expect("the level").elevation, 6000.0);
        doc.undo();
        assert_eq!(doc.state().levels.list().len(), levels_before, "one undo removes the copy");
    }
}

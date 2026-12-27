//! A stair's rise follows its levels (item six of `check/stair-edit`): a stair on a level rises to the level above it, so
//! when a level's height changes, the rises of the stairs on it change with it. A stair whose rise was typed keeps it, and
//! the change says how many did. A stair on the top level keeps its rise.

use crate::Document;

/// The key of a stair's rise mode, and of its rise in metres, as the stair's own values have them.
const RISE_MODE: &str = "rise_mode";
const RISE_VALUE: &str = "rise_value";
/// The key that says a stair's rise was typed, so a level change leaves it.
const RISE_TYPED: &str = "rise_typed";

/// What a change of levels did to the stairs: how many rises followed, and how many were typed and kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RiseReport {
    /// The stairs whose rise now runs to the level above.
    pub followed: usize,
    /// The stairs whose rise was typed, which keep it.
    pub kept: usize,
}

impl Document {
    /// Sets the rise of each stair that follows its levels to the height from its level up to the level above it, in
    /// metres. A stair with a typed rise, with no level above it, or with no level, keeps its rise.
    pub fn refresh_stair_rises(&mut self) -> RiseReport {
        let unit_mm = self.state.unit.millimetres();
        let mut rises: Vec<(u64, f64)> = Vec::new();
        let mut report = RiseReport::default();
        for object in &self.state.objects {
            let Some(stair) = self.opo_object(object.id) else {
                continue;
            };
            if !stair.opo_type.starts_with("stair-") {
                continue;
            }
            let Some(on) = stair.level.as_ref() else {
                continue;
            };
            let (Some(here), Some(above)) = (self.state.levels.get(on.id), self.state.levels.above(on.id))
            else {
                continue;
            };
            if stair.values.get(RISE_TYPED).and_then(|v| v.as_bool()) == Some(true) {
                report.kept += 1;
                continue;
            }
            let metres = (above.elevation - here.elevation) * unit_mm / 1000.0;
            rises.push((object.id, metres));
        }
        report.followed = rises.len();
        for &(id, metres) in &rises {
            self.edit_opo(id, |stair| {
                stair.values.insert(RISE_MODE.to_owned(), "value".into());
                stair.values.insert(RISE_VALUE.to_owned(), metres.into());
            });
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Unit;
    use crate::levels::OnLevel;
    use crate::opo::OpoObject;

    /// A stair on the lower of two levels, with the upper level at `upper` (in the model's unit).
    fn stair_between(unit: Unit, upper: f64) -> (Document, u64, u64) {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        let lower = doc.state.levels.add_level("Ground", 0.0).expect("a level");
        let above = doc.state.levels.add_level("First", upper).expect("a level");
        let mut stair = OpoObject::new("stair-straight");
        stair.level = Some(OnLevel {
            id: lower,
            reaches_above: false,
        });
        stair.values.insert(RISE_VALUE.to_owned(), 3.0.into());
        let id = doc.add_opo(stair);
        (doc, id, above)
    }

    fn rise(doc: &Document, id: u64) -> Option<f64> {
        doc.opo_object(id)
            .and_then(|o| o.values.get(RISE_VALUE))
            .and_then(|v| v.as_f64())
    }

    #[test]
    fn a_stairs_rise_follows_the_level_above_it_in_millimetres() {
        let (mut doc, id, above) = stair_between(Unit::Millimetres, 3000.0);
        assert!(doc.set_level_elevation(above, 3500.0));
        assert_eq!(rise(&doc, id), Some(3.5));
    }

    #[test]
    fn a_stairs_rise_follows_the_level_above_it_in_metres() {
        let (mut doc, id, above) = stair_between(Unit::Metres, 3.0);
        assert!(doc.set_level_elevation(above, 3.5));
        assert_eq!(rise(&doc, id), Some(3.5));
    }

    #[test]
    fn a_typed_rise_stays_and_the_change_says_how_many_kept_it() {
        let (mut doc, id, above) = stair_between(Unit::Millimetres, 3000.0);
        doc.edit_opo(id, |stair| {
            stair.values.insert(RISE_TYPED.to_owned(), true.into());
        });
        let kept = doc.set_level_elevation_counted(above, 3500.0);
        assert_eq!(kept, Some(1));
        assert_eq!(rise(&doc, id), Some(3.0));
    }

    #[test]
    fn a_stair_on_the_top_level_keeps_its_rise() {
        let mut doc = Document::default();
        let top = doc.state.levels.add_level("Roof", 9000.0).expect("a level");
        let mut stair = OpoObject::new("stair-straight");
        stair.level = Some(OnLevel {
            id: top,
            reaches_above: false,
        });
        stair.values.insert(RISE_VALUE.to_owned(), 3.0.into());
        let id = doc.add_opo(stair);
        assert_eq!(doc.refresh_stair_rises(), RiseReport::default());
        assert_eq!(rise(&doc, id), Some(3.0));
    }
}

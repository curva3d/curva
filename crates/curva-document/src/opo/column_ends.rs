//! Column ends: a column's extension at its top or bottom, as a length in the model's unit kept on
//! the column, and taken off again. Part of OPO's objects, so it sees their private parts.

use super::*;

/// Which end of a column is lengthened: its top, the end of its path, or its bottom, the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColumnEnd {
    /// The column's top end.
    Top,
    /// The column's bottom end.
    Bottom,
}

impl ColumnEnd {
    /// The value the extension is kept under; the member's ends follow the same values.
    fn key(self) -> &'static str {
        match self {
            ColumnEnd::Top => "end_extension",
            ColumnEnd::Bottom => "start_extension",
        }
    }
}

impl Document {
    /// Lengthens a column at its top or bottom by `metres`, or takes the extension away when it is
    /// 0. Returns false, and changes nothing, for an object that is not a column or a length that is
    /// negative or not a number.
    pub fn extend_column(&mut self, id: u64, end: ColumnEnd, metres: f64) -> bool {
        let is_column = self
            .opo_object(id)
            .is_some_and(|o| o.opo_type == COLUMN_TYPE);
        if !is_column || !metres.is_finite() || metres < 0.0 {
            return false;
        }
        self.edit_opo(id, |opo| {
            if metres == 0.0 {
                opo.values.remove(end.key());
            } else {
                opo.values
                    .insert(end.key().into(), serde_json::json!(metres));
            }
        });
        true
    }

    /// Takes the extension off both ends of every column, in one undo step. Returns how many
    /// columns had one.
    pub fn unextend_all(&mut self) -> usize {
        let ids: Vec<u64> = self
            .state()
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo)
                    if opo.opo_type == COLUMN_TYPE
                        && (opo.values.contains_key("start_extension")
                            || opo.values.contains_key("end_extension")) =>
                {
                    Some(object.id)
                }
                _ => None,
            })
            .collect();
        let before = self.state.clone();
        for id in &ids {
            if let Some(mut object) = self.opo_object(*id).cloned() {
                object.values.remove("start_extension");
                object.values.remove("end_extension");
                self.replace_shape(*id, Shape::Opo(object));
            }
        }
        self.refresh_history();
        if self.state != before {
            self.record_change(before);
        }
        ids.len()
    }
}

#[cfg(test)]
mod column_extend_tests {
    use super::*;

    fn column_and_beam(doc: &mut Document) -> (u64, u64) {
        let column =
            OpoObject::new(COLUMN_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        let beam = OpoObject::new("IfcBeam")
            .with_input(PATH, vec![[0.0, 0.0, 3000.0], [4000.0, 0.0, 3000.0]]);
        (doc.add_opo(column), doc.add_opo(beam))
    }

    #[test]
    fn a_column_extends_at_its_top_and_its_bottom_and_a_beam_does_not() {
        let mut doc = Document::default();
        let (column, beam) = column_and_beam(&mut doc);
        assert!(doc.extend_column(column, ColumnEnd::Top, 0.5));
        assert!(doc.extend_column(column, ColumnEnd::Bottom, 0.2));
        let values = &doc.opo_object(column).expect("the column").values;
        assert_eq!(
            values.get("end_extension").and_then(|v| v.as_f64()),
            Some(0.5)
        );
        assert_eq!(
            values.get("start_extension").and_then(|v| v.as_f64()),
            Some(0.2)
        );
        assert!(
            !doc.extend_column(beam, ColumnEnd::Top, 0.5),
            "a beam is not a column"
        );
        assert!(
            !doc.extend_column(column, ColumnEnd::Top, -1.0),
            "a negative length is refused"
        );
    }

    #[test]
    fn a_zero_extension_takes_the_end_away() {
        let mut doc = Document::default();
        let (column, _) = column_and_beam(&mut doc);
        assert!(doc.extend_column(column, ColumnEnd::Top, 0.5));
        assert!(doc.extend_column(column, ColumnEnd::Top, 0.0));
        assert!(
            !doc.opo_object(column)
                .expect("the column")
                .values
                .contains_key("end_extension")
        );
    }

    #[test]
    fn unextend_all_takes_every_column_extension_off_in_one_undo_step() {
        let mut doc = Document::default();
        let (column, beam) = column_and_beam(&mut doc);
        assert!(doc.extend_column(column, ColumnEnd::Top, 0.5));
        assert!(doc.extend_column(column, ColumnEnd::Bottom, 0.2));
        assert_eq!(doc.unextend_all(), 1);
        let values = &doc.opo_object(column).expect("the column").values;
        assert!(!values.contains_key("end_extension") && !values.contains_key("start_extension"));
        assert!(doc.opo_object(beam).is_some());
        assert!(doc.undo(), "one undo brings the extensions back");
        let values = &doc.opo_object(column).expect("the column").values;
        assert_eq!(
            values.get("end_extension").and_then(|v| v.as_f64()),
            Some(0.5)
        );
        assert_eq!(
            values.get("start_extension").and_then(|v| v.as_f64()),
            Some(0.2)
        );
    }
}

/// The column with its extension at one end set to `metres` (0 takes it away). None, changing
/// nothing, for an object that is not a column or a length that is negative or not a number.
#[must_use]
pub fn with_column_extension(opo: &OpoObject, end: ColumnEnd, metres: f64) -> Option<OpoObject> {
    if opo.opo_type != COLUMN_TYPE || !metres.is_finite() || metres < 0.0 {
        return None;
    }
    let mut changed = opo.clone();
    if metres == 0.0 {
        changed.values.remove(end.key());
    } else {
        changed
            .values
            .insert(end.key().into(), serde_json::json!(metres));
    }
    Some(changed)
}

/// The column with both its extensions taken away. None for an object that is not a column, or a
/// column with neither.
#[must_use]
pub fn without_column_extensions(opo: &OpoObject) -> Option<OpoObject> {
    if opo.opo_type != COLUMN_TYPE
        || !(opo.values.contains_key("start_extension") || opo.values.contains_key("end_extension"))
    {
        return None;
    }
    let mut changed = opo.clone();
    changed.values.remove("start_extension");
    changed.values.remove("end_extension");
    Some(changed)
}

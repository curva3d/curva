//! `RenumberMarks`: numbers every column and beam by its kind, profile, size and true length. Equal
//! members share a mark (`C1`, `C2` for columns, `B1` for beams). It is the only thing that changes
//! marks, and it changes them as one undo step. Marks typed by hand are replaced only by running it.

use crate::{Answer, Command, Message, Step};
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE};
use curva_document::Document;
use curva_document::opo::PATH;
use curva_document::quantities::marks::number_marks;
use curva_document::quantities::members::path_length_units;

/// `RenumberMarks`: every member of the document, numbered.
#[derive(Default)]
pub struct RenumberMarks;

/// Each column's and beam's id, its kind letter and its key (profile, width, depth and length in
/// millimetres), in object order.
fn members_of(doc: &Document) -> Vec<(u64, char, String)> {
    let unit = doc.state().unit.millimetres();
    doc.state()
        .objects
        .iter()
        .filter_map(|object| {
            let opo = doc.opo_object(object.id)?;
            let kind = match opo.opo_type.as_str() {
                COLUMN_TYPE => 'C',
                BEAM_TYPE => 'B',
                _ => return None,
            };
            let path = opo.inputs.get(PATH)?;
            let length = path_length_units(path) * unit;
            // Sizes are kept in metres.
            let values = curva_architecture::style::effective_values(doc, opo);
            let size = |name: &str| values.get(name).and_then(|v| v.as_f64()).unwrap_or(0.0);
            let profile = values
                .get("profile_kind")
                .and_then(|v| v.as_str())
                .unwrap_or("rectangle");
            let key = format!(
                "{profile}|{:.0}|{:.0}|{:.0}",
                size("width") * 1000.0,
                size("depth") * 1000.0,
                length
            );
            Some((object.id, kind, key))
        })
        .collect()
}

impl Command for RenumberMarks {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let members = members_of(doc);
        let keys: Vec<(char, String)> = members
            .iter()
            .map(|(_, kind, key)| (*kind, key.clone()))
            .collect();
        let marks = number_marks(&keys);
        let pairs: Vec<(u64, String)> = members
            .iter()
            .zip(marks)
            .map(|((id, _, _), mark)| (*id, mark))
            .collect();
        doc.set_marks(&pairs);
        Step::Done(Some(Message::with(
            "done.renumber",
            vec![pairs.len().to_string()],
        )))
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    fn mark_of(doc: &Document, id: u64) -> String {
        doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.user_text.get("Mark").cloned())
            .unwrap_or_default()
    }

    #[test]
    fn equal_columns_share_a_mark_and_a_wider_one_gets_the_next() {
        let mut doc = Document::default();
        run(&mut doc, &["column", "0,0"]);
        run(&mut doc, &["column", "3000,0"]);
        run(&mut doc, &["column", "width", "600", "6000,0"]);
        run(&mut doc, &["renumbermarks"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert_eq!(mark_of(&doc, ids[0]), "C1");
        assert_eq!(mark_of(&doc, ids[1]), "C1");
        assert_eq!(mark_of(&doc, ids[2]), "C2");
    }
}

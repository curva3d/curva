//! `DetailReference`: the mark on a sheet that says where an enlarged detail is. Pick the detail
//! it points to, then the point where the mark's centre goes. The mark is a point whose user text
//! holds the detail's frame; its circle, number and sheet are drawn from the document each time,
//! so it follows the detail (see `curva_document::detail_reference`).

use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef, Value};
use curva_document::Document;
use curva_document::Shape;
use curva_document::detail_reference::TARGET_KEY;
use curva_kernel::{Curve, Point};

/// The recipe.
#[derive(Default)]
pub struct DetailReference;

impl Recipe for DetailReference {
    const NAME: &'static str = "detailreference";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[crate::recipe::OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.detailref.detail").one(),
            StepDef::point("prompt.detailref.place"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(Value::Objects(ids)), Some(Value::Point(at))) =
            (cx.values.first(), cx.values.get(1))
        else {
            return Ok(Made::default());
        };
        let frame = ids.first().copied().unwrap_or_default();
        Ok(reference_made(cx.doc, frame, *at))
    }
}

/// The reference made for a detail with this frame, placed at `at`, or nothing when no detail on
/// a sheet has that frame.
#[must_use]
pub fn reference_made(doc: &Document, frame: u64, at: Point) -> Made {
    if doc.detail_of(frame).is_none() {
        return Made::default();
    }
    Made {
        add: vec![Shape::Curve(Curve::Point { at })],
        edits: vec![crate::recipe::Edit::UserTextNew(
            TARGET_KEY.to_owned(),
            frame.to_string(),
        )],
        message: Some(Message::new("done.detailref")),
        ..Made::default()
    }
}

#[cfg(test)]
mod tests {
    use super::reference_made;
    use crate::recipe::{Edit, Made};
    use curva_document::Document;
    use curva_document::detail_reference::{TARGET_KEY, reference_of};
    use curva_document::layouts::{Detail, paper_size};

    fn detail(frame: u64) -> Detail {
        Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(1.0 / 20.0),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }
    }

    #[test]
    fn a_placed_mark_points_at_its_detail_and_reads_its_number() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("A-101".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(sheet, detail(7));
        let made: Made = reference_made(&doc, 7, [10.0, 20.0, 0.0]);
        assert_eq!(made.add.len(), 1, "one mark");
        assert!(made.edits.iter().any(|e| matches!(
            e,
            Edit::UserTextNew(key, value) if key == TARGET_KEY && value == "7"
        )));
        let number = reference_of(doc.state(), 7);
        assert_eq!(number.number, "1");
        assert_eq!(number.sheet, "A-101");
    }

    #[test]
    fn a_detail_that_is_not_on_a_sheet_makes_nothing() {
        let doc = Document::default();
        assert!(reference_made(&doc, 99, [0.0; 3]).add.is_empty());
    }
}

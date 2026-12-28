//! `MoveDetail`: moves picked details to another sheet, with their views and scales; the model
//! is not changed (spec `layouts-and-views-panels.md` §3).

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// Where the command is.
#[derive(Default)]
enum Stage {
    /// The details to move.
    #[default]
    Which,
    /// The sheet they go to, for these frames.
    Where(Vec<u64>),
}

/// The running command.
#[derive(Default)]
pub struct MoveDetail {
    stage: Stage,
}

/// The sheet a typed number or name stands for, with the text the done line shows for it.
fn sheet_named(doc: &Document, text: &str) -> Option<(u64, String)> {
    doc.layouts()
        .iter()
        .find(|l| {
            l.number().is_some_and(|n| n.eq_ignore_ascii_case(text))
                || l.name.eq_ignore_ascii_case(text)
        })
        .map(|l| {
            (
                l.id,
                l.number().map_or_else(|| l.name.clone(), str::to_owned),
            )
        })
}

impl Command for MoveDetail {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (std::mem::take(&mut self.stage), answer) {
            (Stage::Which, None) => {
                Step::Ask(Request::new("prompt.movedetail.which", Kind::Objects))
            }
            (Stage::Which, Some(Answer::Objects(ids))) => {
                let frames: Vec<u64> = ids
                    .into_iter()
                    .filter(|id| doc.detail_of(*id).is_some())
                    .collect();
                if frames.is_empty() {
                    return Step::Failed(Message::new("error.detail_none_picked"));
                }
                self.stage = Stage::Where(frames);
                Step::Ask(Request::new("prompt.movedetail.sheet", Kind::Path))
            }
            (Stage::Where(frames), Some(Answer::Path(text))) => {
                let text = text.trim().to_owned();
                let Some((to, label)) = sheet_named(doc, &text) else {
                    self.stage = Stage::Where(frames);
                    return Step::Failed(Message::with("error.movedetail_no_sheet", vec![text]));
                };
                let moved = frames
                    .iter()
                    .filter(|frame| doc.move_detail(**frame, to))
                    .count();
                if moved == 0 {
                    return Step::Failed(Message::new("error.movedetail_same_sheet"));
                }
                Step::Done(Some(Message::with("done.movedetail", vec![label])))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::layouts::PAPER_SIZES;
    use curva_document::{Document, layout_folders};
    use curva_kernel::Curve;

    #[test]
    fn a_detail_moves_to_the_sheet_typed_and_keeps_its_scale() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [10_000.0, 0.0, 0.0]).unwrap());
        run(&mut doc, &["Layout", "", "0"]);
        let source = doc.space().unwrap();
        run(&mut doc, &["Detail", "20,20", "220,170"]);
        let frame = doc.layout(source).unwrap().details[0].frame;
        let scale = doc.layout(source).unwrap().details[0].scale;
        let target = doc.add_layout("Section".to_owned(), PAPER_SIZES[1], true);
        assert!(doc.set_layout_text(target, layout_folders::NUMBER, "A-102"));
        doc.set_space(Some(source));
        doc.select(&[frame]);
        run(&mut doc, &["MoveDetail", "", "A-102"]);
        assert!(doc.details_on(source).is_empty());
        assert_eq!(doc.detail_of(frame).map(|(layout, _)| layout), Some(target));
        assert_eq!(doc.detail_of(frame).unwrap().1.scale, scale);
        let object = doc.state().objects.iter().find(|o| o.id == frame).unwrap();
        assert_eq!(object.space, Some(target));
    }
}

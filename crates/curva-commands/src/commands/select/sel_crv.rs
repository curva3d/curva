//! `SelCrv`: adds every curve that can be selected to the selection, as Rhino does; points and
//! clipping planes are kinds of their own there.

use super::support::{add_to_selection, clipping_frames, selectable_where};
use crate::{Answer, Command, Step};
use curva_document::Document;
use curva_kernel::Curve;

/// The running command.
#[derive(Default)]
pub struct SelCrv;

impl Command for SelCrv {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let frames = clipping_frames(doc);
        let found = selectable_where(doc, |object| {
            !frames.contains(&object.id)
                && object
                    .curve()
                    .is_some_and(|c| !matches!(c, Curve::Point { .. }))
        });
        add_to_selection(doc, found)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn it_selects_only_that_kind() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let point = doc.add(Curve::Point {
            at: [2.0, 0.0, 0.0],
        });
        run(&mut doc, &["selcrv"]);
        assert_eq!(doc.selection(), [line]);
        let _ = (line, point);
    }
}

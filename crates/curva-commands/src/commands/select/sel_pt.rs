//! `SelPt`: adds every point that can be selected to the selection, as Rhino does.

use super::support::{add_to_selection, selectable_where};
use crate::{Answer, Command, Step};
use curva_document::Document;
use curva_kernel::Curve;

/// The running command.
#[derive(Default)]
pub struct SelPt;

impl Command for SelPt {
    fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
        let found = selectable_where(doc, |object| {
            object
                .curve()
                .is_some_and(|c| matches!(c, Curve::Point { .. }))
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
        run(&mut doc, &["selpt"]);
        assert_eq!(doc.selection(), [point]);
        let _ = (line, point);
    }
}

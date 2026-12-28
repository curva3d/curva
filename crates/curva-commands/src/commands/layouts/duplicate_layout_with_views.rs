//! `DuplicateLayoutWithViews`: a copy of the layout being worked on, with its title block, its annotation
//! and its details, and with a copy of each view its details show, so the copy can be changed on its own
//! (spec `layouts-and-views-panels.md` §3). One undo step, which removes the copy and its views.

use crate::commands::unexpected;
use crate::{Answer, Command, Message, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct DuplicateLayoutWithViews;

impl Command for DuplicateLayoutWithViews {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if answer.is_some() {
            return unexpected();
        }
        let Some(layout) = doc.space().and_then(|id| doc.layout(id)).cloned() else {
            return Step::Failed(Message::new("error.copylayout_no_layout"));
        };
        // As DuplicateLayout: a named sheet's copy takes the next free number after its name.
        let name = if layout.name.is_empty() {
            String::new()
        } else {
            doc.unused_layout_name(&layout.name)
        };
        match doc.duplicate_layout_with_views(layout.id, name) {
            Some(copy) => {
                doc.set_space(Some(copy));
                Step::Done(Some(Message::new("done.duplicatelayoutwithviews")))
            }
            None => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn the_copy_shows_new_views_the_originals_are_unchanged_and_undo_removes_them() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        run(&mut doc, &["Detail", "20,20", "220,170", ""]);
        let original = doc.space().expect("a sheet is open");
        let (shown, _) = doc.details_on(original).remove(0);
        let original_view = shown.view.expect("the detail shows a view");
        let before = doc.view_by_id(original_view).expect("the view").clone();
        let views_before = doc.views().to_vec();

        run(&mut doc, &["DuplicateLayoutWithViews"]);
        let copy = doc.space().expect("the copy is open");
        assert_ne!(copy, original);
        let (made, _) = doc.details_on(copy).remove(0);
        let new_view = made.view.expect("the copy's detail shows a view");
        assert_ne!(new_view, original_view, "a new view, not the original's");
        let copied = doc.view_by_id(new_view).expect("the copied view");
        assert_eq!(copied.target, before.target);
        assert_eq!(
            (copied.yaw, copied.pitch, copied.distance),
            (before.yaw, before.pitch, before.distance)
        );
        assert_eq!(copied.scale, before.scale);
        assert_eq!(copied.style, before.style);
        assert_eq!(copied.folder, before.folder);
        // The original sheet and its view are as they were.
        assert_eq!(
            doc.details_on(original).remove(0).0.view,
            Some(original_view)
        );
        assert_eq!(doc.view_by_id(original_view).expect("the view"), &before);

        // One undo removes the copy and its views.
        assert!(doc.undo());
        assert_eq!(doc.layouts().len(), 1);
        assert_eq!(doc.views(), views_before.as_slice());
    }
}

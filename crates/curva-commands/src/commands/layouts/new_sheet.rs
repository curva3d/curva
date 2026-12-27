//! `NewLayoutFromTemplate`: a new sheet from a template, or from an ISO paper size, typed by name. The Layouts panel's
//! New from template menu sends the same name, so both make the sheet in the same way (spec
//! `layouts-and-views-panels.md` §3 and §5, step 4).

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::layouts::PAPER_SIZES;

/// The running command.
#[derive(Default)]
pub struct NewLayoutFromTemplate;

impl Command for NewLayoutFromTemplate {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.newtemplate.name", Kind::Path)),
            Some(Answer::Path(text)) => {
                let text = text.trim().to_owned();
                let Some(id) = make_from_name(doc, &text) else {
                    return Step::Failed(Message::with("error.newtemplate_unknown", vec![text]));
                };
                let made = doc.layout(id).map(|l| l.name.clone()).unwrap_or_default();
                Step::Done(Some(Message::with("done.newtemplate", vec![made])))
            }
            Some(_) => unexpected(),
        }
    }
}

/// A paper size's name and whether it is landscape: `A3 Landscape` is landscape, `A3 Portrait` or a bare `A3` is
/// portrait, as the sheets have always been made.
fn split_orientation(name: &str) -> (&str, bool) {
    let trimmed = name.trim();
    for (word, landscape) in [("landscape", true), ("portrait", false)] {
        let split = trimmed.len().checked_sub(word.len());
        if let Some(rest) = split.and_then(|at| trimmed.get(..at)) {
            if trimmed
                .get(rest.len()..)
                .is_some_and(|tail| tail.eq_ignore_ascii_case(word))
            {
                return (rest.trim(), landscape);
            }
        }
    }
    (trimmed, false)
}

/// Makes the sheet a name gives: a template by its name, else an ISO or ANSI paper size by its name, portrait unless
/// the name ends in Landscape. The
/// sheet goes in the open sheet's folder and opens, with its title block when it is a paper size. None when neither
/// names anything.
pub(crate) fn make_from_name(doc: &mut Document, name: &str) -> Option<u64> {
    let folder = doc
        .space()
        .and_then(|id| doc.layout(id))
        .and_then(|l| l.folder().map(str::to_owned));
    if let Some(template) = doc
        .templates()
        .iter()
        .find(|l| l.name.eq_ignore_ascii_case(name))
        .map(|l| l.id)
    {
        let id = doc.new_from_template(template, folder.as_deref())?;
        doc.set_space(Some(id));
        return Some(id);
    }
    let (paper_name, landscape) = split_orientation(name);
    let paper = *PAPER_SIZES
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(paper_name))?;
    let base = paper.name.to_owned();
    let title = doc.unused_layout_name(&base);
    let id = doc.add_layout(title, paper, landscape);
    doc.set_space(Some(id));
    doc.place_new_sheet(id, folder.as_deref());
    super::title_block::add_standard(doc, id);
    Some(id)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::layout_folders::NUMBER;
    use curva_document::layouts::PAPER_SIZES;

    #[test]
    fn a_paper_size_makes_an_open_sheet_with_its_title_block() {
        let mut doc = Document::default();
        run(&mut doc, &["NewLayoutFromTemplate", "A3"]);
        let id = doc.space().unwrap();
        assert_eq!(doc.layout(id).unwrap().size[0], 297.0);
        assert!(doc.state().objects.iter().any(|o| o.space == Some(id)));
    }

    #[test]
    fn a_template_is_made_by_its_typed_name_and_numbered_in_its_folder() {
        let mut doc = Document::default();
        let template = doc.add_layout("Plan".to_owned(), PAPER_SIZES[1], true);
        doc.set_layout_text(template, NUMBER, "A-100");
        doc.set_template(template, true);
        run(&mut doc, &["NewLayoutFromTemplate", "plan"]);
        let made = doc.layout(doc.space().unwrap()).unwrap();
        assert_eq!(made.name, "Plan 2");
        assert_eq!(made.number(), Some("A-101"));
        assert!(!made.is_template());
    }

    #[test]
    fn an_unknown_name_makes_nothing() {
        let mut doc = Document::default();
        run(&mut doc, &["NewLayoutFromTemplate", "Nothing"]);
        assert!(doc.layouts().is_empty());
    }
}

#[cfg(test)]
mod orientation_tests {
    use super::make_from_name;
    use curva_document::Document;

    #[test]
    fn a_paper_name_ending_in_landscape_makes_a_landscape_sheet_and_portrait_or_bare_a_portrait_one()
     {
        let mut doc = Document::default();
        let landscape = make_from_name(&mut doc, "A3 Landscape").unwrap();
        let portrait = make_from_name(&mut doc, "A3 Portrait").unwrap();
        let bare = make_from_name(&mut doc, "A3").unwrap();
        let size = |id| doc.layout(id).unwrap().size;
        assert_eq!(size(landscape), [420.0, 297.0]);
        assert_eq!(size(portrait), [297.0, 420.0]);
        assert_eq!(size(bare), [297.0, 420.0]);
    }

    #[test]
    fn a_template_keeps_the_orientation_it_was_made_with() {
        let mut doc = Document::default();
        let landscape = make_from_name(&mut doc, "A3 Landscape").unwrap();
        doc.set_template(landscape, true);
        let name = doc.layout(landscape).unwrap().name.clone();
        let copy = make_from_name(&mut doc, &name).unwrap();
        assert_eq!(doc.layout(copy).unwrap().size, [420.0, 297.0]);
    }
}

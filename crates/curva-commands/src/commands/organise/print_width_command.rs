//! The `PrintWidthCommand` command.

use crate::commands::ask_objects;
use crate::commands::support::*;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{Document, PrintWidth};

/// `PrintWidth`: sets objects' print width: millimetres, `ByLayer` or `Default`.
#[derive(Default)]
pub struct PrintWidthCommand {
    objects: Vec<u64>,
}

impl Command for PrintWidthCommand {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            Some(Answer::Path(text)) if !self.objects.is_empty() => {
                let text = text.trim().trim_end_matches("mm").trim().to_owned();
                let width = if text.eq_ignore_ascii_case("bylayer") {
                    PrintWidth::ByLayer
                } else if text.eq_ignore_ascii_case("default") {
                    PrintWidth::Default
                } else if let Ok(mm) = text.parse::<f64>() {
                    PrintWidth::Millimetres(mm)
                } else {
                    return Step::Failed(Message::with("error.print_width", vec![text]));
                };
                doc.set_print_width(&self.objects, width);
                Step::Done(Some(Message::with(
                    "done.printwidth",
                    vec![self.objects.len().to_string()],
                )))
            }
            other => {
                self.objects = chosen(doc, &other);
                if self.objects.is_empty() {
                    return ask_objects("prompt.printwidth.objects");
                }
                Step::Ask(Request::new("prompt.printwidth.value", Kind::Path))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::run;

    /// A document with one line in it, and the line's id.
    fn one_line() -> (Document, u64) {
        let mut doc = Document::default();
        run(&mut doc, &["Line", "0,0", "10,0"]);
        let id = doc.state().objects[0].id;
        (doc, id)
    }

    /// Answers the command's second step, the width, for `objects`.
    fn answer(doc: &mut Document, objects: Vec<u64>, text: &str) -> Step {
        PrintWidthCommand { objects }.step(doc, Some(Answer::Path(text.to_owned())))
    }

    #[test]
    fn a_number_sets_the_width_in_millimetres_and_reports_the_count() {
        let (mut doc, id) = one_line();
        let Step::Done(Some(report)) = answer(&mut doc, vec![id], "0.35") else {
            panic!("the width was not set");
        };
        assert_eq!(
            report,
            Message::with("done.printwidth", vec!["1".to_owned()])
        );
        assert_eq!(doc.print_width_of(id), Some(0.35));
    }

    #[test]
    fn a_trailing_mm_is_ignored_and_the_words_ignore_case() {
        let (mut doc, id) = one_line();
        answer(&mut doc, vec![id], "0.5mm");
        assert_eq!(doc.print_width_of(id), Some(0.5));
        answer(&mut doc, vec![id], "DEFAULT");
        assert_eq!(doc.print_width_of(id), None);
        let layer = doc.state().objects[0].layer;
        doc.set_layer_print_width(layer, Some(0.2));
        answer(&mut doc, vec![id], "ByLayer");
        assert_eq!(doc.print_width_of(id), Some(0.2));
    }

    #[test]
    fn a_width_is_kept_to_two_decimals_and_to_the_most_allowed() {
        let (mut doc, id) = one_line();
        answer(&mut doc, vec![id], "0.333");
        assert_eq!(doc.print_width_of(id), Some(0.33));
        answer(&mut doc, vec![id], "1000");
        assert_eq!(doc.print_width_of(id), Some(PrintWidth::MOST));
    }

    #[test]
    fn other_text_fails_and_changes_nothing() {
        let (mut doc, id) = one_line();
        answer(&mut doc, vec![id], "0.35");
        let Step::Failed(error) = answer(&mut doc, vec![id], "thick") else {
            panic!("the text was accepted");
        };
        assert_eq!(
            error,
            Message::with("error.print_width", vec!["thick".to_owned()])
        );
        assert_eq!(doc.print_width_of(id), Some(0.35));
    }

    #[test]
    fn without_objects_it_asks_for_them_first() {
        let mut doc = Document::default();
        let step =
            PrintWidthCommand::default().step(&mut doc, Some(Answer::Path("0.35".to_owned())));
        assert!(matches!(step, Step::Ask(_)));
    }
}

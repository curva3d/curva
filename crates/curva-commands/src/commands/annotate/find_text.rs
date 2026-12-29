//! `FindText`: finds words in the file's texts and replaces them, the annotation texts and the sheets'
//! title block texts. The options are on the command line: `MatchCase`, `WholeWords` and `Selected`
//! (the selected annotations only; otherwise all of the file). Fields such as `%<name>%` stay.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::find_text::FindOptions;

const MATCH_CASE: &str = "MatchCase";
const WHOLE_WORDS: &str = "WholeWords";
const SELECTED: &str = "Selected";

/// The running command.
#[derive(Default)]
pub struct FindText {
    find: Option<String>,
    options: FindOptions,
    selected: bool,
}

impl FindText {
    fn ask(&self) -> Step {
        let request = if self.find.is_none() {
            Request::new("prompt.find.find", Kind::Path)
        } else {
            Request {
                allow_empty: true,
                ..Request::new("prompt.find.replace", Kind::Path)
            }
        };
        Step::Ask(Request {
            options: vec![MATCH_CASE, WHOLE_WORDS, SELECTED],
            option_labels: vec![
                label(MATCH_CASE, self.options.match_case),
                label(WHOLE_WORDS, self.options.whole_words),
                label(SELECTED, self.selected),
            ],
            ..request
        })
    }

    fn toggle(&mut self, name: &str) {
        match name {
            MATCH_CASE => self.options.match_case = !self.options.match_case,
            WHOLE_WORDS => self.options.whole_words = !self.options.whole_words,
            _ => self.selected = !self.selected,
        }
    }
}

/// An option as the prompt shows it: its name and whether it is on.
fn label(name: &str, on: bool) -> String {
    format!("{name}={}", if on { "Yes" } else { "No" })
}

impl Command for FindText {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(),
            Some(Answer::Option(name)) if [MATCH_CASE, WHOLE_WORDS, SELECTED].contains(&name) => {
                self.toggle(name);
                self.ask()
            }
            Some(Answer::Path(words)) if self.find.is_none() => {
                if words.is_empty() {
                    return Step::Done(None);
                }
                self.find = Some(words);
                self.ask()
            }
            Some(Answer::Path(words)) => {
                let Some(find) = self.find.take() else {
                    return unexpected();
                };
                let only = self.selected.then(|| doc.selection());
                let count = doc.find_replace(&find, &words, self.options, only.as_deref());
                Step::Done(Some(Message::with(
                    "done.find_replace",
                    vec![count.to_string()],
                )))
            }
            Some(Answer::Empty) if self.find.is_none() => Step::Done(None),
            Some(Answer::Empty) => {
                // Enter with nothing to put in: the find is replaced by nothing.
                let Some(find) = self.find.take() else {
                    return unexpected();
                };
                let only = self.selected.then(|| doc.selection());
                let count = doc.find_replace(&find, "", self.options, only.as_deref());
                Step::Done(Some(Message::with(
                    "done.find_replace",
                    vec![count.to_string()],
                )))
            }
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Text, TextAlign};

    fn note(content: &str) -> Annotation {
        Annotation::Text(Text {
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
            content: content.to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 250.0,
            font: None,
            align: TextAlign::default(),
            style: 0,
        })
    }

    fn contents(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|object| match &object.shape {
                curva_document::Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn find_text_replaces_in_the_whole_file_and_says_how_many() {
        let mut doc = Document::default();
        doc.add_annotation(note("Kitchen 1"));
        doc.add_annotation(note("kitchen 2"));
        let processor = run(&mut doc, &["findtext", "Kitchen", "Hall"]);
        assert_eq!(contents(&doc), ["Hall 1", "Hall 2"]);
        assert_eq!(
            processor.log().last().map(String::as_str),
            Some("Replaced 2 text(s).")
        );
    }

    #[test]
    fn match_case_on_the_command_line_keeps_other_cases() {
        let mut doc = Document::default();
        doc.add_annotation(note("Kitchen 1"));
        doc.add_annotation(note("kitchen 2"));
        run(&mut doc, &["findtext", "MatchCase", "Kitchen", "Hall"]);
        assert_eq!(contents(&doc), ["Hall 1", "kitchen 2"]);
    }

    #[test]
    fn an_empty_find_does_nothing() {
        let mut doc = Document::default();
        doc.add_annotation(note("Kitchen 1"));
        run(&mut doc, &["findtext", ""]);
        assert_eq!(contents(&doc), ["Kitchen 1"]);
    }
}

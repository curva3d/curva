//! What the command line shows above the row being typed in: a line for each thing said, with the
//! command that said it, and the answers given so far to the one running
//! (`docs/specs/ui-frame.md`, step 5). A command that ends without a word still leaves its name.

use super::{Active, Answer, Document, Message, Processor, Translations};

/// Keeps what the command `active` changed in the model, its view styles and its saved views as one undo
/// step, named after the command. Steps the command recorded itself, such as a style it saved, are one step
/// with its change.
pub(super) fn keep_undo(doc: &mut Document, active: &Active) {
    if !active.def.records_undo {
        return;
    }
    if doc.undo_mark() > active.mark {
        doc.squash_undo(active.mark, active.before.clone());
    } else if doc.changed_since(&active.before, &active.styles_before, &active.views_before) {
        doc.record_change_with_views(
            active.before.clone(),
            active.styles_before.clone(),
            active.views_before.clone(),
            &active.selection_before,
        );
    } else {
        return;
    }
    // Named only when a step is there: a command that undid its own changes leaves none.
    if doc.undo_mark() > active.mark {
        doc.name_undo_step(active.def.name);
    }
}

/// One line of the history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryLine {
    /// The command that ran, or what it asked while it runs; empty for a note from elsewhere.
    pub head: String,
    /// What it made, or the answer given.
    pub text: String,
    /// The command to run again for a click on the line.
    pub command: Option<&'static str>,
    /// Whether it says that something went wrong.
    pub error: bool,
}

/// The lines so far, and what the running command has been answered.
#[derive(Default)]
pub(super) struct History {
    lines: Vec<HistoryLine>,
    answers: Vec<HistoryLine>,
    running: Option<&'static str>,
    /// Whether the running command has said anything.
    said: bool,
}

impl History {
    pub(super) fn start(&mut self, command: &'static str) {
        self.running = Some(command);
        self.said = false;
        self.answers.clear();
    }

    /// The running command is over: it leaves its name if it said nothing.
    pub(super) fn end(&mut self) {
        if let Some(command) = self.running.take()
            && !self.said
        {
            self.lines.push(HistoryLine {
                head: command.to_owned(),
                command: Some(command),
                ..HistoryLine::default()
            });
        }
        self.answers.clear();
    }

    /// Something said, by the running command if there is one.
    pub(super) fn say(&mut self, text: String, error: bool) {
        self.said = true;
        self.lines.push(HistoryLine {
            head: self.running.unwrap_or_default().to_owned(),
            text,
            command: self.running,
            error,
        });
    }

    fn answered(&mut self, asked: String, text: String) {
        self.answers.push(HistoryLine {
            head: asked,
            text,
            ..HistoryLine::default()
        });
    }
}

/// A number with up to three decimals and no zeros at its end.
fn short(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}

/// An answer in a few words; none for Enter alone.
fn in_words(answer: &Answer, doc: &Document, text: &Translations) -> Option<String> {
    let picked =
        |count: usize| Some(text.render(&Message::with("history.picked", vec![count.to_string()])));
    match answer {
        Answer::Point(at) => {
            let decimal = doc.state().length_display.decimals;
            let feet = matches!(
                doc.state().unit,
                curva_document::Unit::Feet | curva_document::Unit::Inches
            );
            let shown = |value: f64| {
                if feet && !decimal {
                    doc.length_text(value)
                } else {
                    short(value)
                }
            };
            let across = format!("{}, {}", shown(at[0]), shown(at[1]));
            Some(if at[2].abs() < 1e-9 {
                across
            } else {
                format!("{across}, {}", shown(at[2]))
            })
        }
        Answer::Number(value) => Some(short(*value)),
        Answer::Objects(ids) => picked(ids.len()),
        Answer::Edges(picks) => picked(picks.len()),
        Answer::Faces(picks) => picked(picks.len()),
        Answer::MeshParts(picks) => picked(picks.len()),
        Answer::Path(path) => Some(path.clone()),
        Answer::Option(name) => Some((*name).to_owned()),
        Answer::Empty => None,
    }
}

impl Processor {
    /// What the command line shows of the past, oldest first: what each command made, then the
    /// answers given to the one running.
    #[must_use]
    pub fn history(&self) -> Vec<&HistoryLine> {
        let History { lines, answers, .. } = &self.history;
        lines.iter().chain(answers).collect()
    }

    /// Keeps `answer` as a line under what was asked, while the command goes on.
    pub(super) fn keep_answer(&mut self, doc: &Document, answer: &Answer) {
        let Some(asked) = self.question() else {
            return;
        };
        if let Some(words) = in_words(answer, doc, &self.text) {
            self.history.answered(asked, words);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(processor: &Processor) -> Vec<(String, String)> {
        let lines = processor.history();
        lines
            .iter()
            .map(|line| (line.head.clone(), line.text.clone()))
            .collect()
    }

    #[test]
    fn answers_show_while_a_command_runs_and_its_result_once_it_ends() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "Line");
        assert!(processor.history().is_empty(), "nothing yet");
        processor.submit(&mut doc, "11250,1000");
        let line = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(shown(&processor), [line("Start of line", "11250, 1000")]);
        processor.submit(&mut doc, "0,0,2.5");
        let lines = processor.history();
        assert_eq!(lines.len(), 1, "the answers go when it ends: {lines:?}");
        assert_eq!(lines[0].head, "Line");
        assert_eq!(lines[0].command, Some("Line"), "a click runs it again");
    }

    #[test]
    fn a_command_that_ends_without_a_word_leaves_its_name() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "ZoomExtents");
        let lines = processor.history();
        assert_eq!(lines.len(), 1);
        assert_eq!(
            (lines[0].head.as_str(), lines[0].text.as_str()),
            ("ZoomExtents", "")
        );
    }

    #[test]
    fn errors_are_marked_and_notes_from_elsewhere_have_no_command() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "nonsense");
        processor.note("Saved.".to_owned());
        let lines = processor.history();
        assert!(lines[0].error && lines[0].command.is_none());
        assert!(!lines[1].error);
        assert_eq!(lines[1].text, "Saved.");
    }

    #[test]
    fn numbers_are_short() {
        for (value, text) in [(3000.0, "3000"), (2.5, "2.5"), (-0.0001, "0")] {
            assert_eq!(short(value), text);
        }
    }
}

//! Runs a macro's steps in turn. Each step goes in when the command is ready for it; a Pause waits
//! for the person's next click or typed line; a refused answer stops the rest and says at which
//! step; Escape drops the rest. A pasted block of several lines runs without asking.

use super::Processor;
use crate::Message;
use crate::macro_text::{self, Step};
use curva_document::Document;

impl Processor {
    /// Queues the steps of a macro text and runs them as far as they go.
    pub fn run_macro(&mut self, doc: &mut Document, text: &str) {
        for (index, step) in macro_text::steps(text).into_iter().enumerate() {
            self.queue.push_back((index + 1, step));
        }
        self.drain(doc);
    }

    /// How many steps of macros are still to run.
    #[must_use]
    pub fn macro_pending(&self) -> usize {
        self.queue.len()
    }

    /// Runs queued steps until one waits for the person, one is refused, or none is left. Nothing
    /// runs while a command works on its own thread; the next person action runs them.
    pub(super) fn drain(&mut self, doc: &mut Document) {
        while !self.paused && self.working.is_none() {
            let Some((number, step)) = self.queue.pop_front() else {
                return;
            };
            if matches!(step, Step::Pause) {
                self.paused = true;
                return;
            }
            let errors = self.error_lines.len();
            match step {
                Step::Enter => self.submit_once(doc, "", None),
                Step::Line(text) | Step::Transparent(text) => {
                    self.submit_once(doc, &text, None);
                }
                // The dash is what the command line reads as a command without its dialog; the
                // line's own minus sign, as in -5,0, comes back with it as an answer.
                Step::NoDialog(text) => self.submit_once(doc, &format!("-{text}"), None),
                Step::Pause => {}
            }
            if self.error_lines.len() > errors {
                self.queue.clear();
                self.say(&Message::with(
                    "error.macro_stopped",
                    vec![number.to_string()],
                ));
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;

    #[test]
    fn a_pasted_block_runs_without_asking() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.run_macro(&mut doc, "Line\n0,0\n10,0\n");
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(processor.macro_pending(), 0);
    }

    #[test]
    fn a_refused_answer_stops_the_rest_and_says_at_which_step() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.run_macro(&mut doc, "Line\n0,0\nBogus\n10,0\n");
        assert!(doc.state().objects.is_empty());
        assert_eq!(processor.macro_pending(), 0);
        let log = processor.log();
        assert!(
            log.iter()
                .any(|line| line == "The macro stopped at step 3."),
            "{log:?}"
        );
    }

    #[test]
    fn a_pause_waits_for_the_person_and_a_click_goes_on() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.run_macro(&mut doc, "Line\n0,0\nPause\n");
        assert!(doc.state().objects.is_empty());
        processor.click(&mut doc, [10.0, 0.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(processor.macro_pending(), 0);
    }

    #[test]
    fn escape_drops_the_rest_of_a_macro() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.run_macro(&mut doc, "Line\n0,0\nPause\n10,0\n");
        assert_eq!(processor.macro_pending(), 1);
        processor.cancel(&mut doc);
        assert_eq!(processor.macro_pending(), 0);
    }
}

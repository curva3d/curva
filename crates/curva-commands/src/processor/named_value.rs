//! An option set in one go as `Name=Value`, as Rhino takes it (#871): `Degree=2`, `Split=Yes`.

use super::Processor;
use crate::{Kind, Message};
use curva_document::Document;

/// Yes or no, as a whole word or its first letter.
fn yes_or_no(value: &str) -> Option<&'static str> {
    match value.to_lowercase().as_str() {
        "yes" | "y" => Some("Yes"),
        "no" | "n" => Some("No"),
        _ => None,
    }
}

impl Processor {
    /// Sets the option `typed` names as `Name=Value`, if the current question offers one of that
    /// name; whether it was one. The value goes the way it goes when the name and the value are
    /// typed one after the other. A value the option does not take is said and changes nothing.
    pub(super) fn answer_named(&mut self, doc: &mut Document, typed: &str) -> bool {
        // Several pairs on one line, with spaces between them, are answered in turn.
        let pairs: Vec<&str> = typed.split_whitespace().collect();
        if pairs.len() > 1 && pairs.iter().all(|pair| pair.contains('=')) && !self.asks_for_option()
        {
            for pair in pairs {
                self.answer_named(doc, pair);
            }
            return true;
        }
        let Some((raw, value)) = typed.split_once('=') else {
            return false;
        };
        // Rhino's macros put an underscore before English names.
        let plain = |word: &str| word.trim().trim_start_matches('_').to_owned();
        let (name, value) = (plain(raw).to_lowercase(), plain(value));
        if name.is_empty() || value.is_empty() || self.asks_for_option() {
            return false;
        }
        let offered = self.options();
        let exact = offered.iter().find(|(o, _)| o.to_lowercase() == name);
        let mut starting = offered
            .iter()
            .filter(|(o, _)| o.to_lowercase().starts_with(&name));
        let found = exact.or_else(|| match (starting.next(), starting.next()) {
            (Some(only), None) => Some(only),
            _ => None,
        });
        let Some((option, label)) = found else {
            // A name that is not on the list is refused with the list, and the question stays.
            // Words typed where a path or a name is asked for are left as they are.
            let shown = plain(raw);
            let words = self
                .current_request()
                .is_some_and(|r| r.kind == Kind::Path || r.typed_words);
            if !shown.chars().all(char::is_alphabetic) || words {
                return false;
            }
            let names: Vec<String> = offered.iter().map(|(o, _)| o.to_string()).collect();
            self.say(&Message::with(
                "error.option_unknown",
                vec![shown, names.join(", ")],
            ));
            return true;
        };
        let Some((_, now)) = label.split_once('=') else {
            return false;
        };
        if now.eq_ignore_ascii_case(&value) || yes_or_no(&value) == Some(now) {
            return true;
        }
        if matches!(now, "Yes" | "No") && yes_or_no(&value).is_none() {
            self.say(&Message::with("error.bad_choice", vec!["Yes, No".into()]));
            return true;
        }
        self.answer_typed(doc, option);
        // A choice of two flips when chosen, as Rhino's `ExtendArcsBy` does (#845): unless it now
        // holds what was asked for, it flips back and the two are said.
        if !self.asks_for_option() && !matches!(now, "Yes" | "No") {
            let flipped = self.options().into_iter().find(|(o, _)| o == option);
            let flipped = flipped.and_then(|(_, l)| l.split_once('=').map(|(_, v)| v.to_owned()));
            if let Some(flipped) = flipped.filter(|v| !v.eq_ignore_ascii_case(&value)) {
                self.answer_typed(doc, option);
                let both = format!("{now}, {flipped}");
                self.say(&Message::with("error.bad_choice", vec![both]));
            }
            return true;
        }
        // An option that asks for its value gets it: two of them when it holds two.
        let values: Vec<&str> = if now.contains(',') {
            value.split(',').map(str::trim).collect()
        } else {
            vec![&value]
        };
        for value in values {
            if self.asks_for_option() {
                self.answer_typed(doc, value);
            }
        }
        // A list refuses a value by asking again, which leaving the question would hide (#889).
        let refused = self.current_request().map(|r| r.prompt.clone());
        if let Some(refused) = refused.filter(|p| p.key == "prompt.option.no_such_name") {
            let args = [vec![(*option).to_owned()], refused.args].concat();
            self.say(&Message::with("error.option_value", args));
        }
        // Still asking: the value was refused, or the second was left out. Enter leaves it.
        for _ in 0..2 {
            if self.asks_for_option() {
                self.answer_typed(doc, "");
            }
        }
        true
    }

    /// Whether the current question is for an option's value.
    fn asks_for_option(&self) -> bool {
        self.current_request().is_some_and(|r| {
            r.prompt.key.starts_with("prompt.option.")
                && matches!(r.kind, Kind::Number | Kind::Path)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// `offset` on a 10-long line, so its options are offered, after `typed`.
    fn offset_after(typed: &[&str]) -> (Document, Processor) {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        for word in typed {
            processor.submit(&mut doc, word);
        }
        (doc, processor)
    }

    fn label(processor: &Processor, name: &str) -> String {
        let options = processor.options();
        let found = options.iter().find(|(n, _)| *n == name);
        found.map(|(_, l)| l.clone()).unwrap_or_default()
    }

    #[test]
    fn numbers_yes_or_no_and_lists_are_set_in_one_go() {
        for (typed, name, want) in [
            ("Distance=2.5", "Distance", "Distance=2.5"),
            ("_Distance=3", "Distance", "Distance=3"),
            ("bothsides=yes", "BothSides", "BothSides=Yes"),
            ("BothSides=_Yes", "BothSides", "BothSides=Yes"),
            ("BothSides=No", "BothSides", "BothSides=No"),
            ("Cap=round", "Cap", "Cap=Round"),
            ("dist=4", "Distance", "Distance=4"),
        ] {
            let (_, processor) = offset_after(&[typed]);
            assert_eq!(label(&processor, name), want, "{typed}");
        }
        // Yes twice stays Yes.
        let (_, processor) = offset_after(&["BothSides=Yes", "BothSides=Yes"]);
        assert_eq!(label(&processor, "BothSides"), "BothSides=Yes");
    }

    #[test]
    fn a_value_the_option_does_not_take_changes_nothing() {
        for (typed, name, want) in [
            ("Distance=far", "Distance", "Distance=1"),
            ("BothSides=4", "BothSides", "BothSides=No"),
            ("Cap=pointed", "Cap", "Cap=None"),
        ] {
            let (doc, processor) = offset_after(&[typed]);
            assert!(processor.is_running(), "{typed}");
            assert_eq!(label(&processor, name), want, "{typed}");
            assert_eq!(doc.state().objects.len(), 1, "{typed}");
        }
    }

    #[test]
    fn a_word_not_on_the_list_is_said_with_what_is() {
        for (typed, want) in [
            (
                "Corner=Wavy",
                "Corner: there is no \"Wavy\". It takes Sharp, Round, Smooth, Chamfer",
            ),
            (
                "Cap=Wavy",
                "Cap: there is no \"Wavy\". It takes None, Flat, Round",
            ),
        ] {
            let (_, processor) = offset_after(&[typed]);
            let log = processor.log();
            assert!(log.iter().any(|line| line == want), "{log:?}");
        }
        // One that is on it is not refused.
        let (_, processor) = offset_after(&["Corner=Round"]);
        assert!(!processor.log().iter().any(|l| l.contains("there is no")));
    }

    #[test]
    fn the_next_answer_goes_to_the_question_that_was_there() {
        // BothSides=Yes, then the click: a copy on each side.
        let (mut doc, mut processor) = offset_after(&["BothSides=Yes", "Distance=2"]);
        processor.click(&mut doc, [5.0, 9.0, 0.0]);
        assert_eq!(doc.state().objects.len(), 3);
    }
}

#[cfg(test)]
mod pairs_tests {
    use crate::Processor;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// `offset` on a 10-long line, so its options are offered, after `typed`.
    fn offset_after(typed: &[&str]) -> (Document, Processor) {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.select(&[id]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "offset");
        for word in typed {
            processor.submit(&mut doc, word);
        }
        (doc, processor)
    }

    #[test]
    fn several_pairs_on_one_line_are_set_in_turn() {
        let (_, processor) = offset_after(&["BothSides=Yes Distance=2"]);
        let options = processor.options();
        let distance = options.iter().find(|(name, _)| *name == "Distance");
        assert!(distance.is_some_and(|(_, label)| label == "Distance=2"));
        assert!(processor.is_running());
    }

    #[test]
    fn an_unknown_name_is_refused_with_the_list_and_the_command_stays_open() {
        let (doc, processor) = offset_after(&["Bogus=3"]);
        assert!(processor.is_running());
        assert_eq!(doc.state().objects.len(), 1);
        let log = processor.log();
        assert!(
            log.iter().any(|line| {
                line.starts_with("There is no option called \"Bogus\". The options are: ")
                    && line.contains("Distance")
            }),
            "{log:?}"
        );
    }
}

//! `Guide`, a labelled reference line (spec `visualarq-documentation.md` §2): two clicks make a
//! line on the layer Guides, and its label is kept with it as user text. The label counts on from
//! the last guide in the model: 1, 2, 3, or A, B, C. `Label` sets the next guide's label.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Shape};
use curva_kernel::{Curve, Point};

const LABEL: &str = "Label";
const GUIDES: &str = "Guides";
/// The user-text key a guide keeps its label under.
pub(crate) const LABEL_KEY: &str = ".curva.va.guide.label";

/// The label after `prev`: a number counts up, a letter counts on, and anything else is kept.
fn next_label(prev: &str) -> String {
    if let Ok(n) = prev.parse::<u64>() {
        return (n + 1).to_string();
    }
    let mut chars = prev.chars();
    match (chars.next(), chars.next()) {
        (Some(c @ 'A'..='Y'), None) | (Some(c @ 'a'..='y'), None) => {
            char::from(c as u8 + 1).to_string()
        }
        _ => prev.to_owned(),
    }
}

/// The label of the last guide in the model, if there is one.
fn last_label(doc: &Document) -> Option<String> {
    doc.state()
        .objects
        .iter()
        .rev()
        .find_map(|object| object.user_text.get(LABEL_KEY).cloned())
}

/// The running command.
#[derive(Default)]
pub struct Guide {
    start: Option<Point>,
    /// The label the next guide takes; set on first use from the model's last guide.
    label: Option<String>,
    /// Whether the label is being typed.
    typing: bool,
}

impl Guide {
    fn current_label(&mut self, doc: &Document) -> String {
        self.label
            .get_or_insert_with(|| {
                last_label(doc).map_or_else(|| "1".to_owned(), |l| next_label(&l))
            })
            .clone()
    }

    fn ask(&mut self, doc: &Document) -> Step {
        if self.typing {
            return Step::Ask(Request::new("prompt.guide.label", Kind::Path));
        }
        let key = if self.start.is_none() {
            "prompt.guide.start"
        } else {
            "prompt.guide.end"
        };
        let label = self.current_label(doc);
        Step::Ask(Request {
            options: vec![LABEL],
            option_labels: vec![format!("{LABEL}={label}")],
            from: self.start,
            ..Request::new(key, Kind::Point)
        })
    }
}

impl Command for Guide {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask(doc),
            Some(Answer::Option(LABEL)) => {
                self.typing = true;
                self.ask(doc)
            }
            Some(Answer::Path(words)) if self.typing => {
                self.typing = false;
                let words = words.trim().to_owned();
                if !words.is_empty() {
                    self.label = Some(words);
                }
                self.ask(doc)
            }
            Some(Answer::Point(p)) if !self.typing && self.start.is_none() => {
                self.start = Some(p);
                self.ask(doc)
            }
            Some(Answer::Point(end)) if !self.typing => {
                let Some(start) = self.start else {
                    return unexpected();
                };
                let Ok(curve) = Curve::line(start, end) else {
                    return self.ask(doc);
                };
                let label = self.current_label(doc);
                let layer = guides_layer(doc);
                let id = doc.add_shape_on(Shape::Curve(curve), Some(layer));
                doc.set_user_text(&[id], LABEL_KEY, &label);
                Step::Done(Some(Message::new("done.guide")))
            }
            Some(_) => unexpected(),
        }
    }

    /// The guide so far, from its start out to the cursor.
    fn preview(&self, _doc: &Document, live: &Live) -> Vec<Curve> {
        match (self.start, live.cursor) {
            (Some(start), Some(end)) => Curve::line(start, end).ok().into_iter().collect(),
            _ => Vec::new(),
        }
    }
}

/// The layer guides go on, made the first time one is needed.
fn guides_layer(doc: &mut Document) -> u64 {
    match doc.state().layer_named(GUIDES) {
        Some(id) => id,
        None => doc.add_layer(GUIDES.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::{LABEL_KEY, next_label};
    use crate::commands::run;
    use curva_document::{Document, Shape};

    #[test]
    fn a_guide_is_a_line_with_its_label() {
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "0,0", "10,0"]);
        let object = doc.state().objects.last().expect("a guide");
        assert!(matches!(object.shape, Shape::Curve(_)));
        assert_eq!(
            object.user_text.get(LABEL_KEY).map(String::as_str),
            Some("1")
        );
        let layer = doc.state().layer_named("Guides").expect("the Guides layer");
        assert_eq!(object.layer, layer);
    }

    #[test]
    fn labels_count_on_from_the_last_guide() {
        let mut doc = Document::default();
        run(&mut doc, &["Guide", "0,0", "10,0"]);
        run(&mut doc, &["Guide", "0,5", "10,5"]);
        let labels: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.user_text.get(LABEL_KEY).cloned())
            .collect();
        assert_eq!(labels, ["1", "2"]);
    }

    #[test]
    fn letters_count_on_and_other_labels_are_kept() {
        assert_eq!(next_label("A"), "B");
        assert_eq!(next_label("y"), "z");
        assert_eq!(next_label("G3"), "G3");
        assert_eq!(next_label("9"), "10");
    }

    #[test]
    fn a_guide_previews_out_to_the_cursor() {
        let doc = Document::default();
        let mut command = super::Guide::default();
        let mut doc_mut = Document::default();
        command.step(&mut doc_mut, None);
        command.step(&mut doc_mut, Some(crate::Answer::Point([0.0; 3])));
        let live = crate::Live {
            cursor: Some([10.0, 5.0, 0.0]),
            ..crate::Live::default()
        };
        assert_eq!(command.preview(&doc, &live).len(), 1);
    }
}

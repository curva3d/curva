//! The `SetStyleField` command: sets the value of an own field on a style. The objects of that
//! style show it when they have no value of their own; an empty value clears it.

use super::set_document_user_text::typed_text;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

/// The kinds of style that can hold field values, as the style lists name them.
const KINDS: [&str; 5] = ["wall", "column", "beam", "roof", "slab"];

/// `SetStyleField`: asks for a style's kind, its name, the field and the value, then sets it.
#[derive(Default)]
pub struct SetStyleField {
    kind: Option<String>,
    style: Option<String>,
    field: Option<String>,
}

/// A typed name: the text without its spaces around it, or nothing when it is empty.
fn name(answer: Option<Answer>) -> Option<String> {
    match answer {
        Some(Answer::Path(text)) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        _ => None,
    }
}

/// A prompt for one word, which must not be empty.
fn ask(key: &'static str, allow_empty: bool) -> Step {
    Step::Ask(Request {
        allow_empty,
        ..Request::new(key, Kind::Path)
    })
}

impl Command for SetStyleField {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(kind) = self.kind.clone() else {
            return match name(answer) {
                Some(kind) if KINDS.contains(&kind.as_str()) => {
                    self.kind = Some(kind);
                    ask("prompt.setstylefield.style", false)
                }
                Some(_) => Step::Done(Some(Message::new("done.setstylefield.kind"))),
                None => ask("prompt.setstylefield.kind", false),
            };
        };
        let Some(style) = self.style.clone() else {
            return match name(answer) {
                Some(style) => {
                    self.style = Some(style);
                    ask("prompt.setstylefield.field", false)
                }
                None => ask("prompt.setstylefield.style", false),
            };
        };
        let Some(field) = self.field.clone() else {
            return match name(answer) {
                Some(field) => {
                    self.field = Some(field);
                    ask("prompt.setstylefield.value", true)
                }
                None => ask("prompt.setstylefield.field", false),
            };
        };
        let value = typed_text(answer);
        let cleared = value.is_empty();
        let set = doc.set_style_field(&kind, &style, &field, (!cleared).then_some(value.as_str()));
        match set {
            Ok(()) if cleared => Step::Done(Some(Message::with(
                "done.setstylefield.removed",
                vec![field, style],
            ))),
            Ok(()) => Step::Done(Some(Message::with(
                "done.setstylefield",
                vec![field, style],
            ))),
            Err(why) => Step::Done(Some(Message::with("done.setstylefield.failed", vec![why]))),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::ObjectStyle;
    use curva_document::own_fields::{FieldDef, Kind as FieldKind};
    use std::collections::BTreeMap;

    fn model() -> Document {
        let mut doc = Document::default();
        doc.add_own_field(FieldDef {
            id: 0,
            name: "Finish".into(),
            category: String::new(),
            kind: FieldKind::Text,
            objects: Vec::new(),
            default: None,
        })
        .unwrap();
        doc.add_object_style(ObjectStyle {
            kind: "wall".into(),
            name: "Basic".into(),
            sizes: Vec::new(),
            layers: Vec::new(),
            next_layer_id: 0,
            values: BTreeMap::new(),
            extra: BTreeMap::new(),
        });
        doc
    }

    #[test]
    fn a_value_is_set_on_a_style_and_an_empty_one_clears_it() {
        let mut doc = model();
        run(
            &mut doc,
            &["SetStyleField", "wall", "Basic", "Finish", "Ash"],
        );
        assert_eq!(doc.object_styles()[0].values.len(), 1);
        run(
            &mut doc,
            &["SetStyleField", "wall", "Basic", "Finish", "\"\""],
        );
        assert!(doc.object_styles()[0].values.is_empty());
    }

    #[test]
    fn an_unknown_kind_or_style_is_refused_with_a_message() {
        let mut doc = model();
        run(
            &mut doc,
            &["SetStyleField", "door", "Basic", "Finish", "Ash"],
        );
        assert!(doc.object_styles()[0].values.is_empty());
        run(
            &mut doc,
            &["SetStyleField", "wall", "Missing", "Finish", "Ash"],
        );
        assert!(doc.object_styles()[0].values.is_empty());
    }
}

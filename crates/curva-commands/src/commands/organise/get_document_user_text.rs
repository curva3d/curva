//! The `GetDocumentUserText` command.

use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::document_id::DOCUMENT_ID_KEY;

/// `GetDocumentUserText`: shows the text kept with the file under a key; Enter alone lists
/// every key that is not hidden (hidden keys start with a full stop, as in Rhino).
#[derive(Default)]
pub struct GetDocumentUserText;

impl Command for GetDocumentUserText {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let text = &doc.state().document_text;
        // The document's own id is kept in the text but is never shown, even when it is named.
        if let Some(Answer::Path(key)) = &answer {
            if key.trim() == DOCUMENT_ID_KEY {
                return Step::Done(Some(Message::with(
                    "done.getdocumentusertext.missing",
                    vec![key.trim().to_owned()],
                )));
            }
        }
        match answer {
            Some(Answer::Path(key)) if !key.trim().is_empty() => match text.get(key.trim()) {
                Some(value) => Step::Done(Some(Message::with(
                    "done.getdocumentusertext",
                    vec![format!("{} = {value}", key.trim())],
                ))),
                None => Step::Done(Some(Message::with(
                    "done.getdocumentusertext.missing",
                    vec![key.trim().to_owned()],
                ))),
            },
            Some(Answer::Empty) => {
                let shown: Vec<String> = text
                    .iter()
                    .filter(|(k, _)| !k.starts_with('.'))
                    .map(|(k, v)| format!("{k} = {v}"))
                    .collect();
                if shown.is_empty() {
                    return Step::Done(Some(Message::new("done.getdocumentusertext.none")));
                }
                Step::Done(Some(Message::with(
                    "done.getdocumentusertext",
                    vec![shown.join("; ")],
                )))
            }
            _ => Step::Ask(Request {
                allow_empty: true,
                ..Request::new("prompt.getdocumentusertext.key", Kind::Path)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_document_id_is_not_shown_even_when_it_is_named() {
        let mut doc = Document::default();
        let step = GetDocumentUserText.step(&mut doc, Some(Answer::Path(DOCUMENT_ID_KEY.into())));
        let Step::Done(Some(message)) = step else {
            panic!("the command should finish");
        };
        assert_eq!(message.key, "done.getdocumentusertext.missing");
        assert!(
            !message
                .args
                .iter()
                .any(|arg| arg.contains(doc.document_id()))
        );
    }

    #[test]
    fn a_listing_shows_no_hidden_key_so_a_new_model_lists_none() {
        let mut doc = Document::default();
        let step = GetDocumentUserText.step(&mut doc, Some(Answer::Empty));
        let Step::Done(Some(message)) = step else {
            panic!("the command should finish");
        };
        assert_eq!(message.key, "done.getdocumentusertext.none");
    }
}

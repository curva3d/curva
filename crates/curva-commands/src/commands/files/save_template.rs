//! `SaveAsTemplate`: keeps the model's set-up as a file template, which `New` then offers. Asks for
//! its name, whether the objects go along, and before it takes another one's place.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Panel, Request, Step};
use curva_document::{Document, file_templates};
use std::path::PathBuf;

const WITHOUT: &str = "WithoutObjects";
const WITH: &str = "WithObjects";
const YES: &str = "Yes";
const NO: &str = "No";

/// The running command.
#[derive(Default)]
pub struct SaveAsTemplate {
    /// Its name and file, once given.
    to: Option<(String, PathBuf)>,
    /// Whether the objects go along, once answered.
    with_objects: Option<bool>,
}

impl SaveAsTemplate {
    /// The name's file, or why it cannot be used.
    fn name(&mut self, name: &str) -> Step {
        let name = name.trim();
        let failed = |key, name: &str| Step::Failed(Message::with(key, vec![name.to_owned()]));
        if name.is_empty() {
            return Step::Failed(Message::new("error.template_no_name"));
        }
        if file_templates::is_built_in(name) {
            return failed("error.template_built_in", name);
        }
        let Some(file) = file_templates::file_of(name, file_templates::folder().as_deref()) else {
            return failed("error.template_no_folder", name);
        };
        self.to = Some((name.to_owned(), file));
        Step::Ask(Request {
            options: vec![WITHOUT, WITH],
            allow_empty: true,
            ..Request::new("prompt.template_objects", Kind::Choice)
        })
    }

    fn save(&self, doc: &Document) -> Step {
        let (Some((name, file)), Some(with_objects)) = (&self.to, self.with_objects) else {
            return unexpected();
        };
        match file_templates::save_template(doc, file, with_objects) {
            Ok(()) => Step::Done(Some(Message::with(
                "done.save_template",
                vec![name.clone()],
            ))),
            Err(error) => Step::Failed(super::save::save_failed(&error)),
        }
    }
}

impl Command for SaveAsTemplate {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let with = matches!(answer, Some(Answer::Option(WITH)));
        match (answer, &self.to, self.with_objects) {
            (None, ..) => Step::Ask(Request {
                panel: Some(Panel::SaveTemplate),
                ..Request::new("prompt.template_name", Kind::Path)
            }),
            (Some(Answer::Path(name)), None, _) => self.name(&name),
            (Some(Answer::Empty | Answer::Option(WITHOUT | WITH)), Some((name, file)), None) => {
                let question = Message::with("prompt.template_replace", vec![name.clone()]);
                let taken = file.exists();
                self.with_objects = Some(with);
                if taken {
                    return Step::Ask(Request {
                        prompt: question,
                        options: vec![YES, NO],
                        ..Request::new("prompt.template_replace", Kind::Choice)
                    });
                }
                self.save(doc)
            }
            (Some(Answer::Option(YES)), Some(_), Some(_)) => self.save(doc),
            (Some(Answer::Option(NO)), Some((name, _)), Some(_)) => Step::Done(Some(
                Message::with("note.template_kept", vec![name.clone()]),
            )),
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, file_templates};

    #[test]
    fn saves_without_the_objects_unless_asked_and_asks_before_replacing() {
        let folder = std::env::temp_dir().join(format!("curva-template-of-{}", std::process::id()));
        let file = folder.join("office.curva");
        let typed = file.display().to_string();
        let mut doc = Document::default();
        doc.add_layer("Office".to_owned());
        let held = || Document::open(&file).unwrap().state().objects.len();
        run(
            &mut doc,
            &["line", "0,0", "1,0", "SaveAsTemplate", &typed, ""],
        );
        assert_eq!(held(), 0);
        assert!(doc.path().is_none(), "the model does not save there");
        // The file is there now: No keeps it, Yes replaces it.
        let with = ["SaveAsTemplate", &typed, "WithObjects"];
        let asking = run(&mut doc, &with);
        assert!(asking.is_running());
        run(&mut doc, &[&with[..], &["No"]].concat());
        assert_eq!(held(), 0);
        run(&mut doc, &[&with[..], &["Yes"]].concat());
        assert_eq!(held(), 1);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_built_in_name_is_refused() {
        let mut doc = Document::default();
        let processor = run(&mut doc, &["SaveAsTemplate", file_templates::EMPTY]);
        assert!(!processor.is_running());
    }
}

//! `Save`: writes the model to its file, asking for a location the first time, and asking before
//! it overwrites a file that another window or program has changed since Curva read it.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::{DiskState, Document};
use std::path::{Path, PathBuf};

/// The running command.
#[derive(Default)]
pub struct Save {
    /// The file whose overwrite the user was asked about.
    target: Option<PathBuf>,
}

/// The path typed or chosen, given `.curva` when it has no extension: the Linux file dialog
/// does not add one, and a file without it is not known as a Curva model.
pub(super) fn curva_path(text: &str) -> PathBuf {
    let mut path = PathBuf::from(text.trim().trim_matches('"'));
    if path.extension().is_none() {
        path.set_extension(crate::CURVA_FILES.1[0]);
    }
    path
}

fn write(doc: &mut Document, path: &Path, note: &'static str) -> Step {
    match doc.save(path) {
        Ok(()) if note.is_empty() => Step::Done(Some(Message::with(
            "done.save",
            vec![path.display().to_string()],
        ))),
        Ok(()) => Step::Done(Some(Message::with(note, vec![path.display().to_string()]))),
        Err(error) => Step::Failed(save_failed(&error)),
    }
}

/// The message for a save that failed: the reason in plain words when it is one the user can act
/// on (a full disk, a read-only folder, a file in use, a lost network folder), and otherwise the
/// error's own words.
pub(crate) fn save_failed(error: &curva_document::FileError) -> Message {
    const REASONS: [&str; 4] = [
        curva_document::SAVE_DISK_FULL,
        curva_document::SAVE_READ_ONLY,
        curva_document::SAVE_IN_USE,
        curva_document::SAVE_NETWORK_LOST,
    ];
    match REASONS.iter().find(|reason| **reason == error.0) {
        Some(reason) => Message::new(reason),
        None => Message::with("error.file", vec![error.to_string()]),
    }
}

/// Saves the model to its own file while another command runs, without ending that command.
/// Returns `None` when the save needs a question first (no file yet, a file changed elsewhere, or
/// objects left out on opening); the save then waits until the command has ended.
pub fn save_beside_command(doc: &mut Document) -> Option<Result<Message, Message>> {
    let path = doc.path()?.to_path_buf();
    let needs_question = matches!(
        doc.disk_state(),
        Some(DiskState::Changed | DiskState::Missing)
    ) || doc.left_out_on_open();
    if needs_question {
        return None;
    }
    Some(match doc.save(&path) {
        Ok(()) => Ok(Message::with("done.save", vec![path.display().to_string()])),
        Err(error) => Err(save_failed(&error)),
    })
}

/// The question asked when the file on disk is not the one Curva last read or wrote. Save As is
/// first, so pressing Enter does not overwrite.
fn ask_changed() -> Step {
    let mut request = Request::new("prompt.save.changed", Kind::Choice);
    request.options = vec!["Save As", "Overwrite", "Cancel"];
    Step::Ask(request)
}

/// The question asked when some objects could not be read on opening: saving here would leave
/// them out for good. Save As is first.
fn ask_skipped() -> Step {
    let mut request = Request::new("prompt.save.skipped", Kind::Choice);
    request.options = vec!["Save As", "Save anyway", "Cancel"];
    Step::Ask(request)
}

impl Save {
    /// Saves to `path`. A model whose file was changed elsewhere asks first; one whose file is
    /// gone is written again, and the report says so.
    fn save_to(&mut self, doc: &mut Document, path: &Path) -> Step {
        let same_file = doc.path() == Some(path);
        match doc.disk_state() {
            Some(DiskState::Changed) if same_file => {
                self.target = Some(path.to_path_buf());
                ask_changed()
            }
            Some(DiskState::Missing) if same_file => write(doc, path, "done.save.recreated"),
            _ if same_file && doc.left_out_on_open() => {
                self.target = Some(path.to_path_buf());
                ask_skipped()
            }
            _ => write(doc, path, ""),
        }
    }
}

impl Command for Save {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => match doc.path().map(Path::to_path_buf) {
                Some(path) => self.save_to(doc, &path),
                None => Step::Ask(Request::file_to_save(
                    "prompt.save.path",
                    doc.formats().saving(),
                    crate::commands::files::import_export::model_name(doc),
                )),
            },
            Some(Answer::Path(text)) => self.save_to(doc, &curva_path(&text)),
            Some(Answer::Option("Overwrite" | "Save anyway")) => match self.target.take() {
                Some(path) => write(doc, &path, ""),
                None => unexpected(),
            },
            Some(Answer::Option("Save As")) => Step::Ask(Request::file_to_save(
                "prompt.save.path",
                doc.formats().saving(),
                crate::commands::files::import_export::model_name(doc),
            )),
            Some(Answer::Option("Cancel")) => Step::Done(Some(Message::new("done.save.cancelled"))),
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_save_that_failed_for_a_reason_the_user_can_act_on_says_so_in_plain_words() {
        use crate::Message;
        let disk = curva_document::FileError(curva_document::SAVE_DISK_FULL.to_owned());
        assert_eq!(
            super::save_failed(&disk),
            Message::new(curva_document::SAVE_DISK_FULL)
        );
        let other = curva_document::FileError("Permission to rename denied by a rule".to_owned());
        assert_eq!(
            super::save_failed(&other),
            Message::with("error.file", vec![other.0.clone()])
        );
    }

    #[test]
    fn a_name_without_an_extension_is_saved_as_a_curva_file() {
        assert_eq!(
            super::curva_path("/home/me/plane glitch"),
            std::path::PathBuf::from("/home/me/plane glitch.curva")
        );
        assert_eq!(
            super::curva_path("model.3dm"),
            std::path::PathBuf::from("model.3dm")
        );
    }

    #[test]
    fn saving_beside_a_running_command_keeps_the_command_running() {
        let folder = std::env::temp_dir().join(format!("curva-save-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let mut doc = Document::default();
        doc.save(&path).unwrap();
        // A line with its first point typed is still running.
        let mut processor = run(&mut doc, &["line", "0,0"]);
        assert!(processor.is_running());
        let saved = super::save_beside_command(&mut doc);
        assert_eq!(
            saved,
            Some(Ok(crate::Message::with(
                "done.save",
                vec![path.display().to_string()]
            )))
        );
        assert!(processor.is_running(), "the save must not end the line");
        processor.submit(&mut doc, "1,0");
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn saving_beside_a_command_waits_for_a_model_with_no_file() {
        let mut doc = Document::default();
        assert_eq!(super::save_beside_command(&mut doc), None);
    }

    #[test]
    fn asks_once_then_saves_to_the_same_place() {
        let folder = std::env::temp_dir().join(format!("curva-save-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let typed = path.display().to_string();
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["line", "0,0", "1,0", "save", &typed]);
        assert!(path.exists());
        std::fs::remove_file(&path).unwrap();
        processor.submit(&mut doc, "save");
        assert!(!processor.is_running());
        assert!(path.exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_changed_elsewhere_is_asked_about_and_kept_until_answered() {
        let folder =
            std::env::temp_dir().join(format!("curva-save-changed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let mut doc = Document::default();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.save(&path).unwrap();
        // Another window or program changes the file after this model saved it.
        std::fs::write(&path, b"someone else's work").unwrap();
        let mut processor = run(&mut doc, &["save"]);
        assert!(processor.is_running(), "the question is still open");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            b"someone else's work",
            "nothing is overwritten before the user answers"
        );
        processor.submit(&mut doc, "Cancel");
        assert!(!processor.is_running());
        assert_eq!(std::fs::read(&path).unwrap(), b"someone else's work");
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A model that opened with an object left out asks before its first save, Save As first;
    /// Cancel keeps the file as it was, and nothing is written until the user answers.
    #[test]
    fn a_model_with_an_object_left_out_asks_before_its_first_save() {
        let folder =
            std::env::temp_dir().join(format!("curva-save-skipped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let mut doc = Document::default();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.add(curva_kernel::Curve::line([0.0; 3], [2.0, 0.0, 0.0]).unwrap());
        // The file as plain JSON, with its second object damaged.
        let mut json = serde_json::json!({
            "format": "curva-first-slice",
            "version": 1,
            "state": serde_json::to_value(doc.state()).unwrap(),
            "views": [],
            "cplanes": [],
            "styles": [],
        });
        json["state"]["objects"][1]["id"] = serde_json::json!("not a number");
        std::fs::write(&path, json.to_string()).unwrap();
        let before = std::fs::read(&path).unwrap();

        let mut opened = Document::open(&path).unwrap();
        assert_eq!(opened.skipped_on_open().len(), 1);
        let mut processor = run(&mut opened, &["save"]);
        assert!(processor.is_running(), "the question is still open");
        assert_eq!(
            std::fs::read(&path).unwrap(),
            before,
            "nothing is written before the answer"
        );
        processor.submit(&mut opened, "Cancel");
        assert!(!processor.is_running());
        assert_eq!(
            std::fs::read(&path).unwrap(),
            before,
            "Cancel keeps the file"
        );
        let _ = std::fs::remove_dir_all(&folder);
    }
}

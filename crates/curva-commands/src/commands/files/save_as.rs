//! `SaveAs`, as in Rhino: writes the model to a new file, which it then saves to. A format that
//! only exports (a drawing, a mesh) gets the file `Export` writes, and the model keeps its path.

use crate::commands::files::import_export::Export;
use crate::commands::unexpected;
use crate::{Answer, Command, Message, Request, Step};
use curva_document::Document;

/// The running command.
#[derive(Default)]
pub struct SaveAs {
    /// The export of a format that only exports, once its path is given: a meshing format asks
    /// for its mesh settings first, so the answers that follow go to it.
    exporting: Option<Export>,
}

impl Command for SaveAs {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if let Some(export) = self.exporting.as_mut() {
            return export.step(doc, answer);
        }
        match answer {
            None => Step::Ask(Request::file_to_save(
                "prompt.save.path",
                doc.formats().saving(),
                crate::commands::files::import_export::model_name(doc),
            )),
            Some(Answer::Path(text)) => {
                let path = super::save::curva_path(&text);
                let saver = doc.formats().of(&path).and_then(|f| f.save);
                let exports = doc.formats().of(&path).is_some();
                if let Some(save) = saver {
                    return match save(doc, &path, &path.display().to_string()) {
                        Ok(done) => Step::Done(Some(Message::with(done.key, done.args))),
                        Err(error) => Step::Failed(Message::with("error.file", vec![error])),
                    };
                }
                if exports {
                    // The writer Export uses for the format (DXF, DWG, STL, ...), so the file is
                    // what Export writes; a format that cannot be written is refused there.
                    let mut export = Export::default();
                    let step = export.step(doc, Some(Answer::Path(text)));
                    self.exporting = Some(export);
                    return step;
                }
                match doc.save(&path) {
                    Ok(()) => Step::Done(Some(Message::with(
                        "done.save",
                        vec![path.display().to_string()],
                    ))),
                    Err(error) => {
                        Step::Failed(Message::with("error.file", vec![error.to_string()]))
                    }
                }
            }
            Some(_) => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn asks_for_a_name_even_when_the_model_has_a_file() {
        let folder = std::env::temp_dir().join(format!("curva-saveas-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (first, second) = (folder.join("a.curva"), folder.join("b.curva"));
        let mut doc = Document::default();
        doc.save(&first).unwrap();
        let processor = run(&mut doc, &["saveas", second.to_str().unwrap()]);
        assert!(!processor.is_running());
        assert!(second.exists());
        assert_eq!(doc.path(), Some(second.as_path()));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn saveas_to_dxf_or_dwg_writes_the_drawing_as_export_does() {
        let folder = std::env::temp_dir().join(format!("curva-saveas-cad-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let curva = folder.join("model.curva");
        let mut doc = Document::default();
        doc.save(&curva).unwrap();
        run(&mut doc, &["line", "0,0", "5,0"]);
        for name in ["plan.dxf", "plan.dwg"] {
            let file = folder.join(name);
            let mut saveas = run(&mut doc, &["saveas", file.to_str().unwrap()]);
            if name.ends_with(".dwg") {
                // A DWG asks its AutoCAD version: Enter keeps the default.
                saveas.submit(&mut doc, "");
            }
            let bytes = std::fs::read(&file).unwrap();
            let head = String::from_utf8_lossy(&bytes[..bytes.len().min(32)]).into_owned();
            if name.ends_with(".dxf") {
                assert!(
                    head.starts_with("  0") && head.contains("SECTION"),
                    "{name}: {head:?}"
                );
            } else {
                assert!(bytes.starts_with(b"AC10"), "{name}: {head:?}");
            }
            assert_eq!(
                doc.path(),
                Some(curva.as_path()),
                "the model keeps its own file"
            );
            // The drawing did not save the model: its own file still lacks the line, and the
            // model in memory keeps it, so the model stays unsaved.
            let own = Document::open(&curva).unwrap();
            assert!(
                own.state().objects.is_empty(),
                "{name}: the model's own file was written"
            );
            assert_eq!(
                doc.state().objects.len(),
                1,
                "{name}: the model lost its line"
            );
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
}

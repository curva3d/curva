//! `TableExport`: a placed table written to a CSV file (spec `visualarq-documentation.md` §2,
//! `TableExport`). The table's own lines are written, so the values are the ones the table shows.
//! It takes the same save pattern as `Export`; a cancelled or failed export changes nothing.

use crate::commands::ask_objects;
use crate::{Answer, Command, Message, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::spaces::{CsvStyle, TABLE_KEY, table_csv};
use std::path::{Path, PathBuf};

/// The table's text, or `None` when the object is not a placed table.
fn table_text(doc: &Document, id: u64) -> Option<String> {
    doc.state()
        .objects
        .iter()
        .find(|o| o.id == id && o.user_text.contains_key(TABLE_KEY))
        .and_then(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
            _ => None,
        })
}

/// A path as typed, with the quotes a pasted one may have, and `.csv` when none is given.
fn typed(text: &str) -> PathBuf {
    let mut path = PathBuf::from(text.trim().trim_matches('"'));
    if path.extension().is_none() {
        path.set_extension("csv");
    }
    path
}

/// `TableExport`: a table picked, then a file to write its CSV to.
#[derive(Default)]
pub struct TableExport {
    table: Option<u64>,
}

impl Command for TableExport {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => ask_objects("prompt.table.export.table"),
            Some(Answer::Objects(list)) if self.table.is_none() => {
                let Some(&id) = list.first() else {
                    return ask_objects("prompt.table.export.table");
                };
                if table_text(doc, id).is_none() {
                    return Step::Failed(Message::new("error.table.export_not_a_table"));
                }
                self.table = Some(id);
                Step::Ask(Request::file_to_save(
                    "prompt.table.export.path",
                    doc.formats().exporting(),
                    Some("table".to_owned()),
                ))
            }
            Some(Answer::Path(text)) => match self.table.and_then(|id| table_text(doc, id)) {
                Some(content) => write(&content, &typed(&text)),
                None => Step::Failed(Message::new("error.table.export_not_a_table")),
            },
            // The save dialog was cancelled: nothing is written and the model is unchanged.
            Some(Answer::Empty) => Step::Done(Some(Message::new("done.table.export_cancelled"))),
            Some(_) => Step::Failed(Message::new("error.table.export_not_a_table")),
        }
    }
}

/// Writes the CSV of `content` to `path`. A failure says why; nothing in the model changes.
fn write(content: &str, path: &Path) -> Step {
    let (csv, notice) = table_csv(content, CsvStyle::default());
    match std::fs::write(path, csv) {
        Ok(()) => Step::Done(Some(match notice {
            Some(_) => Message::with(
                "done.table.export_written_semicolon",
                vec![path.display().to_string()],
            ),
            None => Message::with(
                "done.table.export_written",
                vec![path.display().to_string()],
            ),
        })),
        Err(error) => Step::Failed(Message::with("error.file", vec![error.to_string()])),
    }
}

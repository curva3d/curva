//! `ExportTable`: a placed table written to a CSV file. Its cells are the drawn table's cells, read
//! by the same document code (`schedule::table_csv`): the heading is kept, and the totals line is
//! left out, since it is a line of the drawing and not one of the list.

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, FileFormat, Message, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::schedule::{TABLE_KEY, table_csv};
use std::path::PathBuf;

/// The format the save dialog offers.
const CSV: FileFormat = ("files.csv", &["csv"]);

/// `ExportTable`.
#[derive(Default)]
pub struct ExportTable {
    /// The table picked, by id, while its file is asked for.
    table: Option<u64>,
}

impl Command for ExportTable {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => ask_objects("prompt.table.export.table"),
            Some(Answer::Objects(list)) if self.table.is_none() => {
                let Some(&id) = list.first() else {
                    return ask_objects("prompt.table.export.table");
                };
                if !is_table(doc, id) {
                    return Step::Failed(Message::new("error.table.export_not_a_table"));
                }
                self.table = Some(id);
                Step::Ask(Request::file_to_save(
                    "prompt.table.export.path",
                    vec![CSV],
                    None,
                ))
            }
            Some(Answer::Path(text)) => match self.table.take() {
                Some(id) => write(doc, id, &text),
                None => unexpected(),
            },
            Some(_) => unexpected(),
        }
    }
}

/// Whether the object with `id` is a placed table: a text carrying the table mark.
fn is_table(doc: &Document, id: u64) -> bool {
    doc.state().objects.iter().any(|object| {
        object.id == id
            && matches!(object.shape, Shape::Annotation(Annotation::Text(_)))
            && object.user_text.contains_key(TABLE_KEY)
    })
}

/// The table `id` written to the file typed, with `.csv` added when it has no extension.
fn write(doc: &Document, id: u64, text: &str) -> Step {
    let not_a_table = || Step::Failed(Message::new("error.table.export_not_a_table"));
    let mut path = PathBuf::from(text.trim().trim_matches('"'));
    if path.extension().is_none() {
        path.set_extension("csv");
    }
    let Some(marks) = doc
        .state()
        .objects
        .iter()
        .find(|object| object.id == id)
        .map(|object| object.user_text.clone())
    else {
        return not_a_table();
    };
    let Some(csv) = table_csv(doc, &marks) else {
        return not_a_table();
    };
    match std::fs::write(&path, csv) {
        Ok(()) => Step::Done(Some(Message::with(
            "done.table.export_written",
            vec![path.display().to_string()],
        ))),
        Err(error) => Step::Failed(Message::with("error.file", vec![error.to_string()])),
    }
}

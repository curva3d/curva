//! `TableExport`, also called `ExportTable`: a placed table written to a CSV file. Its cells are the drawn table's cells, read
//! by the same document code (`schedule::table_csv_with`): the heading is kept, and the totals line
//! is left out, since it is a line of the drawing and not one of the list. After the table, three
//! choices are asked (Separator, Decimal, Units), each remembered for the session; then the save
//! dialog. A cancelled or failed export changes nothing in the model and says why.

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, FileFormat, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::schedule::{CsvStyle, TABLE_KEY, table_csv_with};
use std::path::PathBuf;

/// The format the save dialog offers.
const CSV: FileFormat = ("files.csv", &["csv"]);

/// The separators offered, in the order the remembered index counts them.
const SEPARATORS: [&str; 3] = ["Comma", "Semicolon", "Tab"];
/// The decimal marks offered.
const DECIMALS: [&str; 2] = ["Point", "Comma"];
/// Whether the unit stays on area values.
const UNITS: [&str; 2] = ["WithUnits", "NumbersOnly"];

const SEPARATOR_KEY: &str = "table.csv.separator";
const DECIMAL_KEY: &str = "table.csv.decimal";
const UNITS_KEY: &str = "table.csv.units";

/// The choice being asked, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Asking {
    #[default]
    Nothing,
    Separator,
    Decimal,
    Units,
}

/// `TableExport`: a table picked, its three choices, then a file to write its CSV to.
#[derive(Default)]
pub struct TableExport {
    /// The table picked, by id, while its choices and file are asked.
    table: Option<u64>,
    asking: Asking,
}

/// The index remembered for a choice, Enter keeping it; the first word when none is remembered.
fn remembered(doc: &Document, key: &str, words: &[&str]) -> usize {
    doc.remembered(key)
        .map_or(0, |v| v as usize)
        .min(words.len() - 1)
}

/// The CSV style the remembered choices give.
fn style(doc: &Document) -> CsvStyle {
    CsvStyle {
        separator: match remembered(doc, SEPARATOR_KEY, &SEPARATORS) {
            1 => ';',
            2 => '\t',
            _ => ',',
        },
        decimal_comma: remembered(doc, DECIMAL_KEY, &DECIMALS) == 1,
        with_units: remembered(doc, UNITS_KEY, &UNITS) == 0,
    }
}

/// A choice question: its words, and Enter keeps the remembered one.
fn choice(prompt: &'static str, words: &[&'static str]) -> Step {
    let mut ask = Request::new(prompt, Kind::Choice);
    ask.allow_empty = true;
    ask.options = words.to_vec();
    Step::Ask(ask)
}

impl TableExport {
    /// The next question after a choice, or the save dialog after the last one.
    fn after(&mut self, doc: &mut Document, answered: Asking, index: Option<usize>) -> Step {
        match (answered, index) {
            (Asking::Separator, Some(i)) => doc.remember(SEPARATOR_KEY, i as f64),
            (Asking::Decimal, Some(i)) => doc.remember(DECIMAL_KEY, i as f64),
            (Asking::Units, Some(i)) => doc.remember(UNITS_KEY, i as f64),
            (_, None) => {}
            (Asking::Nothing, _) => return unexpected(),
        }
        match answered {
            Asking::Separator => {
                self.asking = Asking::Decimal;
                choice("prompt.table.export.decimal", &DECIMALS)
            }
            Asking::Decimal => {
                self.asking = Asking::Units;
                choice("prompt.table.export.units", &UNITS)
            }
            Asking::Units | Asking::Nothing => {
                self.asking = Asking::Nothing;
                Step::Ask(Request::file_to_save(
                    "prompt.table.export.path",
                    vec![CSV],
                    None,
                ))
            }
        }
    }
}

impl Command for TableExport {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.asking, answer) {
            (_, None) => ask_objects("prompt.table.export.table"),
            (Asking::Nothing, Some(Answer::Objects(list))) if self.table.is_none() => {
                let Some(&id) = list.first() else {
                    return ask_objects("prompt.table.export.table");
                };
                if !is_table(doc, id) {
                    return Step::Failed(Message::new("error.table.export_not_a_table"));
                }
                self.table = Some(id);
                self.asking = Asking::Separator;
                choice("prompt.table.export.separator", &SEPARATORS)
            }
            (asking @ (Asking::Separator | Asking::Decimal | Asking::Units), Some(answer)) => {
                let words: &[&'static str] = match asking {
                    Asking::Separator => &SEPARATORS,
                    Asking::Decimal => &DECIMALS,
                    _ => &UNITS,
                };
                match answer {
                    Answer::Option(word) => match words.iter().position(|w| *w == word) {
                        Some(i) => self.after(doc, asking, Some(i)),
                        None => unexpected(),
                    },
                    Answer::Empty => self.after(doc, asking, None),
                    _ => unexpected(),
                }
            }
            (Asking::Nothing, Some(Answer::Path(text))) => match self.table.take() {
                Some(id) => write(doc, id, &text, style(doc)),
                None => unexpected(),
            },
            // The save dialog was cancelled: nothing is written and the model is unchanged.
            (Asking::Nothing, Some(Answer::Empty)) => {
                self.table = None;
                Step::Done(Some(Message::new("done.table.export_cancelled")))
            }
            (Asking::Nothing, Some(_)) => unexpected(),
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

/// The table `id` written to the file typed, with `.csv` added when it has no extension, in the
/// style the choices give. A failure says why; nothing in the model changes.
fn write(doc: &Document, id: u64, text: &str, style: CsvStyle) -> Step {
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
    let Some((csv, notice)) = table_csv_with(doc, &marks, style) else {
        return not_a_table();
    };
    match std::fs::write(&path, csv) {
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

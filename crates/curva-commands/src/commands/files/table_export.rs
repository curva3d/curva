//! `TableExport`: a placed table written to a CSV file (spec `visualarq-documentation.md` §2,
//! `TableExport`). The table's own lines are written, so the values are the ones the table shows.
//! After the table, three choices are asked (Separator, Decimal, Units), each remembered for the
//! session as the Version option of `Export` is; then the save dialog. A cancelled or failed
//! export changes nothing in the model and says why.

use crate::commands::{ask_objects, unexpected};
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::schedule::{self, FIELDS_KEY, SCHEDULE_KEY};
use curva_document::schedule_csv::schedule_csv;
use curva_document::spaces::{CsvStyle, HEADING_KEY, TABLE_KEY, table_csv};
use std::path::{Path, PathBuf};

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

/// A path as typed, with the quotes a pasted one may have, and `.csv` when none is given.
fn typed(text: &str) -> PathBuf {
    let mut path = PathBuf::from(text.trim().trim_matches('"'));
    if path.extension().is_none() {
        path.set_extension("csv");
    }
    path
}

/// A choice question: its words, and Enter keeps the remembered one.
fn choice(prompt: &'static str, words: &[&'static str]) -> Step {
    let mut ask = Request::new(prompt, Kind::Choice);
    ask.allow_empty = true;
    ask.options = words.to_vec();
    Step::Ask(ask)
}

/// `TableExport`: a table picked, its three choices, then a file to write its CSV to.
#[derive(Default)]
pub struct TableExport {
    table: Option<u64>,
    asking: Asking,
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
                    doc.formats().exporting(),
                    Some("table".to_owned()),
                ))
            }
        }
    }
}

impl Command for TableExport {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.asking, answer) {
            (Asking::Nothing, None) if self.table.is_none() => {
                // A single selected table is the one to write; none or several are asked for.
                let selected = doc.selection();
                match selected.as_slice() {
                    [id] if table_text(doc, *id).is_some() => {
                        self.table = Some(*id);
                        self.asking = Asking::Separator;
                        choice("prompt.table.export.separator", &SEPARATORS)
                    }
                    _ => ask_objects("prompt.table.export.table"),
                }
            }
            (_, None) => ask_objects("prompt.table.export.table"),
            (Asking::Nothing, Some(Answer::Objects(list))) if self.table.is_none() => {
                let Some(&id) = list.first() else {
                    return ask_objects("prompt.table.export.table");
                };
                if table_text(doc, id).is_none() {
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
            (Asking::Nothing, Some(Answer::Path(text))) => {
                match self.table.and_then(|id| table_text(doc, id)) {
                    Some(content) => {
                        write(&content, &typed(&text), style(doc), form(doc, self.table))
                    }
                    None => Step::Failed(Message::new("error.table.export_not_a_table")),
                }
            }
            // The save dialog was cancelled: nothing is written and the model is unchanged.
            (Asking::Nothing, Some(Answer::Empty)) => {
                Step::Done(Some(Message::new("done.table.export_cancelled")))
            }
            (Asking::Nothing, Some(_)) => unexpected(),
        }
    }
}

/// Whether a table is a schedule, and whether its first line holds the column titles.
#[derive(Clone, Copy)]
struct Form {
    schedule: bool,
    heading: bool,
    totals: bool,
}

/// Writes the CSV of `content` to `path`. A failure says why; nothing in the model changes.
fn form(doc: &Document, id: Option<u64>) -> Form {
    let user_text = id.and_then(|id| doc.state().objects.iter().find(|o| o.id == id));
    let user_text = user_text.map(|o| &o.user_text);
    let schedule_name = user_text.and_then(|t| t.get(SCHEDULE_KEY));
    // The totals line is the table's last line when its columns have one: the export leaves it out.
    let totals = schedule_name.is_some_and(|name| {
        let list = user_text
            .and_then(|t| t.get(FIELDS_KEY))
            .map_or(schedule::default_fields(name), String::as_str);
        schedule::has_totals(doc, name, list)
    });
    Form {
        schedule: schedule_name.is_some(),
        heading: user_text.is_some_and(|t| t.get(HEADING_KEY).is_some_and(|v| v != "0")),
        totals,
    }
}
fn write(content: &str, path: &Path, style: CsvStyle, form: Form) -> Step {
    let (csv, notice) = if form.schedule {
        schedule_csv(content, form.heading, form.totals, style)
    } else {
        table_csv(content, style)
    };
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

//! `Revision`: adds a revision to the document's revision list (`doc_revisions.rs`), and ticks it for
//! the sheets: the chosen sheets when several are chosen, else the open sheet, else none. The date
//! is today's. Serpentine3D's command, as Rhino has none. Rows that older files kept on a sheet stay
//! as they are; nothing writes them now.

use super::super::organise::set_document_user_text::typed_text;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;
use curva_document::fields::{FieldContext, resolve};

/// The running command: the number or letter, then what changed.
#[derive(Default)]
pub struct Revision {
    number: Option<String>,
    description: Option<String>,
}

/// The mark after `last`: the next letter after a letter (`A` → `B`, `Z` → `AA`), the next
/// number keeping its width after a mark ending in digits (`P01` → `P02`), else `A`.
#[must_use]
pub fn next_mark(last: Option<&str>) -> String {
    let Some(last) = last.map(str::trim).filter(|l| !l.is_empty()) else {
        return "A".to_owned();
    };
    let digits = last.len() - last.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits > 0 {
        let (stem, number) = last.split_at(last.len() - digits);
        let next = number.parse::<u64>().map_or(1, |n| n + 1);
        return format!("{stem}{next:0digits$}");
    }
    let letters: Vec<char> = last.chars().collect();
    if letters.iter().all(char::is_ascii_uppercase) {
        // Counting in letters, as spreadsheets name columns.
        let mut value = letters
            .iter()
            .fold(0_u64, |v, c| v * 26 + u64::from(*c as u8 - b'A') + 1);
        value += 1;
        let mut mark = Vec::new();
        while value > 0 {
            value -= 1;
            #[allow(clippy::cast_possible_truncation)]
            mark.push(char::from(b'A' + (value % 26) as u8));
            value /= 26;
        }
        return mark.iter().rev().collect();
    }
    "A".to_owned()
}

impl Revision {
    fn suggested(doc: &Document) -> String {
        let last = doc.document_revisions().last().map(|r| r.number.clone());
        next_mark(last.as_deref())
    }
}

impl Command for Revision {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.number.clone(), answer) {
            (_, None) if self.number.is_none() => Step::Ask(Request {
                prompt: Message::with("prompt.revision.mark", vec![Self::suggested(doc)]),
                allow_empty: true,
                ..Request::new("prompt.revision.mark", Kind::Path)
            }),
            (None, Some(answer @ (Answer::Path(_) | Answer::Empty))) => {
                let typed = typed_text(Some(answer));
                let number = if typed.trim().is_empty() {
                    Self::suggested(doc)
                } else {
                    typed.trim().to_owned()
                };
                if doc.document_revisions().iter().any(|r| r.number == number) {
                    return Step::Failed(Message::with("error.docrevision_used", vec![number]));
                }
                self.number = Some(number);
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.revision.description", Kind::Path)
                })
            }
            (Some(_), Some(answer @ (Answer::Path(_) | Answer::Empty)))
                if self.description.is_none() =>
            {
                self.description = Some(typed_text(Some(answer)).trim().to_owned());
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.revision.sheets", Kind::Path)
                })
            }
            (Some(number), Some(answer @ (Answer::Path(_) | Answer::Empty))) => {
                let description = self.description.clone().unwrap_or_default();
                let all = typed_text(Some(answer)).trim().eq_ignore_ascii_case("all");
                let date = resolve(
                    "%<Date(\"yyyy-MM-dd\")>%",
                    doc.state(),
                    None,
                    &FieldContext::now(None),
                );
                if doc
                    .add_document_revision(&number, &date, description.trim())
                    .is_err()
                {
                    return Step::Failed(Message::with("error.docrevision_used", vec![number]));
                }
                // Every sheet when asked for all; else the chosen sheets when several are chosen,
                // else the open sheet, else none.
                let sheets: Vec<u64> = if all {
                    doc.layouts()
                        .iter()
                        .filter(|l| !l.is_template())
                        .map(|l| l.id)
                        .collect()
                } else {
                    let chosen = doc.chosen_sheets().to_vec();
                    if chosen.len() > 1 {
                        chosen
                    } else {
                        doc.space().into_iter().collect()
                    }
                };
                for sheet in &sheets {
                    let _ = doc.set_revision_ticked(*sheet, &number, true);
                }
                let message = if sheets.len() > 1 {
                    Message::with(
                        "done.revision_sheets",
                        vec![number.clone(), sheets.len().to_string()],
                    )
                } else {
                    Message::with("done.revision", vec![number.clone()])
                };
                Step::Done(Some(message))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::next_mark;
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn marks_count_on_in_letters_or_numbers() {
        assert_eq!(next_mark(None), "A");
        assert_eq!(next_mark(Some("A")), "B");
        assert_eq!(next_mark(Some("Z")), "AA");
        assert_eq!(next_mark(Some("P01")), "P02");
        assert_eq!(next_mark(Some("C09")), "C10");
        assert_eq!(next_mark(Some("3")), "4");
        assert_eq!(next_mark(Some("draft")), "A");
    }

    #[test]
    fn with_several_sheets_chosen_the_revision_is_ticked_on_each_only() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        let first = doc.layouts()[0].id;
        run(&mut doc, &["Layout", "", "0"]);
        let second = doc.layouts()[1].id;
        run(&mut doc, &["Layout", "", "0"]);
        doc.set_chosen_sheets(&[first, second]);
        run(&mut doc, &["Revision", "B", "Doors moved", ""]);
        assert_eq!(doc.document_revisions()[0].number, "B");
        for id in [first, second] {
            let shown = curva_document::revision_cloud::sheet_revision_rows(doc.state(), id);
            assert_eq!(shown.len(), 1);
        }
        assert!(
            curva_document::revision_cloud::sheet_revision_rows(doc.state(), doc.layouts()[2].id)
                .is_empty()
        );
    }

    #[test]
    fn a_revision_joins_the_list_and_is_ticked_on_the_open_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        run(&mut doc, &["Revision", "", "Issued for planning", ""]);
        run(&mut doc, &["Revision", "", "Doors moved", ""]);
        let list = doc.document_revisions();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].number, "A");
        assert_eq!(list[1].number, "B");
        assert_eq!(list[0].date.len(), 10, "today, as yyyy-MM-dd");
        assert_eq!(list[1].description, "Doors moved");
        let sheet = doc.layouts()[0].id;
        assert_eq!(
            curva_document::revision_cloud::sheet_latest(doc.state(), sheet)
                .map(|r| r.number.as_str()),
            Some("B")
        );
        assert_eq!(doc.layouts()[0].user_text["Revision"], "B");
    }

    #[test]
    fn a_revision_without_a_sheet_still_joins_the_list() {
        let mut doc = Document::default();
        run(&mut doc, &["Revision", "P01", "Note", ""]);
        assert_eq!(doc.document_revisions()[0].number, "P01");
        assert!(doc.layouts().is_empty());
    }
}

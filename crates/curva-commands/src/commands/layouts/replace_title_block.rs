//! `ReplaceTitleBlock`: puts a model block in place of the title block on the open sheet, or on every sheet. The
//! sheets' own fields stay where they are, so swapping back brings the first block back as it was.

use super::title_block::{Swap, swap_block, unknown_sheets};
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::Document;

const CURRENT: &str = "Current";
const ALL: &str = "All";

/// The running command: which sheets, then the block's name. A sheet whose old block cannot be told apart is asked
/// for by its group's name, as the Groups list names it.
#[derive(Default)]
pub struct ReplaceTitleBlock {
    all: Option<bool>,
    block: Option<String>,
    picks: Vec<(u64, u64)>,
    /// Sheets whose old block still needs a pick, in order.
    asking: Vec<u64>,
}

impl ReplaceTitleBlock {
    fn sheets(&self, doc: &Document, current: u64) -> Vec<u64> {
        if self.all == Some(true) {
            doc.layouts().iter().map(|l| l.id).collect()
        } else {
            vec![current]
        }
    }

    /// Asks for the next sheet that needs a pick, or does the swap when none is left.
    fn next(&mut self, doc: &mut Document, current: u64) -> Step {
        if let Some(&sheet) = self.asking.first() {
            let number = doc
                .layout(sheet)
                .and_then(|l| l.number().map(str::to_owned))
                .unwrap_or_else(|| sheet.to_string());
            return Step::Ask(Request {
                prompt: Message::with("prompt.replacetitleblock.pick", vec![number.clone()]),
                allow_empty: true,
                ..Request::new("prompt.replacetitleblock.pick", Kind::Path)
            });
        }
        let Some(block) = self.block.clone() else {
            return unexpected();
        };
        let sheets = self.sheets(doc, current);
        let Swap {
            swapped,
            left_out,
            unknown,
        } = swap_block(doc, &sheets, &block, &self.picks);
        Step::Done(Some(Message::with(
            "done.replace_titleblock",
            vec![
                swapped.to_string(),
                left_out.to_string(),
                unknown.len().to_string(),
            ],
        )))
    }
}

impl Command for ReplaceTitleBlock {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(current) = doc.space() else {
            return Step::Failed(Message::new("error.sheet_only"));
        };
        match (self.all, self.block.is_some(), answer) {
            (None, _, None) => Step::Ask(Request {
                options: vec![CURRENT, ALL],
                ..Request::new("prompt.replacetitleblock.sheets", Kind::Path)
            }),
            (None, _, Some(Answer::Option(choice))) => {
                self.all = Some(choice == ALL);
                Step::Ask(Request::new("prompt.replacetitleblock.block", Kind::Path))
            }
            (Some(_), false, Some(Answer::Path(name))) => {
                let name = name.trim().to_owned();
                if doc.definition_named(&name).is_none() {
                    return Step::Failed(Message::with(
                        "error.replacetitleblock_block",
                        vec![name],
                    ));
                }
                self.block = Some(name);
                let sheets = self.sheets(doc, current);
                self.asking = unknown_sheets(doc, &sheets);
                self.next(doc, current)
            }
            (Some(_), true, Some(answer @ (Answer::Path(_) | Answer::Empty))) => {
                let typed = match answer {
                    Answer::Path(text) => text,
                    _ => String::new(),
                };
                let sheet = self.asking.remove(0);
                let typed = typed.trim();
                if let Some(group) = doc.state().group_named(typed) {
                    self.picks.push((sheet, group));
                }
                self.next(doc, current)
            }
            _ => unexpected(),
        }
    }
}

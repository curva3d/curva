//! `Layout`: a new paper sheet, as Rhino 8's New Layout (spec `layouts.md` §1). Rhino asks in a
//! dialog; Curva asks for the paper size at the prompt, with the orientation as an option, and
//! opens the new sheet.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::layout_folders::NUMBER;
use curva_document::layouts::{PAPER_SIZES, PaperSize, PaperUnit};
use curva_document::{Document, Unit};

const PORTRAIT: &str = "Portrait";
const LANDSCAPE: &str = "Landscape";
const TITLE_BLOCK: &str = "TitleBlock";
const CUSTOM: &str = "Custom";
/// The option that sets the margins of the new sheet: top, right, bottom and left.
const MARGINS: &str = "Margins";

/// The sheet size a custom sheet is still waiting for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Awaiting {
    Width,
    Height,
    Margin,
}

/// The sides in the order the margins are asked: top, right, bottom, left.
const SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// The question for the margin at `index` of the new sheet, in its unit.
fn margin_request(doc: &Document, index: usize) -> Request {
    let unit = usual(doc).unit.symbol().to_owned();
    Request {
        prompt: Message::with("prompt.layout.margin", vec![SIDES[index].to_owned(), unit]),
        ..Request::new("prompt.layout.margin", Kind::Number)
    }
}

/// The paper sizes as option words: their names without spaces (`A3`, `ANSIB`, `ArchD`).
fn size_words() -> Vec<&'static str> {
    const WORDS: [&str; 15] = [
        "A4", "A3", "A2", "A1", "A0", "ANSIA", "ANSIB", "ANSIC", "ANSID", "ANSIE", "ArchA",
        "ArchB", "ArchC", "ArchD", "ArchE",
    ];
    WORDS.to_vec()
}

/// The sheet a model starts with: A3 for a metric model, ANSI B (11 × 17 in) for an imperial one.
pub fn usual_paper(doc: &Document) -> PaperSize {
    let imperial = matches!(doc.state().unit, Unit::Feet | Unit::Inches);
    let wanted = if imperial {
        PaperUnit::Inches
    } else {
        PaperUnit::Millimetres
    };
    let name = if imperial { "ANSI B" } else { "A3" };
    PAPER_SIZES
        .iter()
        .copied()
        .find(|p| p.name == name && p.unit == wanted)
        .unwrap_or(PAPER_SIZES[1])
}

/// The views of a sheet's details, by how many there are, in Rhino's places: one Top; four as
/// Top and Perspective above, Front and Right below.
const DETAIL_VIEWS: [&str; 4] = ["Top", "Perspective", "Front", "Right"];

/// How far the details sit in from the sheet's edges and from each other, in millimetres.
const DETAIL_MARGIN_MM: f64 = 10.0;

/// The running command.
pub struct Layout {
    landscape: bool,
    /// The paper chosen, while it asks how many details (Rhino's Detail Count, #687).
    paper: Option<PaperSize>,
    /// Whether the new sheet gets the standard border and title block (Curva's own option).
    title_block: bool,
    /// The number of details, once it is asked.
    details: Option<usize>,
    /// The custom size's width, once typed, and the value a custom size is waiting for.
    width: Option<f64>,
    awaiting: Option<Awaiting>,
    /// The margins the new sheet is to have, when they were set in this command.
    margins: Option<[f64; 4]>,
    /// The margins typed so far while they are asked.
    entered: Vec<f64>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            landscape: true,
            paper: None,
            title_block: false,
            details: None,
            width: None,
            awaiting: None,
            margins: None,
            entered: Vec::new(),
        }
    }
}

/// The height in millimetres a new sheet's title block takes at its bottom: the office block's real height when
/// one is set and in the model, else the built-in block's (36 mm, 31.75 mm on an inch sheet).
fn block_height_mm(doc: &Document, paper: PaperSize) -> f64 {
    if let Some((lo, hi)) = doc
        .default_title_block()
        .and_then(|name| super::title_block::block_extent(doc, name))
    {
        return (hi[1] - lo[1]) * paper.unit.millimetres();
    }
    if paper.unit == PaperUnit::Inches {
        36.0 * 6.25 * 25.4 / 180.0
    } else {
        36.0
    }
}

/// `count` details (up to four) on the open sheet `layout`, in a grid within its margins.
fn add_details(doc: &mut Document, layout: u64, count: usize, reserve_mm: f64) {
    let Some(sheet) = doc.layout(layout) else {
        return;
    };
    let [w, h] = sheet.size;
    let mm = sheet.unit.millimetres();
    // The details fill the sheet inside its own margins, and stay clear of a title block of `reserve_mm` at the
    // bottom, with the standard gap between them.
    let [top, right, bottom, left] = doc.sheet_margins(layout);
    let gap = DETAIL_MARGIN_MM / mm;
    let (x0, x1) = (left, w - right);
    let (y0, y1) = (bottom + reserve_mm / mm, h - top);
    let (columns, rows) = match count {
        0 => return,
        1 => (1, 1),
        2 => (2, 1),
        _ => (2, 2),
    };
    let cell = [
        (x1 - x0 - gap * (columns as f64 - 1.0)) / columns as f64,
        (y1 - y0 - gap * (rows as f64 - 1.0)) / rows as f64,
    ];
    for (i, view) in DETAIL_VIEWS.iter().take(count.min(4)).enumerate() {
        let (column, row) = (i % columns, i / columns);
        // Rows from the top of the sheet down.
        let x = x0 + column as f64 * (cell[0] + gap);
        let y = y1 - (row as f64 + 1.0) * cell[1] - row as f64 * gap;
        let a = [x, y, 0.0];
        let b = [x + cell[0], y + cell[1], 0.0];
        super::detail::framed_detail(doc, layout, a, b, view);
    }
}

/// A new sheet of `paper`, landscape or portrait, named Page 1, Page 2 and on as Rhino names new
/// layouts, with `details` details on it (up to four) and, if asked, the standard border and title
/// block. The sheet is open. Returns its id.
pub fn new_sheet(
    doc: &mut Document,
    paper: PaperSize,
    landscape: bool,
    details: usize,
    title_block: bool,
) -> u64 {
    let name = format!("Page {}", doc.layouts().len() + 1);
    let id = doc.add_layout(name, paper, landscape);
    // The next number in the series, as a sheet made by the Layout command gets.
    let number = doc.next_sheet_number();
    doc.set_layout_text(id, NUMBER, &number);
    doc.set_space(Some(id));
    add_details(doc, id, details);
    if title_block {
        super::title_block::add_standard(doc, id);
    }
    id
}

impl Layout {
    fn ask(&self) -> Step {
        let mut options = size_words();
        options.push(CUSTOM);
        options.push(MARGINS);
        options.push(if self.landscape { PORTRAIT } else { LANDSCAPE });
        options.push(TITLE_BLOCK);
        let labels = options
            .iter()
            .map(|word| {
                if *word == TITLE_BLOCK {
                    format!("{word}={}", if self.title_block { "Yes" } else { "No" })
                } else {
                    (*word).to_owned()
                }
            })
            .collect();
        Step::Ask(Request {
            options,
            option_labels: labels,
            allow_empty: true,
            ..Request::new("prompt.layout.size", Kind::Choice)
        })
    }

    /// Asks how many details the new sheet starts with, one by default, as Rhino does.
    fn ask_details(&mut self, paper: PaperSize) -> Step {
        self.paper = Some(paper);
        Step::Ask(Request {
            allow_empty: true,
            ..Request::new("prompt.layout.details", Kind::Number)
        })
    }

    /// The name a new sheet is given when none is typed: "Sheet 2" style, never a name in use.
    fn default_name(doc: &Document) -> String {
        doc.unused_layout_name(&format!("Sheet {}", doc.layouts().len() + 1))
    }

    /// Asks the name, with the default shown in the prompt.
    fn ask_name(doc: &Document) -> Step {
        Step::Ask(Request {
            allow_empty: true,
            prompt: Message::with("prompt.layout.name", vec![Self::default_name(doc)]),
            ..Request::new("prompt.layout.name", Kind::Path)
        })
    }

    fn make(&self, doc: &mut Document, paper: PaperSize, details: usize, name: String) -> Step {
        let id = doc.add_layout(name, paper, self.landscape);
        if let Some(margins) = self.margins {
            doc.set_sheet_margins(id, margins);
        }
        // The new sheet takes the next number in the series, so its title block is never blank.
        let number = doc.next_sheet_number();
        doc.set_layout_text(id, NUMBER, &number);
        doc.set_space(Some(id));
        // The details keep clear of the title block's real height.
        let reserve = if self.title_block {
            block_height_mm(doc, paper)
        } else {
            0.0
        };
        add_details(doc, id, details, reserve);
        let mut missing = None;
        if self.title_block {
            match doc.default_title_block().map(str::to_owned) {
                Some(block) => {
                    if !super::title_block::add_default_block(doc, id, &block) {
                        super::title_block::add_standard(doc, id);
                        missing = Some(block);
                    }
                }
                None => super::title_block::add_standard(doc, id),
            }
        }
        match missing {
            Some(block) => Step::Done(Some(Message::with(
                "done.layout_block_missing",
                vec![paper.name.to_owned(), block],
            ))),
            None => Step::Done(Some(Message::with(
                "done.layout",
                vec![paper.name.to_owned()],
            ))),
        }
    }
}

impl Command for Layout {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if let Some(awaiting) = self.awaiting {
            return self.awaited(doc, awaiting, answer);
        }
        if let Some(paper) = self.paper {
            return self.named(doc, paper, answer);
        }
        match answer {
            None => {
                self.title_block = doc.new_sheet_title_block.unwrap_or(true);
                self.ask()
            }
            Some(Answer::Option(PORTRAIT)) => {
                self.landscape = false;
                self.ask()
            }
            Some(Answer::Option(TITLE_BLOCK)) => {
                self.title_block = !self.title_block;
                doc.new_sheet_title_block = Some(self.title_block);
                self.ask()
            }
            Some(Answer::Option(LANDSCAPE)) => {
                self.landscape = true;
                self.ask()
            }
            Some(Answer::Option(CUSTOM)) => {
                self.awaiting = Some(Awaiting::Width);
                let unit = usual(doc).unit.symbol().to_owned();
                Step::Ask(Request {
                    prompt: Message::with("prompt.layout.width", vec![unit]),
                    ..Request::new("prompt.layout.width", Kind::Number)
                })
            }
            Some(Answer::Option(MARGINS)) => {
                self.awaiting = Some(Awaiting::Margin);
                self.entered.clear();
                Step::Ask(margin_request(doc, 0))
            }
            Some(Answer::Option(word)) => match size_words().iter().position(|w| *w == word) {
                Some(index) => self.ask_details(PAPER_SIZES[index]),
                None => unexpected(),
            },
            Some(Answer::Empty) => {
                let paper = usual_paper(doc);
                self.ask_details(paper)
            }
            Some(_) => unexpected(),
        }
    }

    /// The answer to a custom size's width or height, or to the margins, asked after an option was picked.
    fn awaited(&mut self, doc: &mut Document, awaiting: Awaiting, answer: Option<Answer>) -> Step {
        let value = match answer {
            Some(Answer::Number(n))
                if n.is_finite() && (n > 0.0 || (awaiting == Awaiting::Margin && n >= 0.0)) =>
            {
                n
            }
            _ => return Step::Failed(Message::new("error.layout_size")),
        };
        match awaiting {
            Awaiting::Width => {
                self.width = Some(value);
                self.awaiting = Some(Awaiting::Height);
                let unit = usual(doc).unit.symbol().to_owned();
                Step::Ask(Request {
                    prompt: Message::with("prompt.layout.height", vec![unit]),
                    ..Request::new("prompt.layout.height", Kind::Number)
                })
            }
            Awaiting::Margin => {
                self.entered.push(value);
                if self.entered.len() < 4 {
                    return Step::Ask(margin_request(doc, self.entered.len()));
                }
                let &[top, right, bottom, left] = self.entered.as_slice() else {
                    return unexpected();
                };
                self.margins = Some([top, right, bottom, left]);
                self.entered.clear();
                self.awaiting = None;
                self.ask()
            }
            Awaiting::Height => {
                let Some(width) = self.width else {
                    return unexpected();
                };
                self.awaiting = None;
                let paper = PaperSize {
                    name: "Custom",
                    size: [width, value],
                    unit: usual(doc).unit,
                };
                self.ask_details(paper)
            }
        }
    }

    /// The number of details and the name of a new sheet, asked after its size is chosen.
    fn named(&mut self, doc: &mut Document, paper: PaperSize, answer: Option<Answer>) -> Step {
        let Some(details) = self.details else {
            let count = match answer {
                Some(Answer::Empty) => 1,
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Some(Answer::Number(n)) if (0.0..=4.0).contains(&n) => n.round() as usize,
                Some(Answer::Number(_)) => {
                    return Step::Failed(Message::new("error.layout_details"));
                }
                _ => return unexpected(),
            };
            self.details = Some(count);
            return Self::ask_name(doc);
        };
        let name = match answer {
            Some(Answer::Path(text)) if !text.trim().is_empty() => text.trim().to_owned(),
            Some(Answer::Empty | Answer::Path(_)) => Self::default_name(doc),
            _ => return unexpected(),
        };
        return self.make(doc, paper, details, name);
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_layout_is_made_and_opened_on_the_usual_sheet_or_the_one_chosen() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let first = &doc.layouts()[0];
        assert_eq!(first.size, [420.0, 297.0]);
        assert_eq!(doc.space(), Some(first.id));
        run(&mut doc, &["Layout", "Portrait", "ANSID", "0", ""]);
        assert_eq!(doc.layouts()[1].size, [22.0, 34.0]);
    }

    #[test]
    fn a_new_sheet_is_named_and_starts_with_one_detail_as_in_rhino() {
        let mut doc = Document::default();
        doc.add(curva_kernel::Curve::line([0.0; 3], [100.0, 50.0, 0.0]).unwrap());
        // Rhino 8: one Top detail showing the model; four make a four-view sheet. Named "Sheet N" by default.
        run(&mut doc, &["Layout", "", "", ""]);
        let first = &doc.layouts()[0];
        assert_eq!(first.name, "Sheet 1");
        assert_eq!(first.number(), Some("1"));
        assert_eq!(first.details.len(), 1);
        assert_eq!(first.details[0].projection, "Top");
        run(&mut doc, &["Layout", "", "4", ""]);
        let second = &doc.layouts()[1];
        assert_eq!(second.name, "Sheet 2");
        assert_eq!(second.number(), Some("2"));
        let views: Vec<&str> = second
            .details
            .iter()
            .map(|d| d.projection.as_str())
            .collect();
        assert_eq!(views, ["Top", "Perspective", "Front", "Right"]);
    }

    #[test]
    fn a_typed_name_is_used_and_the_next_number_follows_the_series() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "A-101"]);
        run(&mut doc, &["Layout", "", "0", "Plan"]);
        assert_eq!(doc.layouts()[0].name, "A-101");
        assert_eq!(doc.layouts()[0].number(), Some("1"));
        assert_eq!(doc.layouts()[1].name, "Plan");
        assert_eq!(doc.layouts()[1].number(), Some("2"));
    }

    #[test]
    fn the_title_block_is_on_by_default_and_the_last_answer_is_kept() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let sheet = doc.layouts()[0].id;
        let on_sheet = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.space == Some(sheet))
            .count();
        assert!(on_sheet > 10, "{on_sheet}");
        assert_eq!(
            doc.layouts()[0].user_text.get("Title").map(String::as_str),
            Some("Sheet 1")
        );
        // Turned off once: the next sheet starts bare, too.
        run(&mut doc, &["Layout", "TitleBlock", "", "0", ""]);
        run(&mut doc, &["Layout", "", "0", ""]);
        let bare = doc.layouts()[2].id;
        assert!(doc.state().objects.iter().all(|o| o.space != Some(bare)));
    }

    #[test]
    fn a_custom_sheet_asks_its_width_then_height_and_refuses_a_bad_size_without_making_anything() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "Custom", "297", "210", "0", ""]);
        let sheet = &doc.layouts()[0];
        assert_eq!(sheet.size, [297.0, 210.0]);
        let mut fresh = Document::default();
        run(&mut fresh, &["Layout", "Custom", "-5"]);
        assert!(fresh.layouts().is_empty());
    }

    #[test]
    fn an_imperial_model_starts_on_ansi_b() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Feet, false);
        run(&mut doc, &["Layout", "", "0", ""]);
        assert_eq!(doc.layouts()[0].size, [17.0, 11.0]);
    }
}

#[cfg(test)]
mod drawing_on_a_sheet {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn curves_drawn_with_a_layout_open_go_on_its_sheet() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "Layout",
                "TitleBlock",
                "",
                "0",
                "",
                "Rectangle",
                "10,10",
                "110,60",
            ],
        );
        let sheet = doc.layouts()[0].id;
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.state().objects[0].space, Some(sheet));
    }

    #[test]
    fn a_new_sheet_takes_its_paper_orientation_and_details() {
        let mut doc = curva_document::Document::default();
        let paper = curva_document::layouts::PAPER_SIZES[1];
        let id = super::new_sheet(&mut doc, paper, false, 2, false);
        let sheet = doc.layout(id).unwrap();
        assert_eq!(sheet.name, "Page 1");
        assert_eq!(sheet.details.len(), 2);
        assert!(sheet.size[0] < sheet.size[1], "portrait");
    }
}

#[cfg(test)]
mod margin_option_tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn margins_set_in_the_command_are_the_new_sheets_and_a_negative_one_is_refused() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["Layout", "Margins", "10", "12", "15", "20", "", "0", ""],
        );
        let sheet = doc.layouts()[0].id;
        assert_eq!(doc.sheet_margins(sheet), [10.0, 12.0, 15.0, 20.0]);
        let mut refused = Document::default();
        run(&mut refused, &["Layout", "Margins", "-1"]);
        assert!(refused.layouts().is_empty());
    }
}

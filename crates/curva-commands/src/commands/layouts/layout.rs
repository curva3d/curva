//! `Layout`: a new paper sheet, as Rhino 8's New Layout (spec `layouts.md` §1). Rhino asks in a
//! dialog; Curva asks for the paper size at the prompt, with the orientation as an option, and
//! opens the new sheet.

use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::layouts::{PAPER_SIZES, PaperSize, PaperUnit};
use curva_document::{Document, Unit};

const PORTRAIT: &str = "Portrait";
const LANDSCAPE: &str = "Landscape";
const TITLE_BLOCK: &str = "TitleBlock";
const TEMPLATE: &str = "Template";

/// The paper sizes as option words: their names without spaces (`A3`, `ANSIB`, `ArchD`).
fn size_words() -> Vec<&'static str> {
    const WORDS: [&str; 16] = [
        "A4", "A3", "A2", "A1", "A0", "A5", "ANSIA", "ANSIB", "ANSIC", "ANSID", "ANSIE", "ArchA",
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

#[cfg(test)]
mod size_word_tests {
    use super::*;

    #[test]
    fn every_option_word_names_the_paper_at_its_position() {
        let words = size_words();
        assert_eq!(
            words.len(),
            PAPER_SIZES.len(),
            "one word for each paper size"
        );
        for (word, paper) in words.iter().zip(PAPER_SIZES.iter()) {
            assert_eq!(*word, paper.name.replace(' ', ""), "word and size match");
        }
    }

    #[test]
    fn a5_is_offered_and_the_usual_sheet_is_still_a3() {
        assert!(size_words().contains(&"A5"));
        let metric = curva_document::Document::default();
        assert_eq!(usual_paper(&metric).name, "A3");
    }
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
    /// Whether the name of a layout marked as a template is being asked for (the Template choice).
    template: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            landscape: true,
            paper: None,
            title_block: false,
            template: false,
        }
    }
}

/// `count` details (up to four) on the open sheet `layout`, in a grid within its margins.
fn add_details(doc: &mut Document, layout: u64, count: usize) {
    let Some(sheet) = doc.layout(layout) else {
        return;
    };
    let [w, h] = sheet.size;
    let margin = DETAIL_MARGIN_MM / sheet.unit.millimetres();
    let (columns, rows) = match count {
        0 => return,
        1 => (1, 1),
        2 => (2, 1),
        _ => (2, 2),
    };
    let cell = [
        (w - margin * (columns as f64 + 1.0)) / columns as f64,
        (h - margin * (rows as f64 + 1.0)) / rows as f64,
    ];
    for (i, view) in DETAIL_VIEWS.iter().take(count.min(4)).enumerate() {
        let (column, row) = (i % columns, i / columns);
        // Rows from the top of the sheet down.
        let x = margin + column as f64 * (cell[0] + margin);
        let y = h - (row as f64 + 1.0) * (cell[1] + margin);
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
        options.push(if self.landscape { PORTRAIT } else { LANDSCAPE });
        options.push(TITLE_BLOCK);
        options.push(TEMPLATE);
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

    /// Makes the sheet from the layout marked as a template called `name` (group b of the choice):
    /// a copy of it, with its paper, orientation, title block and margins. Its name is made unique.
    fn from_template(&self, doc: &mut Document, name: &str) -> Step {
        let Some(template) = doc
            .templates()
            .iter()
            .find(|l| l.name.eq_ignore_ascii_case(name))
            .map(|l| l.id)
        else {
            return Step::Failed(Message::with(
                "error.layout_template",
                vec![name.to_owned()],
            ));
        };
        let Some(id) = doc.new_from_template(template, None) else {
            return unexpected();
        };
        doc.set_space(Some(id));
        let made = doc.layout(id).map(|l| l.name.clone()).unwrap_or_default();
        Step::Done(Some(Message::with("done.layout", vec![made])))
    }

    fn make(&self, doc: &mut Document, paper: PaperSize, details: usize) -> Step {
        new_sheet(doc, paper, self.landscape, details, self.title_block);
        Step::Done(Some(Message::with(
            "done.layout",
            vec![paper.name.to_owned()],
        )))
    }
}

impl Command for Layout {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.template {
            return match answer {
                Some(Answer::Path(name)) => self.from_template(doc, name.trim()),
                _ => unexpected(),
            };
        }
        if let Some(paper) = self.paper {
            return match answer {
                Some(Answer::Empty) => self.make(doc, paper, 1),
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                Some(Answer::Number(n)) if (0.0..=4.0).contains(&n) => {
                    self.make(doc, paper, n.round() as usize)
                }
                Some(Answer::Number(_)) => Step::Failed(Message::new("error.layout_details")),
                _ => unexpected(),
            };
        }
        match answer {
            None => self.ask(),
            Some(Answer::Option(PORTRAIT)) => {
                self.landscape = false;
                self.ask()
            }
            Some(Answer::Option(TITLE_BLOCK)) => {
                self.title_block = !self.title_block;
                self.ask()
            }
            Some(Answer::Option(TEMPLATE)) => {
                self.template = true;
                Step::Ask(Request::new("prompt.layout.template", Kind::Path))
            }
            Some(Answer::Option(LANDSCAPE)) => {
                self.landscape = true;
                self.ask()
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
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    #[test]
    fn a_layout_is_made_and_opened_on_the_usual_sheet_or_the_one_chosen() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        let first = &doc.layouts()[0];
        assert_eq!(first.size, [420.0, 297.0]);
        assert_eq!(doc.space(), Some(first.id));
        run(&mut doc, &["Layout", "Portrait", "ANSID", "0"]);
        assert_eq!(doc.layouts()[1].size, [22.0, 34.0]);
    }

    #[test]
    fn a_new_sheet_is_named_and_starts_with_one_detail_as_in_rhino() {
        let mut doc = Document::default();
        doc.add(curva_kernel::Curve::line([0.0; 3], [100.0, 50.0, 0.0]).unwrap());
        // Rhino 8: Page 1, with one Top detail showing the model; four make a four-view sheet.
        run(&mut doc, &["Layout", "", ""]);
        let first = &doc.layouts()[0];
        assert_eq!(first.name, "Page 1");
        assert_eq!(first.details.len(), 1);
        assert_eq!(first.details[0].projection, "Top");
        run(&mut doc, &["Layout", "", "4"]);
        let second = &doc.layouts()[1];
        assert_eq!(second.name, "Page 2");
        let views: Vec<&str> = second
            .details
            .iter()
            .map(|d| d.projection.as_str())
            .collect();
        assert_eq!(views, ["Top", "Perspective", "Front", "Right"]);
    }

    #[test]
    fn the_title_block_option_gives_the_new_sheet_a_border_and_title_block() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0"]);
        assert!(doc.state().objects.is_empty());
        run(&mut doc, &["Layout", "TitleBlock", "", "0"]);
        let sheet = doc.layouts()[1].id;
        let on_sheet = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.space == Some(sheet))
            .count();
        assert!(on_sheet > 10, "{on_sheet}");
        // The title is read from the sheet's name as it draws, not stored at placement.
        assert!(!doc.layouts()[1].user_text.contains_key("Title"));
    }
    #[test]
    fn an_imperial_model_starts_on_ansi_b() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Feet, false);
        run(&mut doc, &["Layout", "", "0"]);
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
            &["Layout", "", "0", "Rectangle", "10,10", "110,60"],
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

    #[test]
    fn a_built_in_block_gives_its_paper_orientation_and_no_margins() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "TitleBlock", "Portrait", "A2", "0"]);
        let sheet = &doc.layouts()[0];
        assert_eq!(sheet.size, [420.0, 594.0], "A2 portrait");
        assert_eq!(
            sheet.margins, [0.0; 4],
            "a built-in block has no margins of its own"
        );
        assert!(
            doc.state()
                .objects
                .iter()
                .any(|o| o.space == Some(sheet.id))
        );
    }

    #[test]
    fn a_marked_layout_gives_its_paper_orientation_margins_and_title_block() {
        use curva_document::layouts::paper_size;
        let mut doc = Document::default();
        let template = doc.add_layout("Plan".to_owned(), paper_size("A1").unwrap(), false);
        assert!(doc.set_layout_margins(template, [20.0, 10.0, 10.0, 10.0]));
        assert!(doc.set_template(template, true));
        let made_from = doc.layout(template).unwrap().size;
        run(&mut doc, &["Layout", "Template", "plan"]);
        let made = doc.layout(doc.space().unwrap()).unwrap();
        assert_eq!(made.name, "Plan 2");
        assert_eq!(made.size, made_from);
        assert_eq!(made.margins, [20.0, 10.0, 10.0, 10.0]);
        assert!(!made.is_template());
    }
}

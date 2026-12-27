//! `TitleBlock`: a drawing border and title block on the open sheet (spec `layouts.md` §4),
//! Serpentine3D's command, as Rhino has none. Everything placed is ordinary lines and text,
//! grouped, so it can be moved, edited or exploded as Rhino users do with their own title blocks.
//! Its values are Rhino text fields, so they fill themselves in: the project and who drew it
//! from the document's user text (`Project`, `DrawnBy`, `CheckedBy`), the drawing title and
//! revision from the sheet's (`Title`, `Revision`), the scale of the sheet's main detail, the
//! date, the file name and the sheet number. A revision table sits on top, filled by `Revision`.
//!
//! Layouts follow ISO 5457 (a 20 mm filing margin on the left, 10 mm elsewhere) and an ISO 7200
//! title block 180 mm wide; the ANSI one is the same block 6.25 inches wide in a half-inch border
//! (ASME Y14.1).

use crate::commands::unexpected;
use crate::text::Translations;
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::blocks::{Instance, moved_by};
use curva_document::layouts::PaperUnit;
use curva_document::sheet::{Table, TableKind};
use curva_kernel::{Curve, Point};

/// The title block's width in its own units (millimetres for ISO).
const WIDE: f64 = 180.0;
/// Its height: four rows of 9.
const TALL: f64 = 36.0;
/// The option that places a block from the model instead of the built-in one.
const BLOCK: &str = "Block";
/// The option that sets the office block new sheets get as their title block.
const DEFAULT: &str = "Default";

/// The field showing the sheet's main detail's scale, or "-" when it has none.
fn scale_field(doc: &Document, layout: &curva_document::layouts::Layout, ansi: bool) -> String {
    main_detail(doc, layout).map_or_else(
        || "-".to_owned(),
        |frame| {
            let format = if ansi { "#=1" } else { "1:#" };
            format!("%<DetailScale(\"{frame}\",\"{format}\")>%")
        },
    )
}

/// The date format the title block shows, by the paper's convention.
fn date_format(ansi: bool) -> &'static str {
    if ansi { "M/d/yyyy" } else { "yyyy-MM-dd" }
}

/// Places the block named `name` on the open sheet with its base point at `at` (paper units), as ordinary
/// objects grouped by the caller. Its text fields `{ProjectName}`, `{SheetNumber}`, `{SheetName}`, `{Scale}`,
/// `{Date}` and the others are replaced by the same field text the built-in block uses, so each sheet fills them
/// from its own values. None when there is no open sheet or no block of that name.
pub(crate) fn place_block(doc: &mut Document, name: &str, at: [f64; 2]) -> Option<Vec<u64>> {
    let sheet = doc.space()?;
    let layout = doc.layout(sheet)?;
    let ansi = layout.unit == PaperUnit::Inches;
    let scale = scale_field(doc, layout, ansi);
    let date = format!("%<Date(\"{}\")>%", date_format(ansi));
    let definition = doc.definition_named(name)?.id;
    let fields = [
        ("{ProjectName}", "%<DocumentText(\"Project\")>%".to_owned()),
        (
            "{ProjectNumber}",
            "%<DocumentText(\"ProjectNumber\")>%".to_owned(),
        ),
        ("{DrawnBy}", "%<DocumentText(\"DrawnBy\")>%".to_owned()),
        ("{CheckedBy}", "%<DocumentText(\"CheckedBy\")>%".to_owned()),
        ("{SheetNumber}", "%<LayoutUserText(\"Number\")>%".to_owned()),
        ("{SheetName}", "%<LayoutUserText(\"Title\")>%".to_owned()),
        ("{Scale}", scale),
        ("{Date}", date),
    ];
    let instance = Instance {
        definition,
        placement: moved_by([at[0], at[1], 0.0]),
    };
    let shapes = doc.instance_shapes(&instance);
    if shapes.is_empty() {
        return None;
    }
    let ids = shapes
        .into_iter()
        .map(|(shape, layer)| {
            let shape = match shape {
                Shape::Annotation(Annotation::Text(mut text)) => {
                    for (token, value) in &fields {
                        text.content = text.content.replace(*token, value);
                    }
                    Shape::Annotation(Annotation::Text(text))
                }
                other => other,
            };
            doc.add_shape_on(shape, Some(layer))
        })
        .collect();
    Some(ids)
}

/// The running command: asks only where the block goes. The project, the drawing title and who
/// drew it come from Settings and the sheet.
#[derive(Default)]
pub struct TitleBlock {
    /// Its lower left corner in paper units once asked; else the standard corner.
    at: Option<[f64; 2]>,
    ansi: Option<bool>,
    /// The block of the model to place instead of the built-in one, once named.
    block: Option<String>,
    /// Whether the next answer is the name of that block.
    naming: bool,
    /// Whether the next answer is the office block new sheets get, or empty for the built-in one.
    default_naming: bool,
}

/// The project number and the sheet number, in the cells beside the project and the file.
fn number_cells() -> [Cell; 2] {
    [
        Cell {
            low: [145.0, 27.0],
            high: [WIDE, TALL],
            label: "titleblock.project_number",
            value: "%<DocumentText(\"ProjectNumber\")>%".to_owned(),
            height: 3.0,
        },
        Cell {
            low: [80.0, 0.0],
            high: [110.0, 9.0],
            label: "titleblock.sheet_number",
            value: "%<LayoutUserText(\"Number\")>%".to_owned(),
            height: 2.5,
        },
    ]
}

/// A cell of the block: its corners in block units, its label's key, its value (text with
/// fields) and the value's height in block units.
struct Cell {
    low: [f64; 2],
    high: [f64; 2],
    label: &'static str,
    value: String,
    height: f64,
}

/// What the title block places, in paper units: lines, then text.
struct Placed {
    lines: Vec<Curve>,
    texts: Vec<Text>,
    table: Table,
}

/// A layout's name as its tab shows it: its own, or `Layout 2` for the second if it has none.
fn shown_name(doc: &Document, id: u64) -> String {
    let layouts = doc.layouts();
    let Some(index) = layouts.iter().position(|l| l.id == id) else {
        return String::new();
    };
    if layouts[index].name.is_empty() {
        Translations::english().render(&Message::with(
            "ui.layout.unnamed",
            vec![(index + 1).to_string()],
        ))
    } else {
        layouts[index].name.clone()
    }
}

impl TitleBlock {
    fn ansi(&self, doc: &Document) -> bool {
        self.ansi.unwrap_or_else(|| {
            doc.space()
                .and_then(|id| doc.layout(id))
                .is_some_and(|l| l.unit == PaperUnit::Inches)
        })
    }

    /// Everything the block places on the open sheet.
    fn placed(&self, doc: &Document) -> Option<Placed> {
        let layout = doc.layout(doc.space()?)?;
        let ansi = self.ansi(doc);
        let per_mm = 1.0 / layout.unit.millimetres();
        // Paper units per block unit. The border's margins are the sheet's own, in its units.
        let k = if ansi { 6.25 * 25.4 / WIDE } else { 1.0 } * per_mm;
        let [w, h] = layout.size;
        let margins = doc.sheet_margins(layout.id);
        // The block's lower left corner, in the border's lower right corner.
        let corner = self.at.unwrap_or([w - margins[1] - WIDE * k, margins[2]]);
        let lines = sheet_lines([w, h], margins, corner, k);
        let scale = scale_field(doc, layout, ansi);
        let date = date_format(ansi);
        let style = doc.current_annotation_style();
        let text = |content: String, u: f64, v: f64, height: f64| Text {
            content,
            origin: [corner[0] + u * k, corner[1] + v * k, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: height * k,
            font: None,
            align: TextAlign::Left,
            style,
        };
        let words = Translations::english();
        let say = |key: &'static str| words.render(&Message::new(key));
        let mut all: Vec<Cell> = cells(scale, date).into_iter().collect();
        all.extend(number_cells());
        let texts = cell_texts(&all, &text, &say);
        let table = Table {
            at: text(String::new(), 0.0, TALL, 2.5),
            kind: TableKind::Revisions(layout.id),
            headings: vec![
                say("sheet.heading.mark"),
                say("sheet.heading.date"),
                say("sheet.heading.description"),
                say("sheet.heading.by"),
            ],
            title: None,
            width: Some(WIDE * k),
            unnamed: None,
        };
        Some(Placed {
            lines,
            texts,
            table,
        })
    }
}

impl Command for TitleBlock {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(sheet) = doc.space() else {
            return Step::Failed(Message::new("error.sheet_only"));
        };
        match answer {
            Some(Answer::Option(DEFAULT)) => {
                self.default_naming = true;
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.titleblock.default", Kind::Path)
                })
            }
            Some(Answer::Path(name)) if self.default_naming => {
                self.default_naming = false;
                let name = name.trim().to_owned();
                if doc.definition_named(&name).is_none() {
                    return Step::Failed(Message::with("error.titleblock_no_block", vec![name]));
                }
                doc.set_default_title_block(Some(name.clone()));
                Step::Done(Some(Message::with("done.titleblock_default", vec![name])))
            }
            Some(Answer::Empty) if self.default_naming => {
                self.default_naming = false;
                doc.set_default_title_block(None);
                Step::Done(Some(Message::new("done.titleblock_default_cleared")))
            }
            None => Step::Ask(Request {
                options: vec![BLOCK, DEFAULT],
                ..Request::new("prompt.titleblock.place", Kind::Point)
            }),
            Some(Answer::Option(BLOCK)) => {
                self.naming = true;
                Step::Ask(Request::new("prompt.titleblock.block", Kind::Path))
            }
            Some(Answer::Path(name)) if self.naming => {
                self.naming = false;
                let name = name.trim().to_owned();
                if doc.definition_named(&name).is_none() {
                    return Step::Failed(Message::with("error.titleblock_no_block", vec![name]));
                }
                self.block = Some(name);
                Step::Ask(Request::new("prompt.titleblock.place", Kind::Point))
            }
            Some(Answer::Point(at)) => {
                if !doc
                    .layout(sheet)
                    .is_some_and(|l| l.user_text.contains_key("Title"))
                {
                    let title = shown_name(doc, sheet);
                    doc.set_layout_text(sheet, "Title", &title);
                }
                self.at = Some([at[0], at[1]]);
                if let Some(name) = self.block.clone() {
                    let Some(ids) = place_block(doc, &name, [at[0], at[1]]) else {
                        return Step::Failed(Message::with(
                            "error.titleblock_no_block",
                            vec![name],
                        ));
                    };
                    doc.group(&ids);
                    return Step::Done(Some(Message::new("done.titleblock")));
                }
                let Some(placed) = self.placed(doc) else {
                    return unexpected();
                };
                add_placed(doc, placed);
                Step::Done(Some(Message::new("done.titleblock")))
            }
            Some(_) => unexpected(),
        }
    }

    fn preview(&self, doc: &Document, _live: &Live) -> Vec<Curve> {
        self.placed(doc).map(|p| p.lines).unwrap_or_default()
    }
}

/// Puts what the block places on the open sheet, grouped.
fn add_placed(doc: &mut Document, placed: Placed) {
    let mut ids: Vec<u64> = placed.lines.into_iter().map(|c| doc.add(c)).collect();
    for text in placed.texts {
        ids.push(doc.add_annotation(Annotation::Text(text)));
    }
    ids.push(doc.add_annotation(Annotation::Table(placed.table)));
    doc.group(&ids);
}

/// Places the office's own block as `layout`'s title block, its base point at the lower right corner inside the
/// margins, grouped. False when the block is not in the model, and nothing is placed.
pub(crate) fn add_default_block(doc: &mut Document, layout: u64, name: &str) -> bool {
    if doc.definition_named(name).is_none() {
        return false;
    }
    if doc
        .layout(layout)
        .is_some_and(|l| !l.user_text.contains_key("Title"))
    {
        let title = shown_name(doc, layout);
        doc.set_layout_text(layout, "Title", &title);
    }
    let [w, _] = doc.layout(layout).map_or([0.0, 0.0], |l| l.size);
    let [_, right, bottom, _] = doc.sheet_margins(layout);
    let Some(ids) = place_block(doc, name, [w - right, bottom]) else {
        return false;
    };
    let group = doc.group(&ids);
    doc.set_layout_text(layout, BLOCK_KEY, name);
    doc.set_layout_text(layout, BLOCK_GROUP_KEY, &group.to_string());
    true
}

/// The layout text that names the block a sheet's title block was placed from, and the group it was placed as.
const BLOCK_KEY: &str = "TitleBlock";
const BLOCK_GROUP_KEY: &str = "TitleBlockGroup";

/// What a swap did: sheets that got the new block, sheets of another paper size left out, and sheets whose old block
/// could not be told apart from other groups, which the user has to pick.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Swap {
    pub swapped: usize,
    pub left_out: usize,
    pub unknown: Vec<u64>,
}

/// The title block's group on `sheet`: the one it was placed as when that is recorded, else the one group on the sheet
/// that shows the built-in block's fields (its sheet number). `Err` when several groups could be it.
fn old_group(doc: &Document, sheet: u64) -> Result<Option<u64>, ()> {
    if let Some(group) = doc
        .layout(sheet)
        .and_then(|l| l.user_text.get(BLOCK_GROUP_KEY))
        .and_then(|g| g.parse::<u64>().ok())
        .filter(|g| doc.state().objects.iter().any(|o| o.group == Some(*g)))
    {
        return Ok(Some(group));
    }
    let numbered: std::collections::BTreeSet<u64> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(t))
                if t.content.contains("LayoutUserText(\"Number\")") =>
            {
                o.group
            }
            _ => None,
        })
        .collect();
    let mut found: Vec<u64> = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet))
        .filter_map(|o| o.group)
        .filter(|g| numbered.contains(g))
        .collect();
    found.dedup();
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(*one)),
        _ => Err(()),
    }
}

/// The sheets among `sheets` whose old title block cannot be told apart from other groups, so the user has to say which
/// group it is.
pub fn unknown_sheets(doc: &Document, sheets: &[u64]) -> Vec<u64> {
    sheets
        .iter()
        .copied()
        .filter(|sheet| old_group(doc, *sheet).is_err())
        .collect()
}

/// Replaces the title block on each of `sheets` with the model block `name`, as one step for the caller to make
/// undoable. The paper size of the first sheet is the one the others must match; a sheet of another size is left out
/// and counted. `picks` gives the old block's group for a sheet whose block could not be told apart; a sheet with
/// neither is listed in `unknown` and left alone. The old block's objects are removed; views and other objects on the
/// sheet stay. The sheet's own fields are its user text, which the block only reads, so they come back when a block is
/// swapped back.
pub fn swap_block(doc: &mut Document, sheets: &[u64], name: &str, picks: &[(u64, u64)]) -> Swap {
    let mut out = Swap::default();
    if doc.definition_named(name).is_none() {
        return out;
    }
    let Some(reference) = sheets
        .first()
        .and_then(|first| doc.layout(*first))
        .map(|l| (l.size, l.unit))
    else {
        return out;
    };
    let previous = doc.space();
    for &sheet in sheets {
        let Some(layout) = doc.layout(sheet) else {
            continue;
        };
        if (layout.size, layout.unit) != reference {
            out.left_out += 1;
            continue;
        }
        let [w, _] = layout.size;
        let old = match picks.iter().find(|(s, _)| *s == sheet) {
            Some((_, group)) => Ok(Some(*group)),
            None => old_group(doc, sheet),
        };
        let Ok(old) = old else {
            out.unknown.push(sheet);
            continue;
        };
        if let Some(group) = old {
            let ids: Vec<u64> = doc
                .state()
                .objects
                .iter()
                .filter(|o| o.group == Some(group))
                .map(|o| o.id)
                .collect();
            doc.remove(&ids);
        }
        doc.set_space(Some(sheet));
        let [_, right, bottom, _] = doc.sheet_margins(sheet);
        if let Some(ids) = place_block(doc, name, [w - right, bottom]) {
            let group = doc.group(&ids);
            doc.set_layout_text(sheet, BLOCK_KEY, name);
            doc.set_layout_text(sheet, BLOCK_GROUP_KEY, &group.to_string());
            out.swapped += 1;
        }
    }
    doc.set_space(previous);
    out
}

/// The standard border and title block on `layout`, which is the open sheet, with what
/// `TitleBlock` would keep: the document's project and who drew it, and the sheet's name as its
/// drawing title (`Layout`'s `TitleBlock` option).
pub(crate) fn add_standard(doc: &mut Document, layout: u64) {
    if doc
        .layout(layout)
        .is_some_and(|l| !l.user_text.contains_key("Title"))
    {
        let title = shown_name(doc, layout);
        doc.set_layout_text(layout, "Title", &title);
    }
    if let Some(placed) = TitleBlock::default().placed(doc) {
        add_placed(doc, placed);
    }
}

/// The border inside the sheet's margins, and the block's frame and cell lines, its lower left
/// corner at `corner`, `k` paper units to a block unit.
fn sheet_lines(size: [f64; 2], margins: [f64; 4], corner: [f64; 2], k: f64) -> Vec<Curve> {
    let [w, h] = size;
    let [top, right, bottom, left] = margins;
    let point = |x: f64, y: f64| -> Point { [x, y, 0.0] };
    let mut lines = Vec::new();
    let border = [
        point(left, bottom),
        point(w - right, bottom),
        point(w - right, h - top),
        point(left, h - top),
    ];
    lines.extend(Curve::polyline(border.to_vec(), true));
    let at = |u: f64, v: f64| point(corner[0] + u * k, corner[1] + v * k);
    let mut line = |a: [f64; 2], b: [f64; 2]| {
        lines.extend(Curve::line(at(a[0], a[1]), at(b[0], b[1])));
    };
    line([0.0, 0.0], [0.0, TALL]);
    line([0.0, TALL], [WIDE, TALL]);
    for v in [9.0, 27.0] {
        line([0.0, v], [WIDE, v]);
    }
    line([110.0, 18.0], [WIDE, 18.0]);
    line([110.0, 0.0], [110.0, 27.0]);
    line([145.0, 0.0], [145.0, 27.0]);
    lines
}

/// The main detail on the sheet: the largest scaled one, by its frame.
fn main_detail(doc: &Document, layout: &curva_document::layouts::Layout) -> Option<u64> {
    layout
        .details
        .iter()
        .filter(|d| d.scale.is_some())
        .filter_map(|d| {
            let (low, high) = doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == d.frame)?
                .shape
                .bounds()?;
            Some((d.frame, (high[0] - low[0]) * (high[1] - low[1])))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(frame, _)| frame)
}

/// The block's cells: where each lies, its label, and the field that fills it.
fn cells(scale: String, date: &str) -> [Cell; 9] {
    [
        Cell {
            low: [0.0, 27.0],
            high: [145.0, TALL],
            label: "titleblock.project",
            value: "%<DocumentText(\"Project\")>%".to_owned(),
            height: 3.0,
        },
        Cell {
            low: [0.0, 9.0],
            high: [110.0, 27.0],
            label: "titleblock.title",
            value: "%<LayoutUserText(\"Title\")>%".to_owned(),
            height: 5.0,
        },
        Cell {
            low: [110.0, 18.0],
            high: [145.0, 27.0],
            label: "titleblock.scale",
            value: scale,
            height: 2.5,
        },
        Cell {
            low: [145.0, 18.0],
            high: [WIDE, 27.0],
            label: "titleblock.date",
            value: format!("%<Date(\"{date}\")>%"),
            height: 2.5,
        },
        Cell {
            low: [110.0, 9.0],
            high: [145.0, 18.0],
            label: "titleblock.drawn_by",
            value: "%<DocumentText(\"DrawnBy\")>%".to_owned(),
            height: 2.5,
        },
        Cell {
            low: [145.0, 9.0],
            high: [WIDE, 18.0],
            label: "titleblock.checked_by",
            value: "%<DocumentText(\"CheckedBy\")>%".to_owned(),
            height: 2.5,
        },
        Cell {
            low: [0.0, 0.0],
            high: [80.0, 9.0],
            label: "titleblock.file",
            value: "%<FileName()>%".to_owned(),
            height: 2.5,
        },
        Cell {
            low: [110.0, 0.0],
            high: [145.0, 9.0],
            label: "titleblock.sheet",
            value: "%<PageNumber()>% / %<NumPages()>%".to_owned(),
            height: 2.5,
        },
        Cell {
            low: [145.0, 0.0],
            high: [WIDE, 9.0],
            label: "titleblock.revision",
            value: "%<LayoutUserText(\"Revision\")>%".to_owned(),
            height: 2.5,
        },
    ]
}

/// Each cell's label in its top left corner and its value in its bottom left corner.
fn cell_texts(
    cells: &[Cell],
    text: &impl Fn(String, f64, f64, f64) -> Text,
    say: &impl Fn(&'static str) -> String,
) -> Vec<Text> {
    let label_height = 1.8;
    let mut texts = Vec::new();
    for cell in cells {
        texts.push(text(
            say(cell.label),
            cell.low[0] + 1.5,
            cell.high[1] - 1.5 - label_height,
            label_height,
        ));
        texts.push(text(
            cell.value.clone(),
            cell.low[0] + 1.5,
            cell.low[1] + 1.5,
            cell.height,
        ));
    }
    texts
}

/// Whether an object is part of a title block's text, for tests.
#[cfg(test)]
fn texts(doc: &Document) -> Vec<String> {
    use curva_document::Shape;
    doc.state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::texts;
    use crate::{Command, Live};
    use curva_document::annotation::Annotation;
    use curva_document::fields::{FieldContext, resolve};
    use curva_document::{Document, Shape};

    #[test]
    fn a_title_block_fills_itself_from_the_document_and_the_sheet() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "Layout", "", "0", "", "Detail", "40,60", "300,250", "Layout", "", "0", "",
            ],
        );
        let first = doc.layouts()[0].id;
        doc.set_space(Some(first));
        run(
            &mut doc,
            &["SetDocumentUserText", "Project", "Harbour Library"],
        );
        run(&mut doc, &["SetDocumentUserText", "DrawnBy", "LV"]);
        doc.set_layout_text(first, "Title", "Ground floor plan");
        run(&mut doc, &["TitleBlock", "20,20"]);
        let state = doc.state();
        assert_eq!(state.document_text["Project"], "Harbour Library");
        assert_eq!(state.document_text["DrawnBy"], "LV");
        assert_eq!(doc.layouts()[0].user_text["Title"], "Ground floor plan");
        let shown: Vec<String> = texts(&doc)
            .iter()
            .map(|t| resolve(t, doc.state(), Some(first), &FieldContext::default()))
            .collect();
        for wanted in ["Harbour Library", "Ground floor plan", "LV", "1 / 2"] {
            assert!(shown.iter().any(|s| s == wanted), "{wanted} in {shown:?}");
        }
        assert!(
            shown.iter().any(|s| s.starts_with("1:")),
            "the main detail's scale: {shown:?}"
        );
        // Everything is one group, with a revision table.
        let placed: Vec<_> = doc
            .state()
            .objects
            .iter()
            .filter(|o| o.space == Some(first) && o.group.is_some())
            .collect();
        assert!(placed.len() > 20);
        assert!(
            placed
                .iter()
                .any(|o| matches!(o.shape, Shape::Annotation(Annotation::Table(_))))
        );
        // The border sits 20 mm from the left of the A3 sheet and 10 mm from the others (text
        // holding fields is measured as typed, so only the lines are).
        let (low, high) = placed
            .iter()
            .filter(|o| matches!(o.shape, Shape::Curve(_)))
            .filter_map(|o| o.shape.bounds())
            .fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), (a, b)| {
                (
                    std::array::from_fn(|i| lo[i].min(a[i])),
                    std::array::from_fn(|i| hi[i].max(b[i])),
                )
            });
        assert!((low[0] - 20.0).abs() < 1e-9 && (low[1] - 10.0).abs() < 1e-9);
        assert!((high[0] - 410.0).abs() < 1e-9 && (high[1] - 287.0).abs() < 1e-9);
    }

    #[test]
    fn the_document_values_fill_the_block_and_ansi_fits_inches() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Feet, false);
        run(&mut doc, &["SetDocumentUserText", "Project", "Pier"]);
        run(&mut doc, &["Layout", "", "0", ""]);
        let mut command = super::TitleBlock::default();
        command.step(&mut doc, None);
        let live = Live {
            cursor: None,
            number: None,
        };
        assert!(!command.preview(&doc, &live).is_empty(), "the border shows");
        run(&mut doc, &["TitleBlock", "1,1"]);
        assert_eq!(doc.state().document_text["Project"], "Pier");
        let sheet = &doc.layouts()[0];
        // The sheet's own name, Page 1 as Rhino names a new layout (#687).
        assert_eq!(sheet.user_text["Title"], "Page 1");
        assert!(
            texts(&doc).iter().any(|t| t.contains("M/d/yyyy")),
            "American dates"
        );
        // A half-inch border on the 17 x 11 inch sheet.
        let lowest = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.bounds())
            .map(|(low, _)| low[0])
            .fold(f64::MAX, f64::min);
        assert!((lowest - 0.5).abs() < 1e-9, "{lowest}");
    }

    /// The text of every cell on the open sheet, with its fields worked out.
    fn shown(doc: &Document, sheet: u64) -> Vec<String> {
        texts(doc)
            .iter()
            .map(|t| resolve(t, doc.state(), Some(sheet), &FieldContext::default()))
            .collect()
    }

    #[test]
    fn the_names_and_numbers_are_read_when_drawn_and_undo_goes_back() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let first = doc.layouts()[0].id;
        doc.set_space(Some(first));
        run(
            &mut doc,
            &["SetDocumentUserText", "Project", "Harbour Library"],
        );
        run(
            &mut doc,
            &["SetDocumentUserText", "ProjectNumber", "24-017"],
        );
        assert!(doc.set_layout_text(first, curva_document::layout_folders::NUMBER, "A-101"));
        run(&mut doc, &["TitleBlock", "20,20"]);
        let before = shown(&doc, first);
        assert!(before.iter().any(|s| s == "24-017"), "{before:?}");
        assert!(before.iter().any(|s| s == "A-101"), "{before:?}");
        // Renumbering the sheet and renaming the project show on the block as it is drawn.
        assert!(doc.set_layout_text(first, curva_document::layout_folders::NUMBER, "A-102"));
        run(&mut doc, &["SetDocumentUserText", "Project", "Pier"]);
        let after = shown(&doc, first);
        assert!(after.iter().any(|s| s == "A-102"), "{after:?}");
        assert!(!after.iter().any(|s| s == "A-101"), "{after:?}");
        assert!(after.iter().any(|s| s == "Pier"), "{after:?}");
        // Undo takes back the last change: the name comes back, and the number stays renumbered.
        assert!(doc.undo());
        let undone = shown(&doc, first);
        assert!(undone.iter().any(|s| s == "Harbour Library"), "{undone:?}");
        assert!(undone.iter().any(|s| s == "A-102"), "{undone:?}");
    }

    #[test]
    fn a_title_blocks_sheet_number_follows_a_renumbered_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let first = doc.layouts()[0].id;
        doc.set_space(Some(first));
        assert!(doc.set_layout_text(first, curva_document::layout_folders::NUMBER, "A-101"));
        run(&mut doc, &["TitleBlock", "20,20"]);
        assert!(doc.set_layout_text(first, curva_document::layout_folders::NUMBER, "A-102"));
        let shown = shown(&doc, first);
        assert!(shown.iter().any(|s| s == "A-102"), "{shown:?}");
        assert!(!shown.iter().any(|s| s == "A-101"), "{shown:?}");
    }

    #[test]
    fn a_cell_typed_by_hand_stays_as_typed() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let first = doc.layouts()[0].id;
        doc.set_space(Some(first));
        assert!(doc.set_layout_text(first, curva_document::layout_folders::NUMBER, "A-101"));
        run(&mut doc, &["TitleBlock", "20,20"]);
        let (id, typed) = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(t))
                    if t.content.contains("LayoutUserText(\"Number\")") =>
                {
                    let text = curva_document::annotation::Text {
                        content: "B-7".to_owned(),
                        ..t.clone()
                    };
                    Some((o.id, Shape::Annotation(Annotation::Text(text))))
                }
                _ => None,
            })
            .expect("the sheet number cell");
        doc.replace_shape(id, typed);
        assert!(doc.set_layout_text(first, curva_document::layout_folders::NUMBER, "A-103"));
        let shown = shown(&doc, first);
        assert!(shown.iter().any(|s| s == "B-7"), "{shown:?}");
        assert!(!shown.iter().any(|s| s == "A-103"), "{shown:?}");
    }

    #[test]
    fn an_unset_number_shows_the_placeholder_as_the_project_does() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let first = doc.layouts()[0].id;
        doc.set_space(Some(first));
        run(&mut doc, &["TitleBlock", "20,20"]);
        let shown = shown(&doc, first);
        assert!(shown.iter().any(|s| s == "####"), "{shown:?}");
    }

    #[test]
    fn the_block_is_placed_where_asked() {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", "", "TitleBlock", "30,40"]);
        assert!(!texts(&doc).is_empty());
    }

    #[test]
    fn a_title_block_needs_a_sheet() {
        let mut doc = Document::default();
        run(&mut doc, &["TitleBlock", "1,1"]);
        assert!(doc.state().objects.is_empty());
    }
}

#[cfg(test)]
pub(crate) mod block_tests {
    use super::texts;
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Text, TextAlign};

    /// A sheet with one block named Frame: a line of text with three fields in it.
    pub(crate) fn sheet_with_frame() -> (Document, u64) {
        let mut doc = Document::default();
        run(&mut doc, &["Layout", "", "0", ""]);
        let sheet = doc.layouts()[0].id;
        doc.set_space(Some(sheet));
        let style = doc.current_annotation_style();
        let id = doc.add_annotation(Annotation::Text(Text {
            content: "{ProjectName} | {SheetNumber} | {Scale}".to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.0,
            font: None,
            align: TextAlign::Left,
            style,
        }));
        doc.define_block("Frame".to_owned(), [0.0, 0.0, 0.0], &[id]);
        (doc, sheet)
    }

    #[test]
    fn a_model_block_is_placed_at_the_point_with_its_fields_filled_for_the_sheet() {
        let (mut doc, _sheet) = sheet_with_frame();
        run(&mut doc, &["TitleBlock", "Block", "Frame", "20,20"]);
        let shown = texts(&doc);
        assert!(shown.contains(
            &"%<DocumentText(\"Project\")>% | %<LayoutUserText(\"Number\")>% | -".to_owned()
        ));
    }

    #[test]
    fn a_block_name_that_is_not_in_the_model_places_nothing() {
        let (mut doc, _sheet) = sheet_with_frame();
        let before = texts(&doc).len();
        run(&mut doc, &["TitleBlock", "Block", "Nope"]);
        assert_eq!(texts(&doc).len(), before);
    }
}

#[cfg(test)]
mod default_block_tests {
    use super::{block_tests::sheet_with_frame, texts};

    #[test]
    fn a_new_sheet_takes_the_office_block_when_set_and_the_built_in_one_when_it_is_missing() {
        let (mut doc, _sheet) = sheet_with_frame();
        run(&mut doc, &["TitleBlock", "Default", "Frame"]);
        assert_eq!(doc.default_title_block(), Some("Frame"));
        run(&mut doc, &["Layout", "", "0", ""]);
        assert!(texts(&doc).contains(
            &"%<DocumentText(\"Project\")>% | %<LayoutUserText(\"Number\")>% | -".to_owned()
        ));
        let sheet = doc.space().expect("the new sheet");
        assert!(
            doc.layout(sheet)
                .is_some_and(|l| l.user_text.contains_key("Title")),
            "a sheet placed with the office block has its Title, as the sheet index reads it"
        );
        doc.set_default_title_block(Some("Gone".to_owned()));
        run(&mut doc, &["Layout", "", "0", ""]);
        assert!(texts(&doc).contains(&"%<LayoutUserText(\"Number\")>%".to_owned()));
    }
}

#[cfg(test)]
mod swap_tests {
    use super::block_tests::sheet_with_frame;
    use super::{BLOCK_GROUP_KEY, BLOCK_KEY, Swap, add_default_block, swap_block};
    use curva_document::Document;
    use curva_document::annotation::{Annotation, Text, TextAlign};

    /// A second block in the model, named Other.
    fn other_block(doc: &mut Document) {
        let style = doc.current_annotation_style();
        let id = doc.add_annotation(Annotation::Text(Text {
            content: "{SheetName} | {Date}".to_owned(),
            origin: [0.0, 0.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 3.0,
            font: None,
            align: TextAlign::Left,
            style,
        }));
        doc.define_block("Other".to_owned(), [0.0, 0.0, 0.0], &[id]);
    }

    fn block_on(doc: &Document, sheet: u64) -> Option<&str> {
        doc.layout(sheet)?
            .user_text
            .get(BLOCK_KEY)
            .map(String::as_str)
    }

    fn objects_in_group(doc: &Document, group: u64) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.group == Some(group))
            .count()
    }

    /// Three sheets: the first two carry the block Frame, the third carries none.
    fn three_sheets() -> (Document, u64, u64, u64) {
        let (mut doc, first) = sheet_with_frame();
        other_block(&mut doc);
        assert!(add_default_block(&mut doc, first, "Frame"));
        run(&mut doc, &["Layout", "", "0", ""]);
        let second = doc.space().expect("second sheet");
        assert!(add_default_block(&mut doc, second, "Frame"));
        run(&mut doc, &["Layout", "", "0", ""]);
        let third = doc.space().expect("third sheet");
        (doc, first, second, third)
    }

    #[test]
    fn a_swap_replaces_the_block_on_the_chosen_sheets_and_leaves_the_others() {
        let (mut doc, first, second, third) = three_sheets();
        let old = doc
            .layout(first)
            .and_then(|l| l.user_text.get(BLOCK_GROUP_KEY))
            .and_then(|g| g.parse::<u64>().ok())
            .expect("the old group");
        let result = swap_block(&mut doc, &[first, second], "Other", &[]);
        assert_eq!(
            result,
            Swap {
                swapped: 2,
                left_out: 0
            }
        );
        assert_eq!(objects_in_group(&doc, old), 0, "the old block is gone");
        assert_eq!(block_on(&doc, first), Some("Other"));
        assert_eq!(block_on(&doc, second), Some("Other"));
        assert_eq!(
            block_on(&doc, third),
            None,
            "an unchosen sheet is not touched"
        );
    }

    #[test]
    fn a_sheet_of_another_paper_size_is_left_out_and_counted() {
        let (mut doc, first, _second, third) = three_sheets();
        let unit = doc.layout(third).map(|l| l.unit).expect("the third sheet");
        doc.resize_layout(third, [420.0, 297.0], unit);
        let result = swap_block(&mut doc, &[first, third], "Other", &[]);
        assert_eq!(
            result,
            Swap {
                swapped: 1,
                left_out: 1
            }
        );
        assert_eq!(block_on(&doc, third), None);
    }

    #[test]
    fn swapping_back_brings_the_first_block_and_the_sheets_own_text_stays() {
        let (mut doc, first, _second, _third) = three_sheets();
        doc.set_layout_text(first, "Title", "Ground floor plan");
        swap_block(&mut doc, &[first], "Other", &[]);
        swap_block(&mut doc, &[first], "Frame", &[]);
        assert_eq!(block_on(&doc, first), Some("Frame"));
        assert_eq!(
            doc.layout(first)
                .and_then(|l| l.user_text.get("Title"))
                .map(String::as_str),
            Some("Ground floor plan")
        );
    }

    #[test]
    fn a_block_that_is_not_in_the_model_changes_nothing() {
        let (mut doc, first, _second, _third) = three_sheets();
        assert_eq!(swap_block(&mut doc, &[first], "Nope", &[]), Swap::default());
        assert_eq!(block_on(&doc, first), Some("Frame"));
    }
}

#[cfg(test)]
mod recognise_tests {
    use super::block_tests::sheet_with_frame;
    use super::{Swap, add_default_block, swap_block, unknown_sheets};

    #[test]
    fn a_sheet_with_no_record_has_its_block_recognised_by_its_number_field() {
        let (mut doc, sheet) = sheet_with_frame();
        assert!(add_default_block(&mut doc, sheet, "Frame"));
        doc.set_layout_text(sheet, "TitleBlockGroup", "");
        assert!(unknown_sheets(&doc, &[sheet]).is_empty());
        let result = swap_block(&mut doc, &[sheet], "Frame", &[]);
        assert_eq!(
            result,
            Swap {
                swapped: 1,
                left_out: 0,
                unknown: Vec::new()
            }
        );
        let groups = doc.groups();
        assert_eq!(groups.len(), 1, "the old block is gone, the new one stands");
    }

    #[test]
    fn two_blocks_that_could_both_be_the_old_one_are_asked_for_and_a_pick_settles_it() {
        let (mut doc, sheet) = sheet_with_frame();
        assert!(add_default_block(&mut doc, sheet, "Frame"));
        assert!(add_default_block(&mut doc, sheet, "Frame"));
        doc.set_layout_text(sheet, "TitleBlockGroup", "");
        assert_eq!(unknown_sheets(&doc, &[sheet]), vec![sheet]);
        let first = doc.groups().into_iter().next().expect("a group");
        let result = swap_block(&mut doc, &[sheet], "Frame", &[(sheet, first)]);
        assert_eq!(result.unknown, Vec::<u64>::new());
        assert_eq!(result.swapped, 1);
    }
}

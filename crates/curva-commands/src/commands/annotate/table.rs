//! `Table`: a table of the model's doors, windows, walls or slabs, one row each with the columns of
//! its kind, placed where picked. The table is a text marked with `TABLE_KEY`; the document keeps
//! its lines in step with the objects it lists (`schedule.rs`), so a change to them changes the
//! table. Spaces, members and roofs are not offered here yet.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::{doors, slabs, walls, windows};
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::schedule::{self, FIELDS_KEY, GROUP_KEY, HEADING_KEY, KINDS_KEY, NUMBER_KEY};
use curva_document::schedule::{SCHEDULE_KEY, TABLE_KEY, TOTALS_KEY, View};
use curva_document::{Document, Object, Shape};

/// The option that puts a totals line at the foot of the table, on by default.
const TOTALS: &str = "Totals";
/// The option that puts the heading row, with the names of the columns, at the top, on by default.
const HEADING: &str = "Heading";
/// The option that puts objects of one size and level in one row, with their count and numbers.
const GROUP: &str = "Group";
/// The option that gives a number to each listed object that has none. Numbers already given stay.
const NUMBER: &str = "Number";
/// The option that names the kind of table. It is asked for first, so the table is not placed and
/// changed afterwards.
const KIND: &str = "Kind";
/// The kinds a table can be, as the choice offers them.
const KIND_WORDS: [&str; 4] = [DOORS, WINDOWS, WALLS, SLABS];
const DOORS: &str = "Doors";
const WINDOWS: &str = "Windows";
const WALLS: &str = "Walls";
const SLABS: &str = "Slabs";

/// A kind of table: its schedule's name, its label, the OPO type of its objects, and the prefix its
/// numbers start with.
struct Kind {
    schedule: &'static str,
    label: &'static str,
    type_key: &'static str,
    prefix: &'static str,
}

/// The kind a choice names. Doors are the first, so an unknown name is taken as doors.
fn kind_of(name: &str) -> Kind {
    match name {
        WINDOWS => Kind {
            schedule: "windows",
            label: WINDOWS,
            type_key: windows::WINDOW_TYPE,
            prefix: "W",
        },
        WALLS => Kind {
            schedule: "walls",
            label: WALLS,
            type_key: walls::WALL_TYPE,
            prefix: "WL",
        },
        SLABS => Kind {
            schedule: "slabs",
            label: SLABS,
            type_key: slabs::SLAB_TYPE,
            prefix: "S",
        },
        _ => Kind {
            schedule: "doors",
            label: DOORS,
            type_key: doors::DOOR_TYPE,
            prefix: "D",
        },
    }
}

/// The numbers the objects of a kind need: each one with no number gets the next after the highest
/// already given to its prefix, in level order and then in the model's order. A number that is there
/// is never changed.
fn given(object: &Object) -> String {
    object
        .user_text
        .get(NUMBER_KEY)
        .cloned()
        .unwrap_or_default()
}

fn numbers_for(doc: &Document, kind: &Kind) -> Vec<(u64, String)> {
    let mut next = doc
        .state()
        .objects
        .iter()
        .filter_map(|object| {
            let number = given(object);
            number
                .strip_prefix(kind.prefix)
                .and_then(|rest| rest.parse::<usize>().ok())
        })
        .max()
        .unwrap_or(0)
        + 1;
    let mut blank: Vec<(String, usize, u64)> = doc
        .state()
        .objects
        .iter()
        .enumerate()
        .filter_map(|(order, object)| {
            let Shape::Opo(opo) = &object.shape else {
                return None;
            };
            if opo.opo_type != kind.type_key || !given(object).is_empty() {
                return None;
            }
            let level = opo
                .level
                .as_ref()
                .and_then(|on| doc.state().levels.get(on.id))
                .map_or_else(String::new, |found| found.name.clone());
            Some((level, order, object.id))
        })
        .collect();
    blank.sort();
    blank
        .into_iter()
        .map(|(_, _, id)| {
            let number = format!("{}{next:02}", kind.prefix);
            next += 1;
            (id, number)
        })
        .collect()
}

/// The user text that marks a table and keeps its view of the model.
fn marks(kind: &Kind, list: &str, options: [bool; 3]) -> Vec<(String, String)> {
    let flag = |on: bool| String::from(if on { "1" } else { "0" });
    let kinds = format!("{}={}", kind.label, kind.type_key);
    vec![
        (TABLE_KEY.to_owned(), "1".to_owned()),
        (SCHEDULE_KEY.to_owned(), kind.schedule.to_owned()),
        (KINDS_KEY.to_owned(), kinds),
        (FIELDS_KEY.to_owned(), list.to_owned()),
        (HEADING_KEY.to_owned(), flag(options[0])),
        (TOTALS_KEY.to_owned(), flag(options[1])),
        (GROUP_KEY.to_owned(), flag(options[2])),
    ]
}

/// The recipe.
#[derive(Default)]
pub struct Table;

impl Recipe for Table {
    const NAME: &'static str = "table";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(TOTALS, true),
        OptionDef::toggle(HEADING, true),
        OptionDef::toggle(GROUP, false),
        OptionDef::toggle(NUMBER, false),
        OptionDef::name(KIND, DOORS),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == KIND).then(|| KIND_WORDS.map(str::to_owned).to_vec())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::choice("prompt.table.kind", KIND, &KIND_WORDS),
            StepDef::point("prompt.table.place").offering(&[TOTALS, HEADING, GROUP, NUMBER, KIND]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(at) = point(cx, 1) else {
            return Ok(Made::default());
        };
        let [x, y] = cx.plane();
        let height = usual_height(cx.doc);
        let kind = kind_of(&cx.name(KIND));
        let (heading, totals, group) = (cx.toggle(HEADING), cx.toggle(TOTALS), cx.toggle(GROUP));
        let list = schedule::default_fields(kind.schedule);
        let kinds = format!("{}={}", kind.label, kind.type_key);
        let view = View {
            group,
            ..View::default()
        };
        let (content, heading_rows, total_rows) =
            schedule::words(cx.doc, &kinds, kind.schedule, list, heading, totals, &view);
        let aligns: Vec<TextAlign> = schedule::chosen(kind.schedule, list)
            .iter()
            .map(|field| field.align)
            .collect();
        let columns = schedule::columns(&content, &aligns, None, height);
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content,
            origin: at,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
            columns,
            heading_rows,
            total_rows,
        })));
        made.edits.push(Edit::UserText(vec![(
            0,
            marks(&kind, list, [heading, totals, group]),
        )]));
        if cx.toggle(NUMBER) {
            let numbers = numbers_for(cx.doc, &kind);
            if !numbers.is_empty() {
                made.edits.push(Edit::SetNumbers(numbers));
            }
        }
        Ok(made)
    }
}

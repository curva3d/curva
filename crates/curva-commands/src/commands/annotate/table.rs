//! `Table`: a table of the model's doors, windows, walls or slabs, one row each with the columns of
//! its kind, placed where picked. The table is a text marked with `TABLE_KEY`; the document keeps
//! its lines in step with the objects it lists (`schedule.rs`), so a change to them changes the
//! table. Spaces, members and roofs are not offered here yet.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::{doors, slabs, walls, windows};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::schedule::{
    self, FIELDS_KEY, GROUP_KEY, HEADING_KEY, KINDS_KEY, LEVEL_FILTER_KEY, SORT_DESC_KEY, SORT_KEY,
};
use curva_document::schedule::{SCHEDULE_KEY, TABLE_KEY, TOTALS_KEY, View};

/// The option that puts a totals line at the foot of the table, off by default.
const TOTALS: &str = "Totals";
/// The option that puts the heading row, with the names of the columns, at the top, on by default.
const HEADING: &str = "Heading";
/// The option that puts objects of one size and level in one row, with their count and numbers.
const GROUP: &str = "Group";
/// The option that lists only the objects on one level, by its name. Empty lists every level.
const LEVEL: &str = "Level";
/// The option that sorts the rows by one of the table's own columns, named by its heading.
const SORT: &str = "Sort";
/// The second column the rows are sorted by, when the first is the same.
const THEN: &str = "ThenBy";
/// Only the rows where a column is a value: `Column=value`, the column by its heading.
const FILTER: &str = "Filter";
/// How many rows to leave out from the top: the table carries on from that row, under its heading.
const CONTINUE: &str = "ContinueFrom";
/// The option that puts the sorted rows in ascending or descending order.
const ORDER: &str = "Order";
const NONE: &str = "None";
const ASCENDING: &str = "Ascending";
const DESCENDING: &str = "Descending";
/// The option that gives a number to each listed object that has none. Numbers already given stay.
const NUMBER: &str = "Number";
/// The option that names the kind of table. It is asked for first, so the table is not placed and
/// changed afterwards.
const KIND: &str = "Kind";
/// The kinds a table can be, as the choice offers them.
const MATERIALS: &str = "Materials";
const COLUMNS: &str = "Columns";
const BEAMS: &str = "Beams";
/// The OPO type a beam is kept as, as the beam command makes it.
const BEAM_TYPE: &str = "IfcBeam";
const KIND_WORDS: [&str; 9] = [DOORS, WINDOWS, WALLS, SLABS, ROOMS, ROOFS, MATERIALS, COLUMNS, BEAMS];
const DOORS: &str = "Doors";
const WINDOWS: &str = "Windows";
const WALLS: &str = "Walls";
const SLABS: &str = "Slabs";
const ROOMS: &str = "Rooms";
const ROOFS: &str = "Roofs";
/// The OPO type a roof is kept as, as the roof command makes it.
const ROOF_TYPE_KEY: &str = "IfcRoof";
/// What the Number option gives: nothing, the blank numbers only, or every number afresh.
const NUMBER_WORDS: [&str; 3] = ["Off", "Blank", "All"];

/// A kind of table: its schedule's name, its label, and the OPO type of its objects.
struct Kind {
    schedule: &'static str,
    label: &'static str,
    type_key: &'static str,
}

/// The kind a choice names. Doors are the first, so an unknown name is taken as doors.
fn kind_of(name: &str) -> Kind {
    match name {
        MATERIALS => Kind {
            schedule: "materials",
            label: "Material",
            type_key: walls::WALL_TYPE,
        },
        ROOFS => Kind {
            schedule: "roofs",
            label: "Roof",
            type_key: ROOF_TYPE_KEY,
        },
        ROOMS => Kind {
            schedule: "rooms",
            label: "Room",
            type_key: "room",
        },
        WINDOWS => Kind {
            schedule: "windows",
            label: WINDOWS,
            type_key: windows::WINDOW_TYPE,
        },
        WALLS => Kind {
            schedule: "walls",
            label: WALLS,
            type_key: walls::WALL_TYPE,
        },
        SLABS => Kind {
            schedule: "slabs",
            label: SLABS,
            type_key: slabs::SLAB_TYPE,
        },
        COLUMNS => Kind {
            schedule: "columns",
            label: "Column",
            type_key: curva_document::opo::COLUMN_TYPE,
        },
        BEAMS => Kind {
            schedule: "beams",
            label: "Beam",
            type_key: BEAM_TYPE,
        },
        _ => Kind {
            schedule: "doors",
            label: DOORS,
            type_key: doors::DOOR_TYPE,
        },
    }
}

/// The user text that marks a table and keeps its view of the model.
fn marks(kind: &Kind, list: &str, options: [bool; 3], view: &View<'_>) -> Vec<(String, String)> {
    let flag = |on: bool| String::from(if on { "1" } else { "0" });
    let kinds = format!("{}={}", kind.label, kind.type_key);
    let mut marks = vec![
        (TABLE_KEY.to_owned(), "1".to_owned()),
        (SCHEDULE_KEY.to_owned(), kind.schedule.to_owned()),
        (KINDS_KEY.to_owned(), kinds),
        (FIELDS_KEY.to_owned(), list.to_owned()),
        (HEADING_KEY.to_owned(), flag(options[0])),
        (TOTALS_KEY.to_owned(), flag(options[1])),
        (GROUP_KEY.to_owned(), flag(options[2])),
    ];
    if !view.level.is_empty() {
        marks.push((LEVEL_FILTER_KEY.to_owned(), view.level.to_owned()));
    }
    if !view.then.is_empty() {
        marks.push((schedule::THEN_KEY.to_owned(), view.then.to_owned()));
    }
    if !view.only.is_empty() {
        marks.push((schedule::ONLY_KEY.to_owned(), view.only.to_owned()));
    }
    if !view.sort.is_empty() {
        marks.push((SORT_KEY.to_owned(), view.sort.to_owned()));
        marks.push((SORT_DESC_KEY.to_owned(), flag(view.descending)));
    }
    marks
}

/// The marks with the rows a table carries on from, when it carries on from one.
fn with_from(mut marks: Vec<(String, String)>, from: usize) -> Vec<(String, String)> {
    if from > 0 {
        marks.push((schedule::FROM_KEY.to_owned(), from.to_string()));
    }
    marks
}

/// The filter as `key=value`, the column named by its heading; empty when the text has no `=`.
fn filter_text(kind: &Kind, text: &str) -> String {
    let Some((title, value)) = text.split_once('=') else {
        return String::new();
    };
    schedule::chosen(kind.schedule, schedule::default_fields(kind.schedule))
        .iter()
        .find(|field| field.title.eq_ignore_ascii_case(title.trim()))
        .map_or_else(String::new, |field| format!("{}={}", field.key, value))
}

/// The key of the column a sort heading names, among the kind's own columns; empty for none.
fn sort_key(kind: &Kind, heading: &str) -> String {
    schedule::chosen(kind.schedule, schedule::default_fields(kind.schedule))
        .iter()
        .find(|field| field.title == heading)
        .map_or_else(String::new, |field| field.key.to_owned())
}

/// The recipe.
#[derive(Default)]
pub struct Table;

impl Recipe for Table {
    const NAME: &'static str = "table";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(TOTALS, false),
        OptionDef::toggle(HEADING, true),
        OptionDef::toggle(GROUP, false),
        OptionDef::name(LEVEL, ""),
        OptionDef::name(SORT, NONE),
        OptionDef::name(ORDER, ASCENDING),
        OptionDef::name(THEN, NONE),
        OptionDef::name(FILTER, ""),
        OptionDef::name(CONTINUE, "0"),
        OptionDef::name(NUMBER, "Off"),
        OptionDef::name(KIND, DOORS),
    ];

    fn choices(&self, cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            NUMBER => Some(NUMBER_WORDS.map(str::to_owned).to_vec()),
            SORT | THEN => {
                let kind = kind_of(&cx.name(KIND));
                let columns =
                    schedule::chosen(kind.schedule, schedule::default_fields(kind.schedule));
                let mut words = vec![NONE.to_owned()];
                words.extend(columns.iter().map(|field| field.title.to_owned()));
                Some(words)
            }
            ORDER => Some(vec![ASCENDING.to_owned(), DESCENDING.to_owned()]),
            _ => None,
        }
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::choice("prompt.table.kind", KIND, &KIND_WORDS),
            StepDef::point("prompt.table.place").offering(&[
                TOTALS, HEADING, GROUP, LEVEL, SORT, THEN, FILTER, CONTINUE, ORDER, NUMBER, KIND,
            ]),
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
        let name = cx.name(KIND);
        if !KIND_WORDS.iter().any(|word| *word == name) {
            return Err(Message::with("error.table.kind", vec![name]));
        }
        let kind = kind_of(&name);
        let (heading, totals, group) = (cx.toggle(HEADING), cx.toggle(TOTALS), cx.toggle(GROUP));
        let level = cx.name(LEVEL);
        let list = schedule::default_fields(kind.schedule);
        let kinds = format!("{}={}", kind.label, kind.type_key);
        let sort = sort_key(&kind, &cx.name(SORT));
        let then = sort_key(&kind, &cx.name(THEN));
        let only = filter_text(&kind, &cx.name(FILTER));
        let from = cx.name(CONTINUE).parse::<usize>().unwrap_or(0);
        let view = View {
            then: &then,
            only: &only,
            group,
            level: &level,
            sort: &sort,
            descending: cx.name(ORDER) == DESCENDING,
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
            with_from(marks(&kind, list, [heading, totals, group], &view), from),
        )]));
        let mode = cx.name(NUMBER);
        if mode != "Off" {
            let types = [kind.type_key];
            let prefix = schedule::prefix_of(kind.schedule);
            let numbers = if mode == "All" {
                schedule::renumbering(cx.doc, prefix, &types)
            } else {
                schedule::numbering(cx.doc, prefix, &types)
            };
            if !numbers.is_empty() {
                made.edits.push(Edit::SetNumbers(numbers));
            }
        }
        Ok(made)
    }
}

#[cfg(test)]
mod level_tests {
    use super::marks;
    use curva_document::schedule::{LEVEL_FILTER_KEY, SORT_DESC_KEY, SORT_KEY, View};

    #[test]
    fn a_level_chosen_for_a_table_is_kept_with_it() {
        let kind = super::kind_of("Doors");
        let level = View {
            then: "",
            only: "",
            level: "First floor",
            ..View::default()
        };
        let chosen = marks(&kind, "", [true, true, false], &level);
        assert!(chosen.contains(&(LEVEL_FILTER_KEY.to_owned(), "First floor".to_owned())));
        let all = marks(&kind, "", [true, true, false], &View::default());
        assert!(!all.iter().any(|(key, _)| key == LEVEL_FILTER_KEY));
    }

    #[test]
    fn a_sort_chosen_for_a_table_is_kept_with_its_order() {
        let kind = super::kind_of("Doors");
        let sorted = View {
            then: "",
            only: "",
            sort: "width",
            descending: true,
            ..View::default()
        };
        let kept = marks(&kind, "", [true, true, false], &sorted);
        assert!(kept.contains(&(SORT_KEY.to_owned(), "width".to_owned())));
        assert!(kept.contains(&(SORT_DESC_KEY.to_owned(), "1".to_owned())));
    }
}

#[cfg(test)]
mod sheet_height_tests {
    use crate::commands::annotate::text::usual_height;
    use curva_document::Document;

    #[test]
    fn a_table_on_a_sheet_is_as_tall_as_the_text_height_on_paper() {
        let mut doc = Document::default();
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        let style = doc.annotation_style(doc.current_annotation_style());
        let unit = doc.layout(sheet).unwrap().unit;
        assert!((usual_height(&doc) * unit.millimetres() - style.text_height).abs() < 1e-9);
    }
}

#[cfg(test)]
mod stored_area_tests {
    use crate::commands::run;
    use curva_architecture::slabs::SLAB_TYPE;
    use curva_document::schedule::{View, rows};
    use curva_document::schedule_fields::{Field, fields_of};
    use curva_document::{Document, Unit};

    /// The area cell of the one slab in the document, from the schedule's own rows.
    fn slab_area(doc: &Document) -> String {
        let fields: Vec<&Field> = fields_of("slabs")
            .iter()
            .filter(|field| field.key == "area")
            .collect();
        let view = View {
            then: "",
            only: "",
            level: "",
            sort: "",
            descending: false,
            group: false,
        };
        rows(doc, &[SLAB_TYPE.to_owned()], "slabs", &fields, &view)[0][0].clone()
    }

    #[test]
    fn a_four_by_three_metre_slab_has_twelve_square_metres_in_a_millimetre_model() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "slab",
                "offset",
                "3000",
                "0,0",
                "4000,0",
                "4000,3000",
                "0,3000",
                "",
            ],
        );
        assert_eq!(slab_area(&doc), "12.00");
    }

    #[test]
    fn a_four_by_three_metre_slab_has_twelve_square_metres_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        run(
            &mut doc,
            &["slab", "offset", "3", "0,0", "4,0", "4,3", "0,3", ""],
        );
        assert_eq!(slab_area(&doc), "12.00");
    }
}

#[cfg(test)]
mod wall_volume_tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::schedule::{View, layer_takeoff, rows};
    use curva_document::schedule_fields::{Field, fields_of};
    use curva_document::{Document, Unit};

    /// The one cell of a column in the walls schedule's own rows, for the one wall.
    fn wall_cell(doc: &Document, key: &str) -> String {
        let fields: Vec<&Field> = fields_of("walls")
            .iter()
            .filter(|field| field.key == key)
            .collect();
        let view = View {
            then: "",
            only: "",
            level: "",
            sort: "",
            descending: false,
            group: false,
        };
        rows(doc, &[WALL_TYPE.to_owned()], "walls", &fields, &view)[0][0].clone()
    }

    #[test]
    fn a_five_by_three_metre_concrete_wall_is_fifteen_square_metres_and_three_cubic_in_mm() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "type", "Concrete 200", "0,0", "5000,0", ""],
        );
        assert_eq!(wall_cell(&doc, "net"), "15.00");
        assert_eq!(wall_cell(&doc, "volume"), "3.00");
        let takeoff = layer_takeoff(&doc, &[WALL_TYPE], 1.0, "");
        assert_eq!(takeoff.len(), 1);
        assert_eq!(format!("{:.2}", takeoff[0].1), "15.00");
        assert_eq!(format!("{:.2}", takeoff[0].2), "3.00");
    }

    #[test]
    fn a_five_by_three_metre_concrete_wall_is_fifteen_square_metres_and_three_cubic_in_metres() {
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        run(
            &mut doc,
            &["wall", "type", "Concrete 200", "0,0", "5,0", ""],
        );
        assert_eq!(wall_cell(&doc, "net"), "15.00");
        assert_eq!(wall_cell(&doc, "volume"), "3.00");
    }
}

#[cfg(test)]
mod materials_table_tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::schedule::{View, rows};
    use curva_document::schedule_fields::fields_of;

    #[test]
    fn the_materials_table_gives_each_material_its_area_and_volume_in_field_order() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &["wall", "type", "Concrete 200", "0,0", "5000,0", ""],
        );
        let fields: Vec<_> = fields_of("materials").iter().collect();
        let view = View {
            then: "",
            only: "",
            level: "",
            sort: "",
            descending: false,
            group: false,
        };
        let table = rows(&doc, &[], "materials", &fields, &view);
        assert_eq!(table.len(), 1);
        assert_eq!(table[0][1], "15.00");
        assert_eq!(table[0][2], "3.00");
    }
}

/// `TableContinue`: the rest of a placed table, on another sheet. It shows the rows after the last
/// row the picked table shows, under the same heading, and stays linked to that table: when the
/// first sheet's rows change, this one follows. The first sheet's rows are set in its Properties.
#[derive(Default)]
pub struct ContinueTable;

impl Recipe for ContinueTable {
    const NAME: &'static str = "tablecontinue";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.tablecontinue.table"),
            StepDef::point("prompt.tablecontinue.place"),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let Some(&first) = ids.first() else {
            return Ok(Made::default());
        };
        let Some(object) = cx.doc.state().objects.iter().find(|o| o.id == first) else {
            return Ok(Made::default());
        };
        let is_table = object.user_text.contains_key(TABLE_KEY)
            && matches!(object.shape, Shape::Annotation(Annotation::Text(_)));
        if !is_table {
            return Err(Message::new("error.tablecontinue.not_a_table"));
        }
        let Some(at) = point(cx, 1) else {
            return Ok(Made::default());
        };
        let [x, y] = cx.plane();
        let height = usual_height(cx.doc);
        // The rest starts as the first table is, with its own sheet's rows left for all of them.
        let mut marks: Vec<(String, String)> = object
            .user_text
            .iter()
            .filter(|(key, _)| {
                key.as_str() != schedule::PAGE_ROWS_KEY && key.as_str() != schedule::CONTINUES_KEY
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        marks.push((schedule::CONTINUES_KEY.to_owned(), first.to_string()));
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content: String::new(),
            origin: at,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
            columns: Vec::new(),
            heading_rows: 0,
            total_rows: 0,
        })));
        made.edits.push(Edit::UserText(vec![(0, marks)]));
        let shows_all = schedule::Settings::of(&object.user_text).is_some_and(|s| s.rows == 0);
        if shows_all {
            made.message = Some(Message::new("done.tablecontinue.set_rows"));
        }
        Ok(made)
    }
}

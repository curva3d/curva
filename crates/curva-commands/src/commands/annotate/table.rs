//! `Table`: a table of the model's spaces, each line their name and area, with the doors, windows
//! and walls counted and any columns picked, and a total, placed where picked. A schedule instead
//! lists the doors or the windows, one row each, with the columns chosen for it (`schedule.rs`).
//! The table is a text marked with `TABLE_KEY`; the document keeps its lines in step with the
//! spaces and the objects counted, so a change to either changes the table (spec
//! `visualarq-documentation.md` §2: `Table`).

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::{doors, members, roofs, slabs, walls, windows};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Column, Text, TextAlign};
use curva_document::schedule::{self, FIELDS_KEY, SCHEDULE_KEY};
use curva_document::spaces::{
    COLUMNS_KEY, HEADING_KEY, KINDS_KEY, TABLE_KEY, TOTALS_KEY, table_columns, table_layout,
};

/// The option that puts a totals line at the foot of the table, on by default.
const TOTALS: &str = "Totals";
/// The option that puts the heading row, with the names of the columns, at the top of the table, on by default.
const HEADING: &str = "Heading";
/// The way of making that lists the spaces, with the openings and walls counted: the default.
const SUMMARY: &str = "Summary";
/// The way of making that lists the doors, one row each.
const DOORS: &str = "Doors";
/// The way of making that lists the windows, one row each.
const WINDOWS: &str = "Windows";
/// The way of making that lists the spaces, one row each.
const SPACES: &str = "Spaces";
/// The way of making that lists the walls, one row each.
const WALLS: &str = "Walls";
/// The ways of making that list the columns and the beams, one row each.
const COLUMNS: &str = "Columns";
const BEAMS: &str = "Beams";
/// The ways of making that list the slabs and the roofs, one row each.
const SLABS: &str = "Slabs";
const ROOFS: &str = "Roofs";
/// The option that names the kind of table. It is asked for first, so a table is not placed as a
/// summary and changed afterwards.
const KIND: &str = "Kind";
/// The kinds a table can be, as the choice offers them: the summary first.
const KIND_WORDS: [&str; 9] = [
    SUMMARY, DOORS, WINDOWS, SPACES, WALLS, COLUMNS, BEAMS, SLABS, ROOFS,
];

/// The openings and walls a summary counts, each as its label and its OPO type.
const COUNTED: [(&str, &str); 3] = [
    ("Doors", doors::DOOR_TYPE),
    ("Windows", windows::WINDOW_TYPE),
    ("Walls", walls::WALL_TYPE),
];

/// The recipe.
#[derive(Default)]
pub struct Table;

impl Recipe for Table {
    const NAME: &'static str = "table";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::toggle(TOTALS, true),
        OptionDef::toggle(HEADING, true),
        OptionDef::name(KIND, SUMMARY),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == KIND).then(|| KIND_WORDS.map(str::to_owned).to_vec())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::choice("prompt.table.kind", KIND, &KIND_WORDS),
            StepDef::objects("prompt.table.columns").optional(),
            StepDef::point("prompt.table.place").offering(&[TOTALS, HEADING, KIND]),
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
        let kind = cx.name(KIND);
        let laid = match kind.as_str() {
            DOORS => scheduled(cx, "doors", Some(("Doors", doors::DOOR_TYPE)), height),
            SPACES => scheduled(cx, "spaces", None, height),
            WALLS => scheduled(cx, "walls", Some(("Walls", walls::WALL_TYPE)), height),
            COLUMNS => scheduled(
                cx,
                "columns",
                Some(("Columns", members::COLUMN_TYPE)),
                height,
            ),
            BEAMS => scheduled(cx, "beams", Some(("Beams", members::BEAM_TYPE)), height),
            SLABS => scheduled(cx, "slabs", Some(("Slabs", slabs::SLAB_TYPE)), height),
            ROOFS => scheduled(cx, "roofs", Some(("Roofs", roofs::ROOF_TYPE)), height),
            WINDOWS => scheduled(
                cx,
                "windows",
                Some(("Windows", windows::WINDOW_TYPE)),
                height,
            ),
            _ => summary(cx, height),
        };
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            columns: laid.columns,
            heading_rows: laid.heading_rows,
            total_rows: laid.total_rows,
            content: laid.content,
            origin: at,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
        })));
        made.edits.push(Edit::UserText(vec![(0, laid.keep)]));
        Ok(made)
    }
}

/// A table as it is laid out: its text, the rows its rules sit under, its column widths, and the
/// user text that keeps it.
struct Laid {
    content: String,
    heading_rows: usize,
    total_rows: usize,
    columns: Vec<Column>,
    keep: Vec<(String, String)>,
}

/// The summary table: the spaces, the counted openings and walls, and the picked columns.
fn summary(cx: &Context<'_>, height: f64) -> Laid {
    let totals = cx.toggle(TOTALS);
    let heading = cx.toggle(HEADING);
    let kinds = COUNTED
        .iter()
        .map(|(label, kind)| format!("{label}={kind}"))
        .collect::<Vec<_>>()
        .join(";");
    let columns = objects(cx, 0).to_vec();
    let picked = columns
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let (content, heading_rows, total_rows) =
        table_layout(cx.doc, &kinds, &columns, totals, heading);
    Laid {
        columns: table_columns(&content, None, height),
        content,
        heading_rows,
        total_rows,
        keep: vec![
            (TABLE_KEY.to_owned(), "1".to_owned()),
            (KINDS_KEY.to_owned(), kinds),
            (COLUMNS_KEY.to_owned(), picked),
            (TOTALS_KEY.to_owned(), flag(totals)),
            (HEADING_KEY.to_owned(), flag(heading)),
        ],
    }
}

/// A schedule of one kind of object, with the default columns for it.
fn scheduled(cx: &Context<'_>, name: &str, kind: Option<(&str, &str)>, height: f64) -> Laid {
    let heading = cx.toggle(HEADING);
    let kinds = kind.map_or_else(String::new, |(label, kind)| format!("{label}={kind}"));
    let list = schedule::default_fields(name);
    let content = schedule::words(
        cx.doc,
        &kinds,
        name,
        list,
        heading,
        &schedule::View::default(),
    );
    let aligns: Vec<TextAlign> = schedule::columns_for(cx.doc, name, list)
        .iter()
        .map(|field| field.align)
        .collect();
    Laid {
        columns: schedule::columns(&content, &aligns, None, height),
        content,
        heading_rows: usize::from(heading),
        total_rows: 0,
        keep: vec![
            (TABLE_KEY.to_owned(), "1".to_owned()),
            (KINDS_KEY.to_owned(), kinds),
            (SCHEDULE_KEY.to_owned(), name.to_owned()),
            (FIELDS_KEY.to_owned(), list.to_owned()),
            (HEADING_KEY.to_owned(), flag(heading)),
        ],
    }
}

/// `1` for on, `0` for off, as the user text keeps an option.
fn flag(on: bool) -> String {
    if on { "1" } else { "0" }.to_owned()
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::{doors, walls, windows};
    use curva_document::annotation::Annotation;
    use curva_document::opo::OpoObject;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn rectangle(doc: &mut Document, width: f64, height: f64) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, height, 0.0],
            [0.0, height, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    fn table_text(doc: &Document) -> String {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.clone())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_table_lists_each_space_with_its_area() {
        let mut doc = Document::default();
        let kitchen = rectangle(&mut doc, 6000.0, 4000.0);
        let hall = rectangle(&mut doc, 3000.0, 4000.0);
        doc.select(&[kitchen]);
        run(&mut doc, &["Space"]);
        doc.select(&[hall]);
        run(&mut doc, &["Space"]);
        run(&mut doc, &["Table", "20000,0"]);
        let table = table_text(&doc);
        assert!(table.contains("24.00 m2"), "{table}");
        assert!(table.contains("12.00 m2"), "{table}");
    }

    #[test]
    fn a_table_follows_a_space_that_changes() {
        let mut doc = Document::default();
        let kitchen = rectangle(&mut doc, 6000.0, 4000.0);
        doc.select(&[kitchen]);
        run(&mut doc, &["Space"]);
        run(&mut doc, &["Table", "20000,0"]);
        doc.replace_shape(
            kitchen,
            Shape::Curve(
                Curve::polyline(
                    vec![
                        [0.0, 0.0, 0.0],
                        [3000.0, 0.0, 0.0],
                        [3000.0, 4000.0, 0.0],
                        [0.0, 4000.0, 0.0],
                    ],
                    true,
                )
                .unwrap(),
            ),
        );
        doc.refresh_history();
        let table = table_text(&doc);
        assert!(table.contains("12.00 m2"), "{table}");
        assert!(!table.contains("24.00 m2"), "{table}");
    }

    #[test]
    fn a_table_counts_doors_windows_walls_and_the_columns_picked() {
        let mut doc = Document::default();
        doc.add_opo(OpoObject::new(doors::DOOR_TYPE));
        doc.add_opo(OpoObject::new(doors::DOOR_TYPE));
        doc.add_opo(OpoObject::new(windows::WINDOW_TYPE));
        doc.add_opo(OpoObject::new(walls::WALL_TYPE));
        let column = rectangle(&mut doc, 300.0, 300.0);
        doc.select(&[column]);
        run(&mut doc, &["Table", "20000,0"]);
        let table = table_text(&doc);
        assert!(table.contains("Doors\t2"), "{table}");
        assert!(table.contains("Windows\t1"), "{table}");
        assert!(table.contains("Walls\t1"), "{table}");
        assert!(table.contains("Columns\t1"), "{table}");
        assert!(table.contains("Total\t5"), "{table}");
    }
}

#[cfg(test)]
mod schedule_tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};

    /// The text of the first table in the document: its lines, one row each.
    fn table_lines(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.lines().map(str::to_owned).collect())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_door_schedule_joins_doors_of_one_size_into_one_row_with_a_count() {
        let mut doc = Document::default();
        run(&mut doc, &["door", "1500,0"]);
        run(&mut doc, &["door", "6000,2000"]);
        run(&mut doc, &["Table", "Doors", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(
            lines.len(),
            2,
            "a heading and one row for both doors: {lines:?}"
        );
        assert_eq!(lines[0], "Tag\tWidth (mm)\tHeight (mm)\tCount");
        let cells: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!(cells.len(), 4, "{lines:?}");
        assert_eq!(cells[3], "2", "both doors counted: {lines:?}");
        assert!(
            cells[1].chars().all(|c| c.is_ascii_digit()),
            "a width in millimetres: {lines:?}"
        );
    }

    #[test]
    fn a_window_schedule_lists_the_windows_and_keeps_its_columns_with_the_table() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "4000,0", ""]);
        run(&mut doc, &["window", "2000,300"]);
        run(&mut doc, &["Table", "Windows", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(lines.len(), 2, "a heading and one window: {lines:?}");
        assert!(lines[1].ends_with("\t1"), "{lines:?}");
    }
}

#[cfg(test)]
mod space_schedule_tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn rectangle(doc: &mut Document, width: f64, height: f64) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, height, 0.0],
            [0.0, height, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    fn table_lines(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.lines().map(str::to_owned).collect())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_space_schedule_lists_each_space_with_its_area_in_square_metres() {
        let mut doc = Document::default();
        let kitchen = rectangle(&mut doc, 6000.0, 4000.0);
        let hall = rectangle(&mut doc, 3000.0, 4000.0);
        doc.select(&[kitchen]);
        run(&mut doc, &["Space"]);
        doc.select(&[hall]);
        run(&mut doc, &["Space"]);
        run(&mut doc, &["Table", "Spaces", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(lines.len(), 3, "a heading and two spaces: {lines:?}");
        assert_eq!(lines[0], "Name\tLevel\tArea (m2)\tCount");
        let areas: Vec<&str> = lines[1..]
            .iter()
            .map(|line| line.split('\t').nth(2).unwrap_or(""))
            .collect();
        assert!(
            areas.contains(&"24.00") && areas.contains(&"12.00"),
            "{lines:?}"
        );
    }

    #[test]
    fn two_spaces_of_one_size_join_into_one_row_with_a_count() {
        let mut doc = Document::default();
        let first = rectangle(&mut doc, 3000.0, 3000.0);
        let second = rectangle(&mut doc, 3000.0, 3000.0);
        doc.select(&[first]);
        run(&mut doc, &["Space"]);
        doc.select(&[second]);
        run(&mut doc, &["Space"]);
        run(&mut doc, &["Table", "Spaces", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[1].ends_with("\t2"), "{lines:?}");
    }
}

#[cfg(test)]
mod wall_schedule_tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};

    fn table_lines(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.lines().map(str::to_owned).collect())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_wall_schedule_gives_length_height_thickness_and_areas_in_their_units() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "3000", "0,0", "4000,0", ""]);
        run(&mut doc, &["Table", "Walls", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(lines.len(), 2, "a heading and one wall: {lines:?}");
        assert_eq!(
            lines[0],
            "Style\tLength (m)\tHeight (mm)\tGross area (m2)\tNet area (m2)\tCount"
        );
        let cells: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!(cells[1], "4.000", "{lines:?}");
        assert_eq!(cells[2], "3000", "{lines:?}");
        assert_eq!(cells[3], "12.00", "{lines:?}");
        assert_eq!(cells[5], "1", "{lines:?}");
    }
}

#[cfg(test)]
mod member_schedule_tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};

    fn table_lines(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.lines().map(str::to_owned).collect())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_beam_schedule_gives_size_and_length_and_joins_beams_of_one_size() {
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "6000,0"]);
        run(&mut doc, &["beam", "0,2000", "6000,2000"]);
        run(&mut doc, &["Table", "Beams", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(
            lines.len(),
            2,
            "a heading and one row for both beams: {lines:?}"
        );
        assert_eq!(lines[0], "Style\tSize (mm)\tLength (m)\tCount");
        let cells: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!(cells[2], "6.000", "{lines:?}");
        assert_eq!(cells[3], "2", "{lines:?}");
    }
}

#[cfg(test)]
mod slab_schedule_tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};

    fn table_lines(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.lines().map(str::to_owned).collect())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_slab_schedule_gives_its_footprint_in_square_metres() {
        let mut doc = Document::default();
        run(&mut doc, &["slab", "0,0", "6000,0", "6000,4000", ""]);
        run(&mut doc, &["Table", "Slabs", "20000,0"]);
        let lines = table_lines(&doc);
        assert_eq!(lines.len(), 2, "a heading and one slab: {lines:?}");
        assert_eq!(lines[0], "Style\tThickness (mm)\tArea (m2)\tCount");
        let cells: Vec<&str> = lines[1].split('\t').collect();
        assert_eq!(cells[2], "24.00", "{lines:?}");
        assert_eq!(cells[3], "1", "{lines:?}");
    }
}

#[cfg(test)]
mod roof_volume_tests {
    use crate::commands::run;
    use curva_architecture::roofs::ROOF_TYPE;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::TABLE_KEY;
    use curva_document::{Document, Shape};

    /// A roof's built solids in cubic metres: the sum of their volumes, in the model's units.
    fn built_volume_m3(doc: &Document, roof: u64) -> f64 {
        let per_unit = doc.state().unit.millimetres();
        let units: f64 = doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == roof)
            .and_then(|o| o.shape.as_instance())
            .map(|i| {
                doc.instance_shapes(&i)
                    .iter()
                    .filter_map(|(s, _)| s.body().map(|b| b.volume().unwrap()))
                    .sum()
            })
            .unwrap_or(0.0);
        units * (per_unit / 1000.0).powi(3)
    }

    /// The first table's lines.
    fn table_lines(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(TABLE_KEY) =>
                {
                    Some(text.content.lines().map(str::to_owned).collect())
                }
                _ => None,
            })
            .expect("a table")
    }

    #[test]
    fn a_roof_schedule_volume_is_its_built_solids_when_its_layers_are_square_to_the_slope() {
        // The schedule takes the sloped area times the layers' thicknesses. That is the solids' volume
        // only if the engine measures each layer square to the slope, not up the vertical; this test
        // is where that is checked, and it runs in the cloud lane.
        let mut doc = Document::default();
        run(&mut doc, &["roof", "3Point", "0,0", "6000,0", "3000,4000"]);
        let roof = doc
            .state()
            .objects
            .iter()
            .rev()
            .find(|o| matches!(&o.shape, Shape::Opo(opo) if opo.opo_type == ROOF_TYPE))
            .map(|o| o.id)
            .expect("a roof");
        run(&mut doc, &["Table", "Roofs", "20000,0"]);
        let lines = table_lines(&doc);
        let cells: Vec<&str> = lines[1].split('\t').collect();
        let scheduled: f64 = cells[3].parse().expect("a volume in m3");
        let built = built_volume_m3(&doc, roof);
        assert!(
            (scheduled - built).abs() <= built * 0.02,
            "schedule {scheduled} m3 against built {built} m3: {lines:?}"
        );
    }
}

#[cfg(test)]
mod member_volume_tests {
    use crate::commands::run;
    use curva_architecture::members::BEAM_TYPE;
    use curva_document::Document;
    use curva_document::schedule::{self, View};

    #[test]
    fn a_beam_schedule_offers_its_volume_in_cubic_metres() {
        // A 300 by 300 mm beam, 6 m long: 0.54 m3.
        let mut doc = Document::default();
        run(&mut doc, &["beam", "0,0", "6000,0"]);
        let kinds = format!("Beams={BEAM_TYPE}");
        let words = schedule::words(&doc, &kinds, "beams", "volume", false, &View::default());
        assert_eq!(words, "0.54");
    }
}

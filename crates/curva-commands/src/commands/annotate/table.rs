//! `Table`: a table of the model's spaces, each line their name and area, with the doors, windows
//! and walls counted and any columns picked, and a total, placed where picked. The table is a text
//! marked with `TABLE_KEY`; the document keeps its lines in step with the spaces and the objects
//! counted, so a change to either changes the table (spec `visualarq-documentation.md` §2: `Table`).

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::{doors, walls, windows};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::spaces::{
    COLUMNS_KEY, HEADING_KEY, KINDS_KEY, TABLE_KEY, TOTALS_KEY, table_columns, table_layout,
};

/// The option that puts a totals line at the foot of the table, on by default.
const TOTALS: &str = "Totals";
/// The option that puts the heading row, with the names of the columns, at the top of the table, on by default.
const HEADING: &str = "Heading";

/// The openings and walls a table counts, each as its label and its OPO type.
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
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.table.columns").optional(),
            StepDef::point("prompt.table.place").offering(&[TOTALS, HEADING]),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(at) = point(cx, 1) else {
            return Ok(Made::default());
        };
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
        let totals = cx.toggle(TOTALS);
        let heading = cx.toggle(HEADING);
        let [x, y] = cx.plane();
        let height = usual_height(cx.doc);
        let (content, heading_rows, total_rows) =
            table_layout(cx.doc, &kinds, &columns, totals, heading);
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            columns: table_columns(&content, None, height),
            heading_rows,
            total_rows,
            content,
            origin: at,
            x,
            y,
            height,
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
        })));
        made.edits.push(Edit::UserText(vec![(
            0,
            vec![
                (TABLE_KEY.to_owned(), "1".to_owned()),
                (KINDS_KEY.to_owned(), kinds),
                (COLUMNS_KEY.to_owned(), picked),
                (
                    TOTALS_KEY.to_owned(),
                    if totals { "1" } else { "0" }.to_owned(),
                ),
                (
                    HEADING_KEY.to_owned(),
                    if heading { "1" } else { "0" }.to_owned(),
                ),
            ],
        )]));
        Ok(made)
    }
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

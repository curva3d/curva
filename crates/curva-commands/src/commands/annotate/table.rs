//! `Table`: a table of the model's spaces, each line their name and area, placed where picked. The
//! table is a text marked with `TABLE_KEY`; the document keeps its lines in step with the spaces,
//! so a space that changes changes the table (spec `visualarq-documentation.md` §2: `Table`).

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Edit, Made, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::spaces::{TABLE_KEY, table_words};

/// The recipe.
#[derive(Default)]
pub struct Table;

impl Recipe for Table {
    const NAME: &'static str = "table";
    const OPTIONS: &'static [crate::recipe::OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.table.place")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(at) = point(cx, 0) else {
            return Ok(Made::default());
        };
        let [x, y] = cx.plane();
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content: table_words(cx.doc),
            origin: at,
            x,
            y,
            height: usual_height(cx.doc),
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
        })));
        made.edits.push(Edit::UserText(vec![(
            0,
            vec![(TABLE_KEY.to_owned(), "1".to_owned())],
        )]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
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
        doc.select(&[kitchen, hall]);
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
}

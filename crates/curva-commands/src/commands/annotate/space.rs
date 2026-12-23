//! `Space`: a closed outline made a space (spec `visualarq-documentation.md` §2). Pick closed
//! curves; each gets a label beside it with its name, its area and its perimeter, which the
//! document keeps in step with the outline (`curva_document::spaces`). With a `Pattern`, the space
//! is also filled with a hatch of it, and its height and the level it was made on are kept with
//! its label. Rooms bounded by walls are not in this slice.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::architecture::slab::ring;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Hatch as Fill, Text, TextAlign};
use curva_document::spaces::{
    HEIGHT_KEY, LEVEL_KEY, NAME_KEY, NUMBER_KEY, OUTLINE_KEY, centre, label_name, next_free_number,
    words,
};
use curva_kernel::Curve;

const NAME_OPTION: &str = "Name";
const PATTERN_OPTION: &str = "Pattern";
const HEIGHT_OPTION: &str = "Height";
const DEFAULT_NAME: &str = "Space";
const DEFAULT_PATTERN: &str = "Hatch1";
/// The `Pattern` answer that fills no hatch. An empty answer keeps the default instead.
const NO_PATTERN: &str = "None";
const DEFAULT_HEIGHT: f64 = 2800.0;

/// The recipe.
#[derive(Default)]
pub struct Space;

impl Recipe for Space {
    const NAME: &'static str = "space";
    /// `Name`: the space's name, on its label. `Pattern`: the hatch filling it; `None` for none.
    /// `Height`: the space's height, kept with it.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(NAME_OPTION, DEFAULT_NAME),
        OptionDef::name(PATTERN_OPTION, DEFAULT_PATTERN),
        OptionDef::distance(HEIGHT_OPTION, DEFAULT_HEIGHT, false),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.space.curves").curves().one()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let name = cx.name(NAME_OPTION);
        let pattern = cx.name(PATTERN_OPTION);
        let height = cx.number(HEIGHT_OPTION);
        let level = cx
            .doc
            .state()
            .levels
            .current()
            .map(|level| level.name.clone())
            .unwrap_or_default();
        let text_height = usual_height(cx.doc);
        let [x, y] = cx.plane();
        let per_unit = cx.doc.state().unit.millimetres();
        let mut made = Made::default();
        let mut links = Vec::new();
        let mut numbers: Vec<u32> = Vec::new();
        for &id in objects(cx, 0) {
            let outline = cx
                .doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == id)
                .and_then(|o| o.shape.curve())
                .and_then(ring);
            let Some(outline) = outline else {
                return Err(Message::new("error.space.closed"));
            };
            let number = next_free_number(cx.doc, &level, &numbers);
            numbers.push(number);
            let text = Text {
                columns: Vec::new(),
                heading_rows: 0,
                total_rows: 0,
                content: words(&label_name(&number.to_string(), &name), &outline, per_unit),
                origin: centre(&outline),
                x,
                y,
                height: text_height,
                font: None,
                align: TextAlign::Centre,
                style: cx.doc.current_annotation_style(),
            };
            links.push((
                made.add.len(),
                vec![
                    (OUTLINE_KEY.to_owned(), id.to_string()),
                    (NAME_KEY.to_owned(), name.clone()),
                    (NUMBER_KEY.to_owned(), number.to_string()),
                    (HEIGHT_KEY.to_owned(), height.to_string()),
                    (LEVEL_KEY.to_owned(), level.clone()),
                ],
            ));
            made.add.push(Shape::Annotation(Annotation::Text(text)));
            if pattern != NO_PATTERN
                && let Ok(curve) = Curve::polyline(outline.clone(), true)
            {
                made.add.push(Shape::Annotation(Annotation::Hatch(Fill {
                    loops: vec![curve],
                    pattern: pattern.clone(),
                    scale: 1.0,
                    rotation: 0.0,
                    base: [0.0; 3],
                    x,
                    y,
                })));
            }
        }
        if !links.is_empty() {
            made.edits.push(Edit::UserText(links));
        }
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::annotation::Annotation;
    use curva_document::spaces::OUTLINE_KEY;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn room(doc: &mut Document) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    fn hatches(doc: &Document) -> usize {
        doc.state()
            .objects
            .iter()
            .filter(|o| matches!(o.shape, Shape::Annotation(Annotation::Hatch(_))))
            .count()
    }

    #[test]
    fn a_space_gets_a_label_with_its_area_and_perimeter() {
        let mut doc = Document::default();
        let outline = room(&mut doc);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        let label = doc
            .state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(OUTLINE_KEY) =>
                {
                    Some(text.content.clone())
                }
                _ => None,
            })
            .expect("a label");
        assert!(label.starts_with("Space\n"), "{label}");
        assert!(label.contains("24.00 m2"), "{label}");
        assert!(label.contains("20.00 m"), "{label}");
    }

    #[test]
    fn a_space_is_filled_with_its_pattern_unless_the_pattern_is_none() {
        let mut doc = Document::default();
        let outline = room(&mut doc);
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        assert_eq!(hatches(&doc), 1);
        doc.undo();
        doc.select(&[outline]);
        run(&mut doc, &["Space", "Pattern", "None"]);
        assert_eq!(hatches(&doc), 0);
    }

    #[test]
    fn one_undo_after_space_brings_the_model_back_exactly() {
        let mut doc = Document::default();
        let outline = room(&mut doc);
        let before = doc.state().clone();
        doc.select(&[outline]);
        run(&mut doc, &["Space"]);
        assert_eq!(hatches(&doc), 1);
        doc.undo();
        assert!(doc.state() == &before, "one undo should restore the model");
    }

    #[test]
    fn each_space_takes_its_own_name_one_curve_at_a_time() {
        let mut doc = Document::default();
        let kitchen = room(&mut doc);
        let bath = doc.add(
            Curve::polyline(
                vec![
                    [8000.0, 0.0, 0.0],
                    [10000.0, 0.0, 0.0],
                    [10000.0, 2000.0, 0.0],
                    [8000.0, 2000.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[kitchen]);
        run(&mut doc, &["Space", "Name", "Kitchen"]);
        doc.select(&[bath]);
        run(&mut doc, &["Space", "Name", "Bath"]);
        let labels: Vec<String> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .collect();
        assert!(
            labels.iter().any(|c| c.starts_with("Kitchen")),
            "{labels:?}"
        );
        assert!(labels.iter().any(|c| c.starts_with("Bath")), "{labels:?}");
    }
}

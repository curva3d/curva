//! `Space`: a closed outline made a space (spec `visualarq-documentation.md` §2). Pick closed
//! curves; each gets a label beside it with its name, its area and its perimeter, which the
//! document keeps in step with the outline (`curva_document::spaces`). Hatching, levels and
//! boundaries from walls are not in this slice.

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::architecture::slab::ring;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::spaces::{NAME_KEY, OUTLINE_KEY, centre, words};

const NAME_OPTION: &str = "Name";
const DEFAULT_NAME: &str = "Space";

/// The recipe.
#[derive(Default)]
pub struct Space;

impl Recipe for Space {
    const NAME: &'static str = "space";
    /// `Name`: the space's name, shown on its label.
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(NAME_OPTION, DEFAULT_NAME)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.space.curves").curves()]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let name = cx.name(NAME_OPTION);
        let height = usual_height(cx.doc);
        let [x, y] = cx.plane();
        let per_unit = cx.doc.state().unit.millimetres();
        let mut made = Made::default();
        let mut links = Vec::new();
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
            let text = Text {
                content: words(&name, &outline, per_unit),
                origin: centre(&outline),
                x,
                y,
                height,
                font: None,
                align: TextAlign::Centre,
                style: cx.doc.current_annotation_style(),
            };
            links.push((
                made.add.len(),
                vec![
                    (OUTLINE_KEY.to_owned(), id.to_string()),
                    (NAME_KEY.to_owned(), name.clone()),
                ],
            ));
            made.add.push(Shape::Annotation(Annotation::Text(text)));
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

    #[test]
    fn a_space_gets_a_label_with_its_area_and_perimeter() {
        let mut doc = Document::default();
        let corners = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        let outline = doc.add(Curve::polyline(corners, true).unwrap());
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
}

//! `Tag`: a text beside each picked object whose words are a field of that object, its type.
//! The tag follows its object: its words and place are kept up to date as the object changes,
//! and it reads `No object` once the object is deleted (spec `visualarq-documentation.md` §2).

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::tags::TagField;

const FIELD: &str = "Field";
const TYPE: &str = "Type";
const STYLE: &str = "Style";

/// The recipe.
#[derive(Default)]
pub struct Tag;

impl Recipe for Tag {
    const NAME: &'static str = "tag";
    /// `Field`: `Type` or `Style`, or the name of one of the object's own values, such as `Width`.
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(FIELD, TYPE)];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.tag.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let height = usual_height(cx.doc);
        let field = match cx.name(FIELD).as_str() {
            TYPE => TagField::Type,
            STYLE => TagField::Style,
            value => TagField::Parameter(value.to_owned()),
        };
        let mut made = Made::default();
        let mut links = Vec::new();
        for &source in objects(cx, 0) {
            let Some(text) = cx.doc.tag_text(source, &field, height) else {
                continue;
            };
            links.push((made.add.len(), field.user_text(source)));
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
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    /// The words of every tag in the model, in order.
    fn tag_words(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(curva_document::tags::SOURCE_KEY) =>
                {
                    Some(text.content.clone())
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_tag_shows_the_type_of_the_picked_object() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [6000.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["Tag"]);
        assert_eq!(tag_words(&doc), vec!["Curve".to_owned()]);
    }

    /// The place of the first tag's text.
    fn tag_origin(doc: &Document) -> [f64; 3] {
        doc.state()
            .objects
            .iter()
            .find_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text))
                    if o.user_text.contains_key(curva_document::tags::SOURCE_KEY) =>
                {
                    Some(text.origin)
                }
                _ => None,
            })
            .expect("a tag")
    }

    #[test]
    fn a_tag_follows_its_object_when_it_moves() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [6000.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["Tag"]);
        let before = tag_origin(&doc);
        doc.translate(&[line], [0.0, 500.0, 0.0]);
        doc.refresh_history();
        let after = tag_origin(&doc);
        assert!(
            (after[1] - before[1] - 500.0).abs() < 1e-9,
            "the tag moves with its object"
        );
    }

    #[test]
    fn undo_takes_the_tag_away() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [6000.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["Tag"]);
        assert_eq!(tag_words(&doc).len(), 1);
        doc.undo();
        assert!(tag_words(&doc).is_empty());
    }

    #[test]
    fn a_tag_shows_no_object_once_its_object_is_deleted() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [6000.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["Tag"]);
        doc.remove(&[line]);
        doc.refresh_history();
        assert_eq!(
            tag_words(&doc),
            vec![curva_document::tags::NO_OBJECT.to_owned()]
        );
    }
}

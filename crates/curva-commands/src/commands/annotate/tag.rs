//! `Tag`: a text beside each picked object whose words are a field of that object, its type.
//! The tag follows its object: its words and place are kept up to date as the object changes,
//! and it reads `No object` once the object is deleted (spec `visualarq-documentation.md` §2).

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::annotation::Annotation;
use curva_document::tag_place::box_at;
use curva_document::tags::{LINE_KEY, TagField};
use curva_kernel::Point;

const FIELD: &str = "Field";
/// The option that says when a tag gets a leader: automatic, always or never.
const LEADER: &str = "Leader";
const TYPE: &str = "Type";
const NUMBER: &str = "Number";

/// The recipe.
#[derive(Default)]
pub struct Tag;

impl Recipe for Tag {
    const NAME: &'static str = "tag";
    /// `Field`: `Type`, or the name of one of the object's own values, such as `Width`.
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(FIELD, TYPE), OptionDef::name(LEADER, "automatic")];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.tag.objects")]
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        (option == LEADER).then(Tag::leader_choices)
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let height = usual_height(cx.doc);
        let fields = tag_fields(&cx.name(FIELD));
        let mut made = Made::default();
        let mut links = Vec::new();
        // Tags placed in bulk each take the first clear side of their object, so they do not lie on
        // one another or on a wall; one that finds none stays, and is counted in the done line.
        let bulk = objects(cx, 0).len() > 1;
        let mut taken: Vec<(Point, Point)> = Vec::new();
        let mut unplaced = 0_usize;
        for &source in objects(cx, 0) {
            for (line, field) in fields.iter().enumerate() {
                let Some(mut text) = cx.doc.tag_text(source, field, height) else {
                    continue;
                };
                if let Some(origin) = cx.doc.line_origin(source, height, line) {
                    text.origin = origin;
                }
                if bulk && line == 0 {
                    match cx.doc.clear_tag_origin(source, &text, &taken) {
                        Some(origin) => text.origin = origin,
                        None => unplaced += 1,
                    }
                }
                text.leader = curva_document::tag_place::leader_for(
                    cx.doc.state(),
                    source,
                    &text,
                    &cx.name(LEADER),
                );
                taken.push(box_at(&text, text.origin));
                let mut pairs = field.user_text(source);
                pairs.push((curva_document::tag_place::LEADER_KEY.to_owned(), cx.name(LEADER)));
                pairs.push((LINE_KEY.to_owned(), line.to_string()));
                links.push((made.add.len(), pairs));
                made.add.push(Shape::Annotation(Annotation::Text(text)));
            }
        }
        if unplaced > 0 {
            made.message = Some(Message::with("done.tag.unplaced", vec![unplaced.to_string()]));
        }
        if !links.is_empty() {
            made.edits.push(Edit::UserText(links));
        }
        Ok(made)
    }
}

/// The fields a tag names, in the order typed: `Type`, or values by name, separated by commas. Each
/// one is a line of the tag, from the top down.
fn tag_fields(names: &str) -> Vec<TagField> {
    let fields: Vec<TagField> = names
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| match name {
            TYPE => TagField::Type,
            NUMBER => TagField::Number,
            value => TagField::Parameter(value.to_owned()),
        })
        .collect();
    if fields.is_empty() {
        vec![TagField::Type]
    } else {
        fields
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

impl Tag {
    /// The choices the Leader option offers.
    #[must_use]
    pub fn leader_choices() -> Vec<String> {
        curva_document::tag_place::LEADER_WORDS.map(str::to_owned).to_vec()
    }
}

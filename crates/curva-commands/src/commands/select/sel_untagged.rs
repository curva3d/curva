//! `SelUntagged`: selects the objects of one kind that no tag names, so what is left to tag is at
//! hand. The kind is asked for: `Doors`, `Windows`, `Walls`, `Slabs`, `Rooms`, or `All` for every
//! kind of object and room. A tag is a text with its object's id in its user text; an object is
//! tagged when some tag names it. The objects it selects are the ones in the open part of the model,
//! so one on a hidden level or layer is not picked.

use crate::Message;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Request, Step};
use curva_document::Document;
use curva_document::Shape;
use curva_document::tags::SOURCE_KEY;
use std::collections::HashSet;

/// The running command.
#[derive(Default)]
pub struct SelUntagged;

/// The kinds the prompt offers, as the words it takes.
const KINDS: [&str; 6] = ["Doors", "Windows", "Walls", "Slabs", "Rooms", "All"];

/// Whether an object is of the kind `word` names. Rooms are the objects a room marks; the other
/// kinds are the OPO types starting with the kind's name.
fn of_kind(doc: &Document, id: u64, word: &str) -> bool {
    let Some(object) = doc.state().objects.iter().find(|o| o.id == id) else {
        return false;
    };
    let is_room = object
        .user_text
        .contains_key(curva_document::room_spaces::ROOM_KEY);
    let opo_type = match &object.shape {
        Shape::Opo(opo) => Some(opo.opo_type.as_str()),
        _ => None,
    };
    match word {
        "Rooms" => is_room,
        "Doors" => opo_type.is_some_and(|t| t.starts_with("door")),
        "Windows" => opo_type.is_some_and(|t| t.starts_with("window")),
        "Walls" => opo_type.is_some_and(|t| t.starts_with("wall")),
        "Slabs" => opo_type.is_some_and(|t| t.starts_with("slab")),
        "All" => is_room || opo_type.is_some(),
        _ => false,
    }
}

/// The ids named by some tag. A plan or section counts only the tags of its own space, so a plan
/// with no tags is not read as tagged because another plan has them; the 3D view counts them all.
fn tagged(doc: &Document, own_space_only: bool) -> HashSet<u64> {
    let space = doc.space();
    doc.state()
        .objects
        .iter()
        .filter(|o| !own_space_only || o.space == space)
        .filter_map(|o| o.user_text.get(SOURCE_KEY)?.parse::<u64>().ok())
        .collect()
}

/// What the view shows, as SelUntagged reads it: a plan of a level, a section, or the 3D model.
#[derive(Debug, PartialEq)]
enum ViewMode {
    /// A flat view looking straight down: the objects of the level its eye is above.
    Plan(Option<u64>),
    /// A flat view looking across: every object, as its section shows the model.
    Section,
    /// Anything else, including no view yet: the whole model.
    Model,
}

/// The mode of the last-used viewport. A flat view is parallel; down is straight along z, across
/// is level with it.
fn view_mode(doc: &Document) -> ViewMode {
    let Some(view) = doc.view() else {
        return ViewMode::Model;
    };
    if !view.parallel {
        return ViewMode::Model;
    }
    if view.forward[2].abs() > 0.999 {
        // The level the eye is above: the highest one at or below its height.
        let level = doc
            .state()
            .levels
            .highest_first()
            .into_iter()
            .find(|level| level.elevation <= view.eye[2])
            .map(|level| level.id);
        return ViewMode::Plan(level);
    }
    if view.forward[2].abs() < 1e-3 {
        return ViewMode::Section;
    }
    ViewMode::Model
}

impl Command for SelUntagged {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::new("prompt.seluntagged.kind", Kind::Path)),
            Some(Answer::Path(word)) => {
                let word = KINDS
                    .iter()
                    .find(|kind| kind.eq_ignore_ascii_case(word.trim()))
                    .copied()
                    .unwrap_or("All");
                let mode = view_mode(doc);
                let named = tagged(doc, !matches!(mode, ViewMode::Model));
                let open = doc.selectable();
                let found: Vec<u64> = open
                    .into_iter()
                    .filter(|id| !named.contains(id) && of_kind(doc, *id, word))
                    .filter(|id| match &mode {
                        ViewMode::Plan(level) => {
                            let on = doc
                                .state()
                                .objects
                                .iter()
                                .find(|o| o.id == *id)
                                .and_then(|o| match &o.shape {
                                    Shape::Opo(opo) => opo.level.as_ref().map(|l| l.id),
                                    _ => None,
                                });
                            on.is_none() || on == *level
                        }
                        _ => true,
                    })
                    .collect();
                let count = found.len();
                let mut selection = doc.selection();
                let seen: HashSet<u64> = selection.iter().copied().collect();
                selection.extend(found.into_iter().filter(|id| !seen.contains(id)));
                doc.select(&selection);
                let what = match mode {
                    ViewMode::Plan(_) => "done.seluntagged.plan",
                    ViewMode::Section => "done.seluntagged.section",
                    ViewMode::Model => "done.seluntagged.model",
                };
                Step::Done(Some(Message::with(what, vec![count.to_string()])))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::tags::TagField;
    use curva_document::{Document, Shape};
    use curva_document::opo::OpoObject;

    fn door(doc: &mut Document) -> u64 {
        doc.add_opo(OpoObject::new("door-single-swing"))
    }

    #[test]
    fn sel_untagged_selects_only_the_doors_no_tag_names() {
        let mut doc = Document::default();
        let tagged = door(&mut doc);
        let bare = door(&mut doc);
        // A tag of the first door: a text with the door as its source.
        let tag = doc.add_shape(Shape::Annotation(curva_document::annotation::Annotation::Text(
            curva_document::annotation::Text {
                content: "door".to_owned(),
                origin: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
                height: 250.0,
                font: None,
                align: Default::default(),
                style: 0,
                columns: Vec::new(),
                heading_rows: 0,
                leader: None,
                total_rows: 0,
            },
        )));
        doc.add_user_text(tag, &TagField::Type.user_text(tagged));
        run(&mut doc, &["SelUntagged", "Doors"]);
        assert_eq!(doc.selection(), vec![bare]);
    }
}

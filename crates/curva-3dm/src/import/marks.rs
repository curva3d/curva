//! Level and slope marks written by Curva: a point with the mark's record as its user text, in the
//! user's own group if it has one. Its drawn lines and text go out with the mark's id as user text
//! (`MARK_PART_KEY`). Each point comes back as its mark, in place of the point, and the drawn
//! copies of the marks made are dropped, and nothing else, so there is one mark and no duplicates.

use super::*;
use crate::archive::Uuid;
use curva_document::annotation::{
    Annotation, LEVEL_RECORD_KEY, LevelMark, MARK_OF_KEY, MARK_PART_KEY, SLOPE_RECORD_KEY,
    SlopeMark,
};
use std::collections::BTreeSet;

/// The mark a point's record makes, if the point has one: `(is a level mark, the record)`.
fn record_of(object: &model::Object) -> Option<(bool, &String)> {
    user_text(object, LEVEL_RECORD_KEY)
        .map(|t| (true, t))
        .or_else(|| user_text(object, SLOPE_RECORD_KEY).map(|t| (false, t)))
}

/// The text of `object`'s user text under `key`, if it has one.
fn user_text<'a>(object: &'a model::Object, key: &str) -> Option<&'a String> {
    (object.attributes.user_text.iter())
        .find(|(k, _)| k == key)
        .map(|(_, text)| text)
}

/// The drawn copies of the marks made in this import: each object whose [`MARK_PART_KEY`] names
/// the id of a mark that came back, as the ids it has in the document.
fn drawn_copies_of(
    model: &Model,
    numbers: &BTreeMap<Uuid, u64>,
    made: &BTreeSet<String>,
) -> BTreeSet<u64> {
    model
        .objects
        .iter()
        .filter(|o| user_text(o, MARK_PART_KEY).is_some_and(|id| made.contains(id)))
        .filter_map(|o| numbers.get(&o.attributes.id).copied())
        .collect()
}

/// Turns each point with a mark's record into its mark, at the point's place in the model, and
/// drops the drawn copies of the marks it made.
pub(super) fn marks_in(
    model: &Model,
    state: &mut State,
    report: &mut Report,
    numbers: &BTreeMap<Uuid, u64>,
) {
    let style = state.current_annotation_style;
    let mut made: BTreeSet<String> = BTreeSet::new();
    for object in &model.objects {
        let Some((level, text)) = record_of(object) else {
            continue;
        };
        let Some(id) = numbers.get(&object.attributes.id).copied() else {
            continue;
        };
        let Some(slot) = state.objects.iter_mut().find(|o| o.id == id) else {
            continue;
        };
        let at = match &slot.shape {
            Shape::Curve(Curve::Point { at }) => *at,
            _ => continue,
        };
        let shape = if level {
            LevelMark::from_record(at, text, style)
                .map(|mark| Shape::Annotation(Annotation::Level(mark)))
        } else {
            SlopeMark::from_record(at, text, style)
                .map(|mark| Shape::Annotation(Annotation::Slope(mark)))
        };
        let Some(shape) = shape else {
            continue;
        };
        if let Some(mark_id) = user_text(object, MARK_OF_KEY) {
            made.insert(mark_id.clone());
        }
        let made_slot = std::sync::Arc::make_mut(slot);
        made_slot.shape = shape;
        made_slot.user_text.remove(if level {
            LEVEL_RECORD_KEY
        } else {
            SLOPE_RECORD_KEY
        });
        made_slot.user_text.remove(MARK_OF_KEY);
        if let Some((_, n)) = (report.brought.iter_mut()).find(|(kind, _)| kind == "points") {
            *n -= 1;
        }
        Report::count(
            &mut report.brought,
            if level { "level marks" } else { "slope marks" },
        );
    }
    let dropped = drawn_copies_of(model, numbers, &made);
    state.objects.retain(|o| !dropped.contains(&o.id));
    report.brought.retain(|(_, n)| *n > 0);
}

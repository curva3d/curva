//! Level and slope marks written by Curva: a point with the mark's record as its user text. Each
//! comes back as its mark, in place of the point, so there is no second object for the mark.

use super::*;
use crate::archive::Uuid;
use curva_document::annotation::{
    Annotation, LEVEL_RECORD_KEY, LevelMark, SLOPE_RECORD_KEY, SlopeMark,
};

/// The mark a point's record makes, if the point has one: `(is a level mark, the record)`.
fn record_of(object: &model::Object) -> Option<(bool, &String)> {
    let text = |key: &str| {
        (object.attributes.user_text.iter())
            .find(|(k, _)| k == key)
            .map(|(_, text)| text)
    };
    text(LEVEL_RECORD_KEY)
        .map(|t| (true, t))
        .or_else(|| text(SLOPE_RECORD_KEY).map(|t| (false, t)))
}

/// Turns each point with a mark's record into its mark, at the point's place in the model.
pub(super) fn marks_in(
    model: &Model,
    state: &mut State,
    report: &mut Report,
    numbers: &BTreeMap<Uuid, u64>,
) {
    let style = state.current_annotation_style;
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
        let made = std::sync::Arc::make_mut(slot);
        made.shape = shape;
        made.user_text.remove(if level {
            LEVEL_RECORD_KEY
        } else {
            SLOPE_RECORD_KEY
        });
        if let Some((_, n)) = (report.brought.iter_mut()).find(|(kind, _)| kind == "points") {
            *n -= 1;
        }
        Report::count(
            &mut report.brought,
            if level { "level marks" } else { "slope marks" },
        );
    }
    report.brought.retain(|(_, n)| *n > 0);
}

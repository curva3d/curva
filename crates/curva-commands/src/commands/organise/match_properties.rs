//! The `MatchProperties` command.

use crate::commands::ask_objects;
use crate::commands::support::*;
use crate::{Answer, Command, Message, Step};
use curva_architecture::doors::{DOOR_TYPE, DoorSize, FIT_WIDTH_MM};
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};

/// `MatchProperties`: copies layer, colour, print width, linetype and name from one object to
/// others: the objects to change, then the one to match.
#[derive(Default)]
pub struct MatchProperties {
    targets: Vec<u64>,
}

impl Command for MatchProperties {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if self.targets.is_empty() {
            self.targets = chosen(doc, &answer);
            if self.targets.is_empty() {
                return ask_objects("prompt.matchproperties.targets");
            }
            return ask_objects("prompt.matchproperties.source");
        }
        match answer {
            Some(Answer::Objects(list)) if !list.is_empty() => {
                let source = list[0];
                let (fitting, refused) = fitting_targets(doc, source, &self.targets);
                let before = doc.state().clone();
                let count = doc.match_properties(source, &fitting);
                let settings = matched_settings(doc, source);
                doc.match_settings(&fitting, &settings, &|object: &OpoObject, key: &str| {
                    curva_architecture::settings::default_of(object, key)
                });
                // The matching is one undo step: the document's own changes are not recorded.
                if doc.state() != &before {
                    doc.record_change(before);
                }
                let message = if refused == 0 {
                    Message::with("done.matchproperties", vec![count.to_string()])
                } else {
                    Message::with(
                        "done.matchproperties.refused",
                        vec![count.to_string(), refused.to_string()],
                    )
                };
                Step::Done(Some(message))
            }
            _ => ask_objects("prompt.matchproperties.source"),
        }
    }
}

/// The targets that the source's settings can go to, and how many were refused. A door takes the
/// source door's width only where it still fits its wall; one that would not fit keeps its own
/// settings and is refused with a word. Other objects are never refused here.
fn fitting_targets(doc: &Document, source: u64, targets: &[u64]) -> (Vec<u64>, usize) {
    let Some(from) = doc.opo_object(source) else {
        return (targets.to_vec(), 0);
    };
    if from.opo_type != DOOR_TYPE {
        return (targets.to_vec(), 0);
    }
    let unit = doc.state().unit.millimetres();
    let width = DoorSize::of(&from.opo_type, &from.values)
        .width
        .unwrap_or(FIT_WIDTH_MM);
    let half = width / unit / 2.0;
    let mut fitting = Vec::new();
    let mut refused = 0;
    for &target in targets {
        let fits = match doc.opo_object(target) {
            Some(item) if item.opo_type == DOOR_TYPE => match &item.host {
                Some(host) => {
                    let length = doc
                        .opo_object(host.wall)
                        .and_then(|wall| wall.inputs.get(PATH))
                        .map_or(0.0, |path| path_length(path));
                    host.distance - half >= -1e-6 && host.distance + half <= length + 1e-6
                }
                None => true,
            },
            _ => true,
        };
        if fits {
            fitting.push(target);
        } else {
            refused += 1;
        }
    }
    (fitting, refused)
}

/// The style's name, and the layers that go with it.
const STYLE: &str = "style";
const LAYERS: &str = "layers";

/// The settings a source passes on: each one it declares, with what it keeps or its type's
/// default. A style brings its layers along, when the source has them.
fn matched_settings(doc: &Document, source: u64) -> Vec<(String, serde_json::Value)> {
    let Some(from) = doc.opo_object(source) else {
        return Vec::new();
    };
    let mut values: Vec<(String, serde_json::Value)> = curva_architecture::settings::declared(from)
        .into_iter()
        .map(|p| {
            let value = from
                .values
                .get(&p.name)
                .cloned()
                .unwrap_or_else(|| p.default.clone());
            (p.name, value)
        })
        .collect();
    let styled = from.values.contains_key(STYLE) || values.iter().any(|(k, _)| k == STYLE);
    let has_layers = values.iter().any(|(k, _)| k == LAYERS);
    if styled
        && !has_layers
        && let Some(layers) = from.values.get(LAYERS)
    {
        values.push((LAYERS.to_owned(), layers.clone()));
    }
    values
}

/// The length of a path in plan.
fn path_length(path: &[[f64; 3]]) -> f64 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::{Host, OpoObject};

    /// A wall 800 mm long, and one 6 m long, each with a door at 400 mm and at 3 m.
    fn doors_on_two_walls() -> (Document, u64, u64, u64, u64) {
        let mut doc = Document::default();
        let short = doc.add_opo(
            OpoObject::new("IfcWall").with_input(PATH, vec![[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]]),
        );
        let long = doc.add_opo(
            OpoObject::new("IfcWall")
                .with_input(PATH, vec![[0.0, 1000.0, 0.0], [6000.0, 1000.0, 0.0]]),
        );
        let hosted = |wall: u64, distance: f64| {
            let mut door = OpoObject::new(DOOR_TYPE);
            door.host = Some(Host::new(wall, distance));
            door
        };
        let narrow_door = doc.add_opo(hosted(short, 400.0));
        let long_door = doc.add_opo(hosted(long, 3000.0));
        let source = doc.add_opo(OpoObject::new(DOOR_TYPE));
        (doc, source, narrow_door, long_door, short)
    }

    #[test]
    fn a_door_that_would_not_fit_its_wall_is_refused_and_the_others_change() {
        let (doc, source, narrow_door, long_door, _) = doors_on_two_walls();
        let (fitting, refused) = fitting_targets(&doc, source, &[narrow_door, long_door]);
        assert_eq!(refused, 1, "the door on the short wall is refused");
        assert_eq!(fitting, vec![long_door]);
    }

    /// Matches `source`'s settings onto `target`, as the command does.
    fn match_onto(doc: &mut Document, source: u64, target: u64) {
        let settings = matched_settings(doc, source);
        doc.match_settings(&[target], &settings, &|object: &OpoObject, key: &str| {
            curva_architecture::settings::default_of(object, key)
        });
    }

    /// A wall of the given type-free path, storing `height` in metres as a wall keeps it.
    fn wall_with_height(doc: &mut Document, from: f64, to: f64, height: Option<f64>) -> u64 {
        let mut wall =
            OpoObject::new("IfcWall").with_input(PATH, vec![[from, 0.0, 0.0], [to, 0.0, 0.0]]);
        if let Some(height) = height {
            wall.values
                .insert("unconnected_height".into(), serde_json::json!(height));
        }
        doc.add_opo(wall)
    }

    #[test]
    fn a_wall_matches_another_walls_height_in_metres() {
        let mut doc = Document::default();
        let source = wall_with_height(&mut doc, 0.0, 800.0, Some(2.8));
        let target = wall_with_height(&mut doc, 0.0, 6000.0, None);
        match_onto(&mut doc, source, target);
        let kept = &doc.opo_object(target).unwrap().values["unconnected_height"];
        assert_eq!(kept, &serde_json::json!(2.8));
    }

    #[test]
    fn a_wall_is_not_given_the_height_of_a_wall_that_matches_its_default() {
        let mut doc = Document::default();
        let source = wall_with_height(&mut doc, 0.0, 800.0, Some(3.0));
        let target = wall_with_height(&mut doc, 0.0, 6000.0, Some(2.5));
        match_onto(&mut doc, source, target);
        // 3 m is the wall type's default, so it is not stored on the target.
        assert!(
            !doc.opo_object(target)
                .unwrap()
                .values
                .contains_key("unconnected_height")
        );
    }

    #[test]
    fn a_wall_matched_to_a_slab_passes_on_only_what_the_slab_has() {
        use curva_architecture::slabs::SLAB_TYPE;
        let mut doc = Document::default();
        let source = wall_with_height(&mut doc, 0.0, 800.0, Some(2.8));
        let slab = doc.add_opo(OpoObject::new(SLAB_TYPE));
        match_onto(&mut doc, source, slab);
        // A slab has no wall height, so it keeps none of the wall's.
        assert!(
            !doc.opo_object(slab)
                .unwrap()
                .values
                .contains_key("unconnected_height")
        );
    }

    #[test]
    fn a_wall_matched_to_a_wall_takes_the_layers_it_stores() {
        let mut doc = Document::default();
        let mut object = OpoObject::new(curva_architecture::walls::WALL_TYPE)
            .with_input(PATH, vec![[0.0; 3], [800.0, 0.0, 0.0]]);
        let layers = serde_json::json!([{"name": "Brick", "thickness": 0.1}]);
        object.values.insert("layers".into(), layers.clone());
        let source = doc.add_opo(object);
        let target = wall_with_height(&mut doc, 0.0, 6000.0, None);
        match_onto(&mut doc, source, target);
        assert_eq!(doc.opo_object(target).unwrap().values["layers"], layers);
    }

    #[test]
    fn matching_is_one_undo_step_and_one_undo_takes_all_of_it_back() {
        let mut doc = Document::default();
        let source = wall_with_height(&mut doc, 0.0, 800.0, Some(2.8));
        let target = wall_with_height(&mut doc, 0.0, 6000.0, None);
        let other = wall_with_height(&mut doc, 0.0, 3000.0, None);
        let mark = doc.undo_mark();
        let mut command = MatchProperties {
            targets: vec![target, other],
        };
        let _ = command.step(&mut doc, Some(Answer::Objects(vec![source])));
        assert_eq!(doc.undo_mark(), mark + 1);
        assert!(doc.undo());
        assert!(
            !doc.opo_object(target)
                .unwrap()
                .values
                .contains_key("unconnected_height")
        );
        assert!(
            !doc.opo_object(other)
                .unwrap()
                .values
                .contains_key("unconnected_height")
        );
        assert_eq!(doc.undo_mark(), mark);
    }

    #[test]
    fn walls_and_other_objects_are_never_refused() {
        let (doc, _, _, _, short) = doors_on_two_walls();
        let (fitting, refused) = fitting_targets(&doc, short, &[short]);
        assert_eq!((fitting.len(), refused), (1, 0));
    }
}

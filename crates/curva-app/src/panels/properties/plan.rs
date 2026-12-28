//! The In plan row of Properties: how an object shows in a plan (by style, hidden, projection or overhead).

use super::*;
use curva_architecture::doors::is_opening;
use curva_document::Shape;
use serde_json::Value;

pub(super) const PLAN_KEY: &str = "plan_visibility";
/// The In plan choice that follows the object's style.
pub(super) const PLAN_STYLE: &str = "style";

/// The In plan choices that change something for every one of the given object types. Any object
/// can be hidden or follow the view style; only what is not an opening can project above the cut or lie
/// overhead, since an opening is cut by it. Walls, slabs and roofs get the row like the rest.
pub(super) fn plan_choices(kinds: &[&str]) -> Vec<&'static str> {
    let mut choices = vec![PLAN_STYLE, "hidden"];
    if kinds.iter().all(|kind| !is_opening(kind)) {
        choices.extend(["projection", "overhead"]);
    }
    choices
}

/// Sets how an object shows in plan: by view style removes the value, the others store their key.
pub(super) fn set_plan(values: &mut serde_json::Map<String, Value>, choice: &str) {
    if choice == PLAN_STYLE {
        values.remove(PLAN_KEY);
    } else {
        values.insert(PLAN_KEY.to_owned(), Value::String(choice.to_owned()));
    }
}

/// The message key of an In plan choice.
pub(super) fn plan_label(choice: &str) -> &'static str {
    match choice {
        "hidden" => "ui.properties.plan.hidden",
        "projection" => "ui.properties.plan.projection",
        "overhead" => "ui.properties.plan.overhead",
        _ => "ui.properties.plan.style",
    }
}

impl Curva {
    /// In plan: how the selected architecture objects show in plan: by the view style, hidden, projected or
    /// overhead. Every architecture object has the row, not only the offered kinds. A mixed selection shows Varies, and a choice applies to all of them in
    /// one undo step. Only the choices that change something for every selected object are offered.
    pub(super) fn plan_property(&mut self, ui: &mut egui::Ui, selection: &[u64]) {
        let found: Vec<(u64, String, Option<String>)> = self
            .doc
            .state()
            .objects
            .iter()
            .filter(|object| selection.contains(&object.id))
            .filter_map(|object| match &object.shape {
                Shape::Opo(opo) => Some((
                    object.id,
                    opo.opo_type.clone(),
                    opo.values
                        .get(PLAN_KEY)
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                )),
                _ => None,
            })
            .collect();
        if found.is_empty() {
            return;
        }
        let kinds: Vec<&str> = found.iter().map(|(_, kind, _)| kind.as_str()).collect();
        let choices = plan_choices(&kinds);
        let keys: Vec<&str> = found
            .iter()
            .map(|(_, _, value)| value.as_deref().unwrap_or(PLAN_STYLE))
            .collect();
        let shared = keys
            .first()
            .copied()
            .filter(|first| keys.iter().all(|key| key == first));
        let shown = shared.map_or_else(
            || self.text.render(&Message::new("ui.properties.varies")),
            |key| self.text.render(&Message::new(plan_label(key))),
        );
        let mut chosen = None;
        let name = self.text.render(&Message::new("ui.properties.plan"));
        ui_kit::field_row(ui, &name, |ui| {
            ui_kit::dropdown(ui, "in plan", shown, |ui| {
                for choice in &choices {
                    let label = self.text.render(&Message::new(plan_label(choice)));
                    if ui_kit::choice(ui, shared == Some(*choice), &label).clicked() {
                        chosen = Some(*choice);
                    }
                }
            });
        });
        if let Some(choice) = chosen {
            let ids: Vec<u64> = found.iter().map(|(id, _, _)| *id).collect();
            self.undoable(|doc| {
                for id in &ids {
                    doc.edit_opo(*id, |object| set_plan(&mut object.values, choice));
                }
            });
        }
    }
}

#[cfg(test)]
mod in_plan_tests {
    use super::{PLAN_KEY, PLAN_STYLE, plan_choices, set_plan};
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use serde_json::{Map, json};

    #[test]
    fn a_slab_and_a_roof_offer_the_same_choices_as_a_wall() {
        use curva_architecture::slabs::SLAB_TYPE;
        assert_eq!(
            plan_choices(&[SLAB_TYPE]),
            [PLAN_STYLE, "hidden", "projection", "overhead"]
        );
    }

    #[test]
    fn an_opening_offers_only_by_style_and_hidden() {
        assert_eq!(plan_choices(&[DOOR_TYPE]), [PLAN_STYLE, "hidden"]);
        assert_eq!(
            plan_choices(&[WALL_TYPE]),
            [PLAN_STYLE, "hidden", "projection", "overhead"]
        );
        assert_eq!(
            plan_choices(&[WALL_TYPE, DOOR_TYPE]),
            [PLAN_STYLE, "hidden"]
        );
    }

    #[test]
    fn by_style_removes_the_choice_and_the_others_store_it() {
        let mut values = Map::new();
        set_plan(&mut values, "projection");
        assert_eq!(values.get(PLAN_KEY), Some(&json!("projection")));
        set_plan(&mut values, PLAN_STYLE);
        assert!(values.get(PLAN_KEY).is_none());
    }
}

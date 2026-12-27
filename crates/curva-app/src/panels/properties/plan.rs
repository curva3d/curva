//! The In plan row of Properties: how an object shows in a plan (by style, hidden, projection or overhead).

use super::*;
use serde_json::Value;

pub(super) const PLAN_KEY: &str = "plan_visibility";
/// The In plan choice that follows the object's style.
pub(super) const PLAN_STYLE: &str = "style";

/// The In plan choices that change something for every one of the given object types. Any object
/// can be hidden or follow its style; only what is not an opening can project above the cut or lie
/// overhead, since an opening is cut by it.
pub(super) fn plan_choices(kinds: &[&str]) -> Vec<&'static str> {
    let mut choices = vec![PLAN_STYLE, "hidden"];
    if kinds.iter().all(|kind| !is_opening(kind)) {
        choices.extend(["projection", "overhead"]);
    }
    choices
}

/// Sets how an object shows in plan: by style removes the value, the others store their key.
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

#[cfg(test)]
mod in_plan_tests {
    use super::{PLAN_KEY, PLAN_STYLE, plan_choices, set_plan};
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use serde_json::{Map, json};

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

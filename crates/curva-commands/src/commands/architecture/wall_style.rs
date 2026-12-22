//! The wall styles the Wall command offers and makes: this model's wall styles first, then the
//! built-in types. A built-in type makes a style of its name in the model the first time it is
//! chosen, and a wall links to its style.

use crate::recipe::Context;
use curva_architecture::wall_types::{built_in_style, wall_type_layers, wall_types};
use curva_document::ObjectStyle;
use curva_document::opo::StyleRef;

use super::wall::STYLE;

/// The names the Style option offers: this model's wall styles first, then the built-in types
/// the model does not already have a style of that name for.
pub(super) fn style_names(cx: &Context<'_>) -> Vec<String> {
    let mut names: Vec<String> = wall_styles(cx).map(|s| s.name.clone()).collect();
    for name in wall_types().into_iter().map(|t| t.name) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// This model's wall styles.
pub(super) fn wall_styles<'a>(cx: &'a Context<'_>) -> impl Iterator<Item = &'a ObjectStyle> {
    cx.doc.object_styles().iter().filter(|s| s.kind == "wall")
}

/// The wall style a wall made now links to: the chosen name when the model has it, or when a
/// built-in type gives it layers. `None` for a type with no layers (the default).
pub(super) fn style_of(cx: &Context<'_>) -> Option<StyleRef> {
    let name = cx.name(STYLE);
    let known = wall_styles(cx).any(|s| s.name == name);
    (known || wall_type_layers(&name).is_some()).then_some(StyleRef { name, size: None })
}

/// The style a built-in type makes in the model the first time it is chosen. Nothing when the
/// model already has a style of that name, or the type gives no layers.
pub(super) fn new_style(cx: &Context<'_>) -> Option<ObjectStyle> {
    let name = cx.name(STYLE);
    if wall_styles(cx).any(|s| s.name == name) {
        return None;
    }
    built_in_style(&name)
}

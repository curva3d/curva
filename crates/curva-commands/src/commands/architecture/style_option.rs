//! The Style option of the architecture commands. A wall, slab, door or window takes one of the
//! model's styles of its own kind, or none. The choice is remembered for the next run, as a name
//! option is.

use crate::recipe::Context;
use curva_architecture::style::{style_names, taken_from_style};
use curva_document::opo::OpoObject;

/// The option's name.
pub(super) const STYLE: &str = "Style";
/// The choice that gives the object no style.
pub(super) const NONE: &str = "None";

/// The choices of the Style option for objects of `kind`: none, then the model's styles of the kind.
pub(super) fn choices(cx: &Context<'_>, kind: &str) -> Vec<String> {
    std::iter::once(NONE.to_owned())
        .chain(style_names(cx.doc, kind))
        .collect()
}

/// Gives a new object of `kind` the chosen style: its style and the values it takes from it. Nothing
/// when no style is chosen, or the model has no such style. Set this before the command's own
/// numbers, which then go on top.
pub(super) fn take(cx: &Context<'_>, kind: &str, object: &mut OpoObject) {
    let name = cx.name(STYLE);
    let Some((style, values)) = taken_from_style(cx.doc, kind, &name) else {
        return;
    };
    for (key, value) in values {
        object.values.insert(key, value);
    }
    object.style = Some(style);
    object.own_values = Some(Vec::new());
}

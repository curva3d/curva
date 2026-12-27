//! The Style option that each command drawing a styled kind of member shares: the choices for its
//! kind (`None`, then the kind's styles), the style the option names, and giving a new object that
//! style, with the values the person typed kept as the object's own.

use crate::recipe::Context;
use curva_architecture::style::take_style;
use curva_document::opo::OpoObject;
use curva_document::{Document, ObjectStyle};

/// The name of the Style option.
pub(super) const STYLE: &str = "Style";
/// The choice of no style.
pub(super) const NONE: &str = "None";

/// The choices of the Style option for a kind of member: `None`, then the styles of that kind.
pub(super) fn choices(doc: &Document, kind: &str) -> Vec<String> {
    std::iter::once(NONE.to_owned())
        .chain(
            doc.object_styles()
                .iter()
                .filter(|style| style.kind == kind)
                .map(|style| style.name.clone()),
        )
        .collect()
}

/// The style the Style option names for a kind of member; `None` for no style, or when the document
/// holds no style of that name.
pub(super) fn chosen(cx: &Context<'_>, kind: &str) -> Option<ObjectStyle> {
    let name = cx.name(STYLE);
    if name == NONE {
        return None;
    }
    cx.doc
        .object_styles()
        .iter()
        .find(|style| style.kind == kind && style.name == name)
        .cloned()
}

/// The number a style gives for a size option: the width or the height of its first named size, in
/// millimetres, for the option `width` or `height` names. `None` when no style is chosen, the style
/// has no size, or the option is neither.
pub(super) fn size_number(
    cx: &Context<'_>,
    kind: &str,
    option: &str,
    width: &str,
    height: &str,
) -> Option<f64> {
    let size = chosen(cx, kind)?.sizes.into_iter().next()?;
    if option == width {
        Some(size.width)
    } else if option == height {
        Some(size.height)
    } else {
        None
    }
}

/// Gives a new object the chosen style, if there is one. `typed` lists the values the person typed,
/// which stay the object's own. The style's size is its first size.
pub(super) fn apply(cx: &Context<'_>, object: &mut OpoObject, kind: &str, typed: &[&str]) {
    let Some(record) = chosen(cx, kind) else {
        return;
    };
    let size = record.sizes.first().map(|size| size.name.clone());
    take_style(object, &record, size.as_deref(), typed);
}

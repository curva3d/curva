//! Slabs made from spaces: one slab per room space, its outline the space's own boundary. A slab
//! keeps the space it was made from (the space's label id) under the values key `follows_space`,
//! as a slab from walls keeps its walls. The space's outline is found again when its walls change,
//! and the slab follows it; when the space is gone, the slab keeps its last outline and the link ends.

use crate::slabs::BOUNDARY;
use curva_document::spaces::OUTLINE_KEY;
use curva_document::{Document, Shape};
use curva_kernel::Point;

/// The key a slab's space link is kept under in its values, so the file keeps it with them.
pub const FOLLOWS_SPACE: &str = "follows_space";

/// The value a slab keeps its space link as.
#[must_use]
pub fn space_value(label: u64) -> serde_json::Value {
    serde_json::json!(label)
}

/// The space label a slab follows, when it follows one. None for a slab that follows no space, and
/// for a slab from a file made before the link existed.
#[must_use]
pub fn space_of(values: &serde_json::Map<String, serde_json::Value>) -> Option<u64> {
    values
        .get(FOLLOWS_SPACE)
        .and_then(serde_json::Value::as_u64)
}

/// The outline of a space label: the sampled points of its outline curve. None when the label has
/// no outline or the outline is gone.
#[must_use]
pub fn space_outline(doc: &Document, label: u64) -> Option<Vec<Point>> {
    let outline: u64 = doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == label)?
        .user_text
        .get(OUTLINE_KEY)?
        .parse()
        .ok()?;
    let found = doc.state().objects.iter().find(|o| o.id == outline)?;
    let Shape::Curve(curve) = &found.shape else {
        return None;
    };
    curve.sample().ok()
}

/// Sets a slab's outline from the space it follows. It is called by the change that moved the
/// space's walls, so the new outline is one undo step with that change. A slab that follows no
/// space is left alone. When the space is gone, the slab keeps its last outline, the link ends, and
/// the command bar says so.
///
/// # Errors
///
/// The message, when the space is gone.
pub fn set_outline_from_space(doc: &mut Document, slab: u64) -> Result<(), String> {
    let Some(label) = doc.opo_object(slab).and_then(|o| space_of(&o.values)) else {
        return Ok(());
    };
    let Some(outline) = space_outline(doc, label) else {
        doc.edit_opo(slab, |object| {
            object.values.remove(FOLLOWS_SPACE);
        });
        let gone = "The space a slab followed is gone, so the slab keeps its last outline.";
        curva_document::log_file::say("ui.slab_space_gone", Vec::new(), gone);
        return Err(gone.to_owned());
    };
    doc.edit_opo(slab, |object| {
        object.inputs.insert(BOUNDARY.to_owned(), outline);
    });
    Ok(())
}

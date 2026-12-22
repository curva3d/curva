//! Styles and the objects that use them: the styles a copied object brings, the style a pasted object
//! takes, and the members of a style refreshed when it changes.

use super::*;

/// The kind a column or beam's style is for, from its OPO type; `None` for any other object.
fn member_kind(opo_type: &str) -> Option<&'static str> {
    match opo_type {
        crate::members::COLUMN_TYPE => Some("column"),
        crate::members::BEAM_TYPE => Some("beam"),
        _ => None,
    }
}

/// The styles that the copied shapes take, so a paste into any document can bring them. Shapes that
/// take no style bring none.
#[must_use]
pub fn copied_styles(
    doc: &curva_document::Document,
    shapes: &[(curva_document::Shape, Option<u64>)],
) -> Vec<curva_document::ObjectStyle> {
    let mut styles: Vec<curva_document::ObjectStyle> = Vec::new();
    for (shape, _) in shapes {
        let curva_document::Shape::Opo(object) = shape else {
            continue;
        };
        let (Some(kind), Some(member)) = (member_kind(&object.opo_type), object.style.as_ref())
        else {
            continue;
        };
        let already = styles
            .iter()
            .any(|s| s.kind == kind && s.name == member.name);
        if already {
            continue;
        }
        if let Some(record) = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == member.name)
        {
            styles.push(record.clone());
        }
    }
    styles
}

/// The style a pasted column or beam takes in `doc`. Its style is brought into `doc` (under a new
/// name when the name is taken by other values, see `Document::bring_object_style`), and it keeps
/// its named size. When the copied styles do not hold its style, it takes none: its own numbers
/// stay, as an object on `Other` does.
pub fn paste_style(
    doc: &mut curva_document::Document,
    source: &[curva_document::ObjectStyle],
    object: &curva_document::opo::OpoObject,
) -> Option<curva_document::opo::StyleRef> {
    let member = object.style.as_ref()?;
    let kind = member_kind(&object.opo_type)?;
    let record = source
        .iter()
        .find(|s| s.kind == kind && s.name == member.name)?;
    let name = doc.bring_object_style(record);
    Some(curva_document::opo::StyleRef {
        name,
        size: member.size.clone(),
    })
}

/// Brings every column and beam that takes a named size of style `style` up to the style's numbers.
///
/// The caller records the change once, so one undo takes them all back. A member whose named size
/// the style no longer has turns to `Other`, with the numbers it had. A member on `Other` from the
/// start keeps its own numbers. Returns how many members were changed.
pub fn refresh_members(doc: &mut curva_document::Document, style: &str) -> usize {
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
    let mut changed = 0;
    for id in ids {
        let Some(object) = doc.opo_object(id) else {
            continue;
        };
        let kind = match object.opo_type.as_str() {
            crate::members::COLUMN_TYPE => "column",
            crate::members::BEAM_TYPE => "beam",
            _ => continue,
        };
        let Some(member) = object.style.clone() else {
            continue;
        };
        let Some(size_name) = member.size.clone() else {
            continue;
        };
        if member.name != style {
            continue;
        }
        let size = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == kind && s.name == style)
            .and_then(|s| s.sizes.iter().find(|z| z.name == size_name))
            .cloned();
        doc.edit_opo(id, |object| match size {
            Some(size) => {
                object.values.insert(
                    "width".into(),
                    serde_json::json!(size.width / crate::convert::MM),
                );
                object.values.insert(
                    "depth".into(),
                    serde_json::json!(size.height / crate::convert::MM),
                );
            }
            None => {
                object.style = Some(curva_document::opo::StyleRef {
                    name: member.name.clone(),
                    size: None,
                });
            }
        });
        changed += 1;
    }
    changed
}

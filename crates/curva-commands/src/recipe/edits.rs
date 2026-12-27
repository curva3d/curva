//! The changes a recipe's [`Edit`]s make to the document, kept apart from the runner so that it
//! stays under its line limit.

use super::OwnProfileDraft;
use curva_document::Document;
use curva_kernel::Point;

/// Sets a wall's path, as WallSetPath does; the wall rebuilds from it.
pub(super) fn set_wall_path(doc: &mut Document, wall: u64, path: Vec<Point>) {
    doc.edit_opo(wall, |o| {
        o.inputs.insert(curva_document::opo::PATH.to_owned(), path);
    });
}

/// Makes the profile of the draft, or, when a profile of that name exists (a re-pick), changes
/// its shape. Either is one undo step, and the members that use it are remade.
pub(super) fn own_profile(doc: &mut Document, draft: OwnProfileDraft) {
    let existing = doc
        .own_profiles()
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(&draft.name))
        .map(|p| p.id);
    match existing {
        Some(id) => {
            doc.set_own_profile_shape(id, draft.outline, draft.holes, draft.base);
        }
        None => {
            // The name was checked when the command made the draft, so a refusal cannot come.
            let _ = doc.add_own_profile(&draft.name, draft.outline, draft.holes, draft.base);
        }
    }
}

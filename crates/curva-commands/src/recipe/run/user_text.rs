//! The user text an edit gives the objects it made, some of it linked to other objects it made.

use super::Edit;
use curva_document::Document;

/// Each made object's pairs of user text, by its place in the edit.
pub(super) fn link_texts(
    doc: &mut Document,
    texts: Vec<(usize, Vec<(String, String)>)>,
    added: &[u64],
) {
    for (index, pairs) in texts {
        if let Some(&id) = added.get(index) {
            doc.add_user_text(id, &pairs);
        }
    }
}

/// Each made object's key set to the id of another made object, by their places in the edit.
pub(super) fn link_ids(doc: &mut Document, links: Vec<(usize, String, usize)>, added: &[u64]) {
    for (index, key, target) in links {
        if let (Some(&id), Some(&to)) = (added.get(index), added.get(target)) {
            doc.add_user_text(id, &[(key, to.to_string())]);
        }
    }
}

/// The user text an edit gives its objects, whichever of the two ways it is written.
pub(super) fn link(doc: &mut Document, edit: Edit, added: &[u64]) {
    match edit {
        Edit::UserText(texts) => link_texts(doc, texts, added),
        Edit::UserTextLink(links) => link_ids(doc, links, added),
        _ => {}
    }
}

//! The document's own id: a random one made with each new model, saved in the file, and kept on
//! save, Save As and undo. The IFC export makes its product ids from it, so two models never share
//! one. The id is set when the model is made, before any undo step, so undo never takes it away.

use super::*;
use std::hash::{BuildHasher, Hasher};

/// The document text key the id is kept under.
pub const DOCUMENT_ID_KEY: &str = ".curva.va.document.id";

impl Default for Document {
    /// A new, empty model, with its own id.
    fn default() -> Self {
        let mut doc = Self {
            state: Default::default(),
            selection: Default::default(),
            undo: Default::default(),
            redo: Default::default(),
            undo_dropped: Default::default(),
            saved: Default::default(),
            undo_limits: Default::default(),
            path: Default::default(),
            work_plane: Default::default(),
            work_origin: Default::default(),
            drawing_in: Default::default(),
            recording_history: Default::default(),
            history_made: Default::default(),
            remembered: Default::default(),
            remembered_text: Default::default(),
            last_changed: Default::default(),
            previous_selection: Default::default(),
            views: Default::default(),
            cplanes: Default::default(),
            styles: Default::default(),
            showing_points: Default::default(),
            grip_selection: Default::default(),
            edge_selection: Default::default(),
            face_selection: Default::default(),
            mesh_part_selection: Default::default(),
            corner_selection: Default::default(),
            lent: Default::default(),
            pick_tie: Default::default(),
            space: Default::default(),
            view: Default::default(),
            formats: Default::default(),
            repairs: Default::default(),
            just_opened: Default::default(),
            opened_views: Default::default(),
            opo_builder: Default::default(),
        };
        doc.set_document_text(DOCUMENT_ID_KEY, &fresh_id());
        doc
    }
}

impl Document {
    /// The document's own id, or empty for a model that has none yet.
    #[must_use]
    pub fn document_id(&self) -> &str {
        self.state
            .document_text
            .get(DOCUMENT_ID_KEY)
            .map_or("", String::as_str)
    }

    /// Gives a model that has no id one, as a file from before ids gets when it is opened. Not an
    /// undo step, and the model is saved with it.
    pub(crate) fn ensure_document_id(&mut self) {
        if self.document_id().is_empty() {
            self.set_document_text(DOCUMENT_ID_KEY, &fresh_id());
        }
    }
}

/// A new id: 128 random bits, as 32 hex digits. Each hasher is randomly keyed by the system, and the
/// time is mixed in, so two models made apart get different ids.
fn fresh_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut text = String::with_capacity(32);
    for _ in 0..2 {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(nanos);
        text.push_str(&format!("{:016x}", hasher.finish()));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("curva-docid-{name}-{}.curva", std::process::id()))
    }

    #[test]
    fn a_new_model_has_an_id_of_32_hex_digits_and_two_models_differ() {
        let first = Document::default();
        let second = Document::default();
        assert_eq!(first.document_id().len(), 32);
        assert!(first.document_id().chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first.document_id(), second.document_id());
    }

    #[test]
    fn save_and_open_keep_the_id() {
        let file = path("keep");
        let doc = Document::default();
        doc.write_copy(&file).expect("saves");
        let opened = Document::open(&file).expect("opens");
        let _ = std::fs::remove_file(&file);
        assert_eq!(opened.document_id(), doc.document_id());
    }

    #[test]
    fn an_old_file_without_an_id_gets_one_on_open_and_keeps_it_on_the_next_save() {
        let old = path("old");
        let next = path("next");
        let mut doc = Document::default();
        doc.set_document_text(DOCUMENT_ID_KEY, "");
        doc.write_copy(&old).expect("saves");
        let opened = Document::open(&old).expect("opens");
        assert_eq!(opened.document_id().len(), 32);
        opened.write_copy(&next).expect("saves");
        let again = Document::open(&next).expect("opens");
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::remove_file(&next);
        assert_eq!(again.document_id(), opened.document_id());
    }
}

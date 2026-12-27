//! Which model is open. Each document made, by new, open or load, gets a number no other document in
//! the run has, so a view can tell that the model it shows was replaced, not just changed. Not saved.

use crate::Document;

/// A document's identity. Made fresh by [`Default`], which is how every document is made, so a new or
/// opened file always has a different one from the file before it.
#[derive(Debug)]
pub(crate) struct Identity(u64);

impl Default for Identity {
    fn default() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

impl Document {
    /// This model's identity: it changes when a different document is made, not when this one is
    /// edited, undone or redone.
    #[must_use]
    pub fn identity(&self) -> u64 {
        self.identity.0
    }
}

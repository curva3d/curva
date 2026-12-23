//! Document-level style methods: the styles a document holds and the changes that keep the
//! history in step (see [`Document::record_change`]).

use crate::{Document, ObjectStyle};

impl Document {
    /// The architecture styles the document holds. See [`ObjectStyle`].
    #[must_use]
    pub fn object_styles(&self) -> &[ObjectStyle] {
        &self.state.object_styles
    }

    /// Replaces every stored style at once. Crate-private on purpose: a replacement made from
    /// another crate's rules would drop any style or field that crate does not know. Other crates
    /// change styles with [`Self::add_object_style`] and [`Self::edit_object_style`], which keep
    /// the rest of the records as they are.
    #[cfg(test)]
    pub(crate) fn set_object_styles(&mut self, styles: Vec<ObjectStyle>) {
        self.state.object_styles = styles;
    }

    /// Adds a stored style. Returns false, and adds nothing, when a style of the same kind and name
    /// is already stored. The caller records the change with [`Self::record_change`].
    pub fn add_object_style(&mut self, style: ObjectStyle) -> bool {
        if self
            .state
            .object_styles
            .iter()
            .any(|s| s.kind == style.kind && s.name == style.name)
        {
            return false;
        }
        self.state.object_styles.push(style);
        true
    }

    /// Changes the stored style of `kind` named `name` in place. Only that record is touched: the
    /// other styles, and any field of this one that this version does not know, stay as they are.
    /// Returns false when there is no such style. The caller records the change with
    /// [`Self::record_change`] (taking the state before it), so undo brings the old style back.
    pub fn edit_object_style(
        &mut self,
        kind: &str,
        name: &str,
        change: impl FnOnce(&mut ObjectStyle),
    ) -> bool {
        match self
            .state
            .object_styles
            .iter_mut()
            .find(|s| s.kind == kind && s.name == name)
        {
            Some(style) => {
                change(style);
                true
            }
            None => false,
        }
    }
}

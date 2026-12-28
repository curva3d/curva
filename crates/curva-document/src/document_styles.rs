//! The architecture styles a document holds: reading, adding, bringing in and editing them.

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

    /// Brings a style from another document (a pasted object's) into this one, and returns the name
    /// it has here. A style with the same name and the same values is used as it is. A style with
    /// the same name and other values is kept too, under the first free `Name (2)`, `Name (3)`, …
    /// The caller records the change with [`Self::record_change`].
    pub fn bring_object_style(&mut self, from: &ObjectStyle) -> String {
        let same_here = self
            .state
            .object_styles
            .iter()
            .any(|s| s.kind == from.kind && s.name == from.name && s.same_values(from));
        if same_here {
            return from.name.clone();
        }
        let mut name = from.name.clone();
        let mut n = 2;
        while self
            .state
            .object_styles
            .iter()
            .any(|s| s.kind == from.kind && s.name == name)
        {
            name = format!("{} ({n})", from.name);
            n += 1;
        }
        let mut copy = from.clone();
        copy.name = name.clone();
        self.state.object_styles.push(copy);
        name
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

impl Document {
    /// Removes the stored style of `kind` named `name`. Returns false when there is none. The
    /// caller records the change with [`Self::record_change`]. Objects that use the style are not
    /// changed here; the architecture crate checks and moves them first.
    pub fn remove_object_style(&mut self, kind: &str, name: &str) -> bool {
        let before = self.state.object_styles.len();
        self.state
            .object_styles
            .retain(|s| !(s.kind == kind && s.name == name));
        self.state.object_styles.len() != before
    }
}

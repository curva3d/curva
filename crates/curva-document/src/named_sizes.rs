//! Named sizes of doors and windows: a list kept in the document that the Properties panel offers
//! for an opening's width and height, and that people can add to. Sizes are in metres, as the
//! library's nominal sizes are, and a name is the size in millimetres.

use crate::Document;
use serde::{Deserialize, Serialize};

/// Whether a named size is for doors or for windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeKind {
    /// A door leaf.
    Door,
    /// A window.
    Window,
}

/// A size with a name, for a door or a window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedSize {
    /// The kind of opening it is for.
    pub kind: SizeKind,
    /// The name shown, such as `900 x 2100`.
    pub name: String,
    /// The width, in metres.
    pub width: f64,
    /// The height, in metres.
    pub height: f64,
}

impl NamedSize {
    /// A size named by its width and height in millimetres, such as `900 x 2100`.
    #[must_use]
    pub fn new(kind: SizeKind, width: f64, height: f64) -> Self {
        Self {
            kind,
            name: format!(
                "{} x {}",
                (width * 1000.0).round(),
                (height * 1000.0).round()
            ),
            width,
            height,
        }
    }
}

/// The sizes a document starts with: common metric door leaves and windows.
#[must_use]
pub fn default_named_sizes() -> Vec<NamedSize> {
    [
        (SizeKind::Door, 0.80, 2.10),
        (SizeKind::Door, 0.90, 2.10),
        (SizeKind::Door, 1.00, 2.10),
        (SizeKind::Door, 1.20, 2.10),
        (SizeKind::Window, 0.60, 0.60),
        (SizeKind::Window, 0.90, 1.20),
        (SizeKind::Window, 1.20, 1.35),
        (SizeKind::Window, 1.50, 1.50),
    ]
    .into_iter()
    .map(|(kind, width, height)| NamedSize::new(kind, width, height))
    .collect()
}

impl Document {
    /// The named sizes of one kind, in the order they are listed.
    #[must_use]
    pub fn named_sizes(&self, kind: SizeKind) -> Vec<&NamedSize> {
        self.state
            .named_sizes
            .iter()
            .filter(|s| s.kind == kind)
            .collect()
    }

    /// Adds a named size. Refused when the name is empty, a side is not above zero, or the name is
    /// already used for that kind.
    pub fn add_named_size(&mut self, size: NamedSize) -> bool {
        let valid = !size.name.trim().is_empty() && size.width > 0.0 && size.height > 0.0;
        let taken = self
            .state
            .named_sizes
            .iter()
            .any(|s| s.kind == size.kind && s.name == size.name);
        if !valid || taken {
            return false;
        }
        self.state.named_sizes.push(size);
        true
    }
}

#[cfg(test)]
mod named_size_tests {
    use super::{NamedSize, SizeKind, default_named_sizes};
    use crate::Document;

    #[test]
    fn the_default_list_has_common_door_leaves_and_windows() {
        let list = default_named_sizes();
        assert!(
            list.iter()
                .any(|s| s.name == "900 x 2100" && s.kind == SizeKind::Door)
        );
        assert!(
            list.iter()
                .any(|s| s.name == "1200 x 1350" && s.kind == SizeKind::Window)
        );
    }

    #[test]
    fn a_document_lists_the_sizes_of_one_kind_and_can_add_its_own() {
        let mut doc = Document::default();
        assert_eq!(doc.named_sizes(SizeKind::Door).len(), 4);
        assert!(doc.add_named_size(NamedSize::new(SizeKind::Door, 0.75, 2.05)));
        assert_eq!(doc.named_sizes(SizeKind::Door).len(), 5);
        assert_eq!(
            doc.named_sizes(SizeKind::Window).len(),
            4,
            "windows are unchanged"
        );
    }

    #[test]
    fn a_name_used_for_the_same_kind_or_an_empty_size_is_refused() {
        let mut doc = Document::default();
        assert!(
            !doc.add_named_size(NamedSize::new(SizeKind::Door, 0.9, 2.1)),
            "the name is taken"
        );
        assert!(
            !doc.add_named_size(NamedSize::new(SizeKind::Window, 0.0, 1.0)),
            "no width"
        );
        let mut unnamed = NamedSize::new(SizeKind::Door, 0.7, 2.0);
        unnamed.name = "  ".to_owned();
        assert!(!doc.add_named_size(unnamed));
    }
}

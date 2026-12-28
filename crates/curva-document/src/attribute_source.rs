//! Where an attribute of an object comes from: its layer, its own value, or its parent. One type
//! serves the colour, the linetype and the print width, as in Rhino.

use serde::{Deserialize, Serialize};

/// Where a colour, linetype or print width comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttributeSource {
    /// From its layer.
    #[default]
    Layer,
    /// Its own value.
    Object,
    /// From its parent: the host wall of a door or window, or the block instance of a block member
    /// (in nested blocks, one step up at a time).
    Parent,
}

impl AttributeSource {
    /// Whether it comes from its layer, the default, which a saved file need not store.
    #[must_use]
    pub fn is_layer(&self) -> bool {
        matches!(self, Self::Layer)
    }
}

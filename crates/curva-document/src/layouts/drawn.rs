//! A layout as it draws: one resolved copy, so every reader of a detail's projection, look, display,
//! hidden layers, scale and lock reads the same answer as the drawing. It is made from the stored
//! layout and is never written back: it has no way to become a stored [`Layout`] again.

use super::{Detail, Layout};
use crate::Document;

/// A layout whose details are resolved as they draw (see [`Document::layout_as_drawn`]). Read it
/// through [`DrawnLayout::as_layout`]; nothing here changes the document.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnLayout {
    layout: Layout,
}

impl DrawnLayout {
    /// The resolved layout, for readers. Its details carry the scale, projection, look, display,
    /// hidden layers and lock that the drawing uses.
    #[must_use]
    pub fn as_layout(&self) -> &Layout {
        &self.layout
    }
}

impl Document {
    /// Every sheet as it draws, in sheet order: what a reader of a sheet's scale, north, scale bar or
    /// table takes when it has the document (see [`Document::layout_as_drawn`]).
    #[must_use]
    pub fn sheets_as_drawn(&self) -> Vec<Layout> {
        self.layouts()
            .iter()
            .map(|layout| self.layout_as_drawn(layout).as_layout().clone())
            .collect()
    }

    /// The layout as it draws: each detail is [`Document::detail_as_drawn`], with its lock resolved
    /// from the detail and its saved view. The stored layout is not changed.
    #[must_use]
    pub fn layout_as_drawn(&self, layout: &Layout) -> DrawnLayout {
        let details: Vec<Detail> = layout
            .details
            .iter()
            .map(|detail| {
                let drawn = self.detail_as_drawn(detail);
                let locked = detail.locked || detail.view.is_some_and(|id| self.view_id_locked(id));
                Detail { locked, ..drawn }
            })
            .collect();
        DrawnLayout {
            layout: Layout {
                details,
                ..layout.clone()
            },
        }
    }
}

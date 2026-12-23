//! The layout clipboard (spec `layouts-and-views-panels.md` §3, Copy and Paste): a sheet copied
//! out of the model with its objects and the views its details show, so it outlives the sheet it
//! came from. Pasting gives the copy new ids and the next free number, as a Duplicate does.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{Document, layouts::Layout, object::Object};

/// A sheet on the clipboard: the sheet, its objects, and for each detail frame the view it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutClip {
    layout: Layout,
    objects: Vec<Object>,
    /// The view id each detail's frame shows, by the frame's id as it was copied.
    views: BTreeMap<u64, u64>,
}

impl LayoutClip {
    /// The name of the sheet on the clipboard.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.layout.name
    }
}

impl Document {
    /// A copy of a sheet for the clipboard. None when there is no such sheet.
    #[must_use]
    pub fn clip_layout(&self, id: u64) -> Option<LayoutClip> {
        let layout = self.layout(id)?.clone();
        let objects = self
            .state
            .objects
            .iter()
            .filter(|o| o.space == Some(id))
            .map(|o| Object::clone(o))
            .collect();
        let views = layout
            .details
            .iter()
            .filter_map(|detail| {
                self.state
                    .detail_views
                    .get(&detail.frame)
                    .map(|view| (detail.frame, *view))
            })
            .collect();
        Some(LayoutClip {
            layout,
            objects,
            views,
        })
    }

    /// Pastes a sheet from the clipboard as a new sheet at the end of the order. Its objects and
    /// details get new ids; a detail shows its view again when that view is still in the model.
    /// Returns the new sheet's id.
    pub fn paste_layout(&mut self, clip: &LayoutClip) -> Option<u64> {
        let copy = self.state.next_layout;
        self.state.next_layout += 1;
        let mut layout = clip.layout.clone();
        layout.id = copy;
        // No two sheets have the same number, so the copy takes the next free one.
        layout.user_text.remove(crate::layout_folders::NUMBER);
        let mut renamed = BTreeMap::new();
        for object in &clip.objects {
            let mut object = object.clone();
            renamed.insert(object.id, self.state.next_id);
            object.id = self.state.next_id;
            self.state.next_id += 1;
            object.space = Some(copy);
            self.state.objects.push(Arc::new(object));
        }
        let mut shown = Vec::new();
        layout.details.retain_mut(|detail| {
            let Some(frame) = renamed.get(&detail.frame).copied() else {
                return false;
            };
            if let Some(view) = clip.views.get(&detail.frame) {
                shown.push((frame, *view));
            }
            detail.frame = frame;
            true
        });
        for (frame, view) in shown {
            if self.view_by_id(view).is_some() {
                self.state.detail_views.insert(frame, view);
            }
        }
        self.state.layouts.push(layout);
        Some(copy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::PaperUnit;

    #[test]
    fn a_clipped_sheet_pastes_as_a_new_sheet_with_its_own_ids() {
        let mut doc = Document::default();
        let sheet = doc.add_layout_sized("A-101".into(), [297.0, 210.0], PaperUnit::Millimetres);
        let clip = doc.clip_layout(sheet).expect("the sheet is there");
        let pasted = doc.paste_layout(&clip).expect("it pastes");
        assert_ne!(pasted, sheet);
        assert_eq!(
            doc.layout(pasted).map(|l| l.name.clone()),
            Some("A-101".into())
        );
        assert_eq!(clip.name(), "A-101");
    }

    #[test]
    fn a_clip_outlives_the_sheet_it_came_from() {
        let mut doc = Document::default();
        let sheet = doc.add_layout_sized("A-101".into(), [297.0, 210.0], PaperUnit::Millimetres);
        let clip = doc.clip_layout(sheet).expect("the sheet is there");
        doc.delete_layout(sheet);
        let pasted = doc.paste_layout(&clip).expect("the clip still pastes");
        assert!(doc.layout(pasted).is_some());
    }
}

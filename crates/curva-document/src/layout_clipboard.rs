//! The layout clipboard (spec `layouts-and-views-panels.md` §3, Copy and Paste): a sheet copied
//! out of the model with its objects, its layers, the views its details show and their titles, so
//! it outlives the sheet it came from and can be pasted into another model. Pasting gives the copy
//! new ids. A name already in use takes the next free number ("A-101 2", "Plan 2").

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::annotation::AnnotationStyle;
use crate::detail_titles::DetailTitle;
use crate::layers::Layer;
use crate::style::ViewStyle;
use crate::views::SavedView;
use crate::{Document, Shape, layouts::Layout, object::Object};

/// A sheet on the clipboard: the sheet, its objects and their layers, and for each detail frame
/// the view it shows and its title, all as they were copied.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutClip {
    layout: Layout,
    objects: Vec<Object>,
    layers: Vec<Layer>,
    /// The view each detail's frame shows, copied whole so another model can take it.
    shown: BTreeMap<u64, SavedView>,
    titles: BTreeMap<u64, DetailTitle>,
    /// The model styles the shown views draw with, by name, and the annotation styles the
    /// objects use, as they were copied.
    view_styles: Vec<ViewStyle>,
    annotation_styles: Vec<AnnotationStyle>,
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
        let objects: Vec<Object> = self
            .state
            .objects
            .iter()
            .filter(|o| o.space == Some(id))
            .map(|o| Object::clone(o))
            .collect();
        let layers = self
            .state
            .layers
            .iter()
            .filter(|layer| objects.iter().any(|o| o.layer == layer.id))
            .cloned()
            .collect();
        let mut shown = BTreeMap::new();
        let mut titles = BTreeMap::new();
        for detail in &layout.details {
            let frame = detail.frame;
            if let Some(view) = self
                .state
                .detail_views
                .get(&frame)
                .and_then(|v| self.view_by_id(*v))
            {
                shown.insert(frame, view.clone());
            }
            if let Some(title) = self.state.detail_titles.get(&frame) {
                titles.insert(frame, title.clone());
            }
        }
        let mut view_styles: Vec<ViewStyle> = Vec::new();
        for view in shown.values() {
            let Some(name) = view.style.as_deref() else {
                continue;
            };
            let held = view_styles.iter().any(|s| s.name == name);
            if let (false, Some(style)) = (held, self.style_named(name)) {
                view_styles.push(style.into_owned());
            }
        }
        let mut annotation_styles: Vec<AnnotationStyle> = Vec::new();
        for object in &objects {
            if let Shape::Annotation(a) = &object.shape {
                let id = a.style();
                if !annotation_styles.iter().any(|s| s.id == id) {
                    annotation_styles.push(self.annotation_style(id));
                }
            }
        }
        Some(LayoutClip {
            layout,
            objects,
            layers,
            shown,
            titles,
            view_styles,
            annotation_styles,
        })
    }

    /// Pastes a sheet from the clipboard as a new sheet at the end of the order. Its objects and
    /// details get new ids. Layers are matched by name, and a layer the model lacks is added. A
    /// view the model already has, unchanged, is shown again; otherwise the view is copied under
    /// a free name. A name already in use takes the next free number. Returns the new sheet's id.
    pub fn paste_layout(&mut self, clip: &LayoutClip) -> Option<u64> {
        let layers = self.paste_layers(&clip.layers);
        let annotations = self.paste_annotation_styles(&clip.annotation_styles);
        self.paste_view_styles(&clip.view_styles);
        let copy = self.state.next_layout;
        self.state.next_layout += 1;
        let mut layout = clip.layout.clone();
        layout.id = copy;
        layout.name = numbered(&layout.name, |name| {
            self.state.layouts.iter().any(|l| l.name == name)
        });
        // No two sheets have the same number, so the copy takes the next free one.
        layout.user_text.remove(crate::layout_folders::NUMBER);
        let mut renamed = BTreeMap::new();
        for object in &clip.objects {
            let mut object = object.clone();
            renamed.insert(object.id, self.state.next_id);
            object.id = self.state.next_id;
            self.state.next_id += 1;
            object.space = Some(copy);
            object.layer = layers.get(&object.layer).copied().unwrap_or(object.layer);
            if let Shape::Annotation(a) = &mut object.shape {
                let style = annotations.get(&a.style()).copied().unwrap_or(a.style());
                a.set_style(style);
            }
            self.state.objects.push(Arc::new(object));
        }
        let mut from = Vec::new();
        layout.details.retain_mut(|detail| {
            let Some(frame) = renamed.get(&detail.frame).copied() else {
                return false;
            };
            from.push((detail.frame, frame));
            detail.frame = frame;
            true
        });
        for (old, frame) in from {
            if let Some(view) = clip.shown.get(&old) {
                let id = self.paste_view(view);
                self.state.detail_views.insert(frame, id);
            }
            if let Some(title) = clip.titles.get(&old) {
                self.state.detail_titles.insert(frame, title.clone());
            }
        }
        self.state.layouts.push(layout);
        Some(copy)
    }

    /// The model's annotation style for each clipboard style, by name; a missing one is added.
    fn paste_annotation_styles(&mut self, styles: &[AnnotationStyle]) -> BTreeMap<u64, u64> {
        let mut map = BTreeMap::new();
        for style in styles {
            map.insert(style.id, self.add_annotation_style(style.clone()));
        }
        map
    }

    /// Adds each clipboard view style the model lacks. A style the model already has by its name
    /// is kept as the model has it.
    fn paste_view_styles(&mut self, styles: &[ViewStyle]) {
        for style in styles {
            if self.style_named(&style.name).is_none() {
                // The name was just checked to be free, so the save cannot be refused for it.
                let _ = self.save_style(style.clone());
            }
        }
    }

    /// The model's layer for each clipboard layer, by name; a missing layer is added as it was.
    fn paste_layers(&mut self, layers: &[Layer]) -> BTreeMap<u64, u64> {
        let mut map = BTreeMap::new();
        for layer in layers {
            let existing = self
                .state
                .layers
                .iter()
                .find(|l| l.name == layer.name)
                .map(|l| l.id);
            let id = existing.unwrap_or_else(|| {
                let id = self.state.next_layer;
                self.state.next_layer += 1;
                self.state.layers.push(Layer {
                    id,
                    ..layer.clone()
                });
                id
            });
            map.insert(layer.id, id);
        }
        map
    }

    /// The id of a view the model already holds unchanged, or of a copy saved under a free name.
    fn paste_view(&mut self, view: &SavedView) -> u64 {
        if self.view_by_id(view.id) == Some(view) {
            return view.id;
        }
        let name = numbered(&view.name, |name| self.saved_view(name).is_some());
        let mut copy = view.clone();
        copy.id = 0;
        copy.name.clone_from(&name);
        self.save_view(copy);
        self.saved_view(&name).map_or(0, |saved| saved.id)
    }
}

/// The name itself when nothing has it, else the first of "name 2", "name 3" … that is free.
fn numbered(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    (2u32..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::PaperUnit;

    fn view(name: &str, target: [f64; 3]) -> SavedView {
        serde_json::from_value(serde_json::json!({
            "name": name, "kind": "Top", "target": target, "yaw": 0.0, "pitch": 0.0,
            "distance": 5.0, "parallel": true, "scale": 0.02,
        }))
        .unwrap()
    }

    #[test]
    fn a_clipped_sheet_pastes_as_a_new_sheet_with_its_own_ids() {
        let mut doc = Document::default();
        let sheet = doc.add_layout_sized("A-101".into(), [297.0, 210.0], PaperUnit::Millimetres);
        let clip = doc.clip_layout(sheet).expect("the sheet is there");
        let pasted = doc.paste_layout(&clip).expect("it pastes");
        assert_ne!(pasted, sheet);
        assert_eq!(
            doc.layout(pasted).map(|l| l.name.clone()),
            Some("A-101 2".into())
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

    #[test]
    fn a_view_another_model_holds_differently_is_copied_under_a_free_name() {
        let mut from = Document::default();
        from.save_view(view("Plan", [1.0, 2.0, 0.0]));
        let id = from.saved_view("Plan").unwrap().id;
        let sheet = from.add_layout_sized("A-101".into(), [297.0, 210.0], PaperUnit::Millimetres);
        from.place_view_in_free_space(id, sheet, None, None)
            .unwrap();
        let clip = from.clip_layout(sheet).expect("the sheet is there");

        let mut to = Document::default();
        to.save_view(view("Plan", [9.0, 9.0, 0.0]));
        let pasted = to.paste_layout(&clip).expect("it pastes");
        let copy = to.saved_view("Plan 2").expect("the copy takes a free name");
        assert_eq!(copy.target, [1.0, 2.0, 0.0]);
        assert_eq!(
            to.saved_view("Plan").unwrap().target,
            [9.0, 9.0, 0.0],
            "kept"
        );
        let shown = to
            .state()
            .layouts
            .iter()
            .find(|l| l.id == pasted)
            .unwrap()
            .details[0]
            .frame;
        assert_eq!(to.state().detail_views.get(&shown), Some(&copy.id));
    }
}

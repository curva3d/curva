//! Pasting a sheet from another file into this set: its title block, its revisions and its objects come over as one new
//! sheet, numbered in this set's series.

use crate::annotation::AnnotationStyle;
use crate::templates::TEMPLATE;
use crate::{Document, Linetype, Object, Shape};

impl Document {
    /// Pastes sheet `layout` of `source`, another file's document, into this set as one new sheet at the end. Its user
    /// text (the title block), revisions and objects come over. Its objects take new ids here, their layers are the
    /// layers of the same names in this set (else the current layer), and a custom linetype comes over by name and
    /// pattern. Its number is not kept: the sheet takes the next number of this set's series in `folder`, as a new
    /// sheet does, and its name is made unused here. It is not a template, and it has not been printed here.
    ///
    /// Its detail views come over with their settings: scale, view, lock, display style and look, and the layers hidden
    /// in them (by name, as for objects; a layer this set lacks is shown). Each is framed by the pasted copy of its
    /// frame, and shows this set's model, not the other file's; a detail whose frame is not on the sheet is left out.
    /// Blocks are not carried over: their ids name this document's, not the other file's. Each
    /// annotation keeps the look it had in the other file: its style is taken from the other file by id, and this set
    /// uses a style of the same name and settings if it has one, else it adds the style under a new id (named
    /// differently if another style here already has the name). The annotation points at that style.
    ///
    /// This is not an undo step by itself: the caller records the change, as for any other. None when `source` has no
    /// such sheet.
    pub fn paste_sheet(
        &mut self,
        source: &Document,
        layout: u64,
        folder: Option<&str>,
    ) -> Option<u64> {
        let mut sheet = source.layout(layout)?.clone();
        let id = self.state.next_layout;
        self.state.next_layout += 1;
        sheet.id = id;
        sheet.name = self.unused_layout_name(&sheet.name);
        let their_details = std::mem::take(&mut sheet.details);
        sheet.printed_stamp = None;
        sheet.user_text.remove(TEMPLATE);
        self.state.layouts.push(sheet);

        let on_it: Vec<std::sync::Arc<Object>> = source
            .state()
            .objects
            .iter()
            .filter(|object| object.space == Some(layout))
            .cloned()
            .collect();
        let mut renamed = std::collections::BTreeMap::new();
        // The other file's annotation style id to this set's id for it.
        let mut styles = std::collections::BTreeMap::new();
        for theirs in on_it {
            let mut object: Object = (*theirs).clone();
            renamed.insert(object.id, self.state.next_id);
            object.id = self.state.next_id;
            self.state.next_id += 1;
            object.space = Some(id);
            object.layer = self.layer_as_in(source, theirs.layer);
            if let Linetype::Custom(_) = object.linetype {
                let name = source.state().linetype_name(object.linetype);
                let pattern = source.state().linetype_pattern(object.linetype).to_vec();
                object.linetype = self.add_linetype(&name, &pattern);
            }
            // Groups, recipes and live links name this document's objects, not the other file's.
            object.recipe = None;
            object.group = None;
            object.live = None;
            object.input_of = None;
            if let Shape::Opo(opo) = &mut object.shape {
                opo.host = None;
            }
            if let Shape::Annotation(annotation) = &mut object.shape {
                let theirs_style = annotation.style();
                let ours = match styles.get(&theirs_style) {
                    Some(&ours) => ours,
                    None => {
                        let ours = self.paste_annotation_style(source, theirs_style);
                        styles.insert(theirs_style, ours);
                        ours
                    }
                };
                annotation.set_style(ours);
            }
            self.state.objects.push(std::sync::Arc::new(object));
        }
        // Each pasted detail is framed by the pasted copy of its frame. Its layers hidden there are this set's layers of
        // the same names; a layer this set lacks is not hidden.
        let ours_by_layer: std::collections::BTreeMap<u64, u64> = source
            .state()
            .layers
            .iter()
            .filter_map(|theirs| {
                self.state
                    .layers
                    .iter()
                    .find(|ours| ours.name == theirs.name)
                    .map(|ours| (theirs.id, ours.id))
            })
            .collect();
        let details: Vec<_> = their_details
            .into_iter()
            .filter_map(|mut detail| {
                detail.frame = *renamed.get(&detail.frame)?;
                detail.hidden_layers = detail
                    .hidden_layers
                    .iter()
                    .filter_map(|layer| ours_by_layer.get(layer).copied())
                    .collect();
                Some(detail)
            })
            .collect();
        if let Some(pasted) = self.state.layouts.iter_mut().find(|l| l.id == id) {
            pasted.details = details;
        }
        // The pasted scale bars and north arrows name the pasted frames, not this set's objects with the same ids.
        self.point_annotation_frames(id, &renamed);
        self.point_revision_tables(layout, id);
        self.place_new_sheet(id, folder);
        Some(id)
    }

    /// The id here of annotation style `theirs` of `source`: this set's style with the same name and settings if it
    /// has one, else the style added under a new id, named differently only if another style here has its name.
    fn paste_annotation_style(&mut self, source: &Document, theirs: u64) -> u64 {
        let style = source.annotation_style(theirs);
        if let Some(held) = self.annotation_styles().into_iter().find(|h| {
            AnnotationStyle {
                id: h.id,
                ..style.clone()
            } == *h
        }) {
            return held.id;
        }
        let mut name = style.name.clone();
        let mut copies = 2;
        while self
            .annotation_styles()
            .iter()
            .any(|s| s.name.eq_ignore_ascii_case(&name))
        {
            name = format!("{} ({copies})", style.name);
            copies += 1;
        }
        if self.state.annotation_styles.is_empty() {
            self.state.annotation_styles = self.annotation_styles();
        }
        let styles = &mut self.state.annotation_styles;
        let id = styles.iter().map(|s| s.id).max().map_or(0, |m| m + 1);
        styles.push(AnnotationStyle { id, name, ..style });
        id
    }

    /// The id of this set's layer with the name of layer `layer` in `source`, else the current layer.
    fn layer_as_in(&self, source: &Document, layer: u64) -> u64 {
        source
            .state()
            .layer(layer)
            .and_then(|theirs| self.state.layers.iter().find(|l| l.name == theirs.name))
            .map_or(self.state.current_layer, |ours| ours.id)
    }

    /// A document holding only sheet `layout` of this one, with its objects and every layer and linetype of this set,
    /// for a sheet clipboard: once it is kept, another file can paste it with `paste_sheet`, whatever this file does
    /// next. It is a new document, so it has an identity of its own. None when there is no such sheet.
    #[must_use]
    pub fn sheet_copy(&self, layout: u64) -> Option<Document> {
        self.layout(layout)?;
        let mut state = self.state.clone();
        state.layouts.retain(|l| l.id == layout);
        state.objects.retain(|o| o.space == Some(layout));
        Some(Document {
            state,
            ..Document::default()
        })
    }

    /// Pastes sheet `layout` of `source` as a new sheet right after sheet `after` of this set, in `after`'s folder and
    /// numbered in that folder's series, as `paste_sheet` does. This is not an undo step by itself. None when either
    /// sheet is missing.
    pub fn paste_sheet_after(&mut self, source: &Document, layout: u64, after: u64) -> Option<u64> {
        let folder = self.layout(after)?.folder().map(str::to_owned);
        let id = self.paste_sheet(source, layout, folder.as_deref())?;
        self.place_after(id, after);
        Some(id)
    }

    /// Copies sheet `layout` of this set, as `duplicate_layout` does, and puts the copy right after sheet `after`, in
    /// its folder, numbered in that series. The copy keeps its objects and title block but no details. This is not an
    /// undo step by itself. None when either sheet is missing.
    pub fn duplicate_sheet_after(&mut self, layout: u64, after: u64) -> Option<u64> {
        let name = self.layout(layout)?.name.clone();
        let name = if name.is_empty() {
            String::new()
        } else {
            self.unused_layout_name(&name)
        };
        let folder = self.layout(after)?.folder().map(str::to_owned);
        let copy = self.duplicate_layout(layout, name)?;
        self.place_after(copy, after);
        self.place_new_sheet(copy, folder.as_deref());
        Some(copy)
    }

    /// Moves sheet `id` to the place right after sheet `after`, in `after`'s folder.
    fn place_after(&mut self, id: u64, after: u64) {
        let folder = self
            .layout(after)
            .and_then(|l| l.folder())
            .map(str::to_owned);
        let next = self
            .layouts()
            .iter()
            .skip_while(|l| l.id != after)
            .skip(1)
            .find(|l| l.id != id)
            .map(|l| l.id);
        self.place_layout(id, folder.as_deref(), next);
    }
}

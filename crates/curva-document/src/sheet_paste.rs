//! Pasting a sheet from another file into this set: its title block, its revisions and its objects come over as one new
//! sheet, numbered in this set's series.

use crate::templates::TEMPLATE;
use crate::{Document, Linetype, Object, Shape};

impl Document {
    /// Pastes sheet `layout` of `source`, another file's document, into this set as one new sheet at the end. Its user
    /// text (the title block), revisions and objects come over. Its objects take new ids here, their layers are the
    /// layers of the same names in this set (else the current layer), and a custom linetype comes over by name and
    /// pattern. Its number is not kept: the sheet takes the next number of this set's series in `folder`, as a new
    /// sheet does, and its name is made unused here. It is not a template, and it has not been printed here.
    ///
    /// Its detail views are left out, since the model they show is in the other file; their frames stay on the sheet as
    /// plain rectangles. Blocks and annotation styles are not carried over: their ids name this document's, not the
    /// other file's.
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
        sheet.details.clear();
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
        for theirs in on_it {
            let mut object: Object = (*theirs).clone();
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
            self.state.objects.push(std::sync::Arc::new(object));
        }
        self.point_revision_tables(layout, id);
        self.place_new_sheet(id, folder);
        Some(id)
    }

    /// The id of this set's layer with the name of layer `layer` in `source`, else the current layer.
    fn layer_as_in(&self, source: &Document, layer: u64) -> u64 {
        source
            .state()
            .layer(layer)
            .and_then(|theirs| self.state.layers.iter().find(|l| l.name == theirs.name))
            .map_or(self.state.current_layer, |ours| ours.id)
    }
}

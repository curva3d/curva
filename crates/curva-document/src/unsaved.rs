//! Whether the model has changes that are not saved (#996): what a save would write now,
//! beside what was last saved or opened.

use crate::{Body, Document, SavedCPlane, SavedView, State, style};

/// What the file held when the model was last saved or opened.
#[derive(Debug)]
pub(crate) struct Saved {
    state: State,
    views: Vec<SavedView>,
    cplanes: Vec<SavedCPlane>,
    view_extras: crate::clone_folders::ViewExtras,
    styles: Vec<style::ViewStyle>,
}

impl Document {
    /// Sets or forgets the file the document saves to, as when a recovered copy is opened on
    /// behalf of the file it was made from.
    pub fn set_path(&mut self, path: Option<std::path::PathBuf>) {
        // The file as it is now is the one to compare against: a change made after this point,
        // by another window or program, is then noticed before a save overwrites it.
        self.disk = path.as_deref().and_then(crate::disk::Stamp::of_file);
        self.path = path;
    }

    /// Whether the model differs from what was last saved or opened. An undo back to that is
    /// clean again. A model never saved has nothing to lose while it holds nothing.
    #[must_use]
    pub fn unsaved_changes(&self) -> bool {
        match &self.saved {
            Some(saved) => {
                saved.state != self.state
                    || saved.views != self.views
                    || saved.cplanes != self.cplanes
                    || saved.view_extras != self.view_extras
                    || saved.styles != self.styles
            }
            None => !self.state.objects.is_empty() || !self.state.blocks.is_empty(),
        }
    }

    /// Counts the model as it stands as saved: just written to its file, or just opened.
    pub(crate) fn mark_saved(&mut self) {
        self.saved = Some(Box::new(Saved {
            state: self.state.clone(),
            views: self.views.clone(),
            cplanes: self.cplanes.clone(),
            view_extras: self.view_extras.clone(),
            styles: self.styles.clone(),
        }));
    }

    /// Counts the model as not saved anywhere, as a copy recovered after a crash is.
    pub fn mark_unsaved(&mut self) {
        self.saved = None;
    }

    /// A healed body takes its quick reading's place in what was saved too, so that healing
    /// after opening is not taken for a change.
    pub(crate) fn repair_saved(&mut self, faces: usize, healed: &Body) {
        if let Some(saved) = &mut self.saved {
            crate::repairs::heal(&mut saved.state, faces, healed);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use curva_kernel::Curve;

    fn line(to: f64) -> Curve {
        Curve::line([0.0; 3], [to, 0.0, 0.0]).unwrap()
    }

    /// A command's change: the model before it is recorded for undo.
    fn change(doc: &mut Document, curve: Curve) {
        let before = doc.state().clone();
        doc.add(curve);
        doc.record_change(before);
    }

    #[test]
    fn changes_count_as_unsaved_until_the_model_is_saved_or_opened() {
        let folder = std::env::temp_dir().join(format!("curva-unsaved-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("model.curva");
        let mut doc = Document::default();
        assert!(!doc.unsaved_changes(), "a new model has nothing to save");
        change(&mut doc, line(1.0));
        assert!(doc.unsaved_changes());
        doc.save(&path).unwrap();
        assert!(!doc.unsaved_changes(), "saving makes it clean");
        change(&mut doc, line(2.0));
        assert!(doc.unsaved_changes(), "a change after saving is unsaved");
        assert!(doc.undo());
        assert!(!doc.unsaved_changes(), "undone back to what was saved");
        // Undone past the save, then changed: as many steps as when saved, but not the same.
        assert!(doc.undo());
        change(&mut doc, line(3.0));
        assert!(doc.unsaved_changes());
        let mut replaced = Document::default();
        replaced.replace_with(Document::open(&path).unwrap());
        assert!(!replaced.unsaved_changes(), "an opened file is clean");
        replaced.mark_unsaved();
        assert!(replaced.unsaved_changes(), "a recovered copy is not saved");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

//! The one-click switch on a plan view that shows what lies above its cut (slabs, beams and roofs of
//! the storey above). It is a setting of the saved view, so it is kept with the view, renames with it,
//! and is copied with a duplicate. A view the switch has not touched shows it.

use crate::Document;

impl Document {
    /// Whether the saved view named `view` shows what lies above its cut. A name no view has shows it.
    #[must_use]
    pub fn shows_above(&self, view: &str) -> bool {
        self.saved_view(view).is_none_or(|saved| saved.shows_above)
    }

    /// Sets whether the saved view named `view` shows what lies above its cut. Returns false if no
    /// view has that name.
    pub fn set_shows_above(&mut self, view: &str, shown: bool) -> bool {
        match self
            .views
            .iter_mut()
            .find(|held| held.name.eq_ignore_ascii_case(view))
        {
            Some(held) => {
                held.shows_above = shown;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Document, SavedView};
    use curva_kernel::Point;

    fn view(name: &str) -> SavedView {
        SavedView {
            shows_above: true,
            level: None,
            name: name.to_owned(),
            kind: "Top".to_owned(),
            target: Point::default(),
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            locked: false,
            sun: None,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
            depends_on: None,
        }
    }

    /// The switch is kept on the view: off for it alone, follows a rename, and an unknown name is refused.
    #[test]
    fn the_switch_is_kept_on_the_saved_view() {
        let mut doc = Document::default();
        doc.save_view(view("Ground plan"));
        doc.save_view(view("Roof plan"));
        assert!(doc.shows_above("Ground plan"));
        assert!(doc.set_shows_above("ground PLAN", false));
        assert!(!doc.shows_above("Ground plan"));
        assert!(doc.shows_above("Roof plan"), "another view keeps its own");
        assert!(doc.rename_view("Ground plan", "Level 1 plan"));
        assert!(!doc.shows_above("Level 1 plan"), "a rename keeps it");
        assert!(!doc.set_shows_above("No such view", false));
    }
}

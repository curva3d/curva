//! The one-click switch on a plan view that shows what lies above its cut (slabs, beams and roofs of
//! the storey above). It is on for every view, and is kept per view by name in the model, so it is
//! saved in the file and one undo step.

use crate::Document;

impl Document {
    /// Whether the plan view named `view` shows what lies above its cut. A view the switch has not
    /// touched shows it.
    #[must_use]
    pub fn shows_above(&self, view: &str) -> bool {
        !self
            .state
            .views_without_above
            .iter()
            .any(|held| held.eq_ignore_ascii_case(view))
    }

    /// Sets whether the plan view named `view` shows what lies above its cut, as one undo step. Does
    /// nothing when it already is so.
    pub fn set_shows_above(&mut self, view: &str, shown: bool) {
        if self.shows_above(view) == shown {
            return;
        }
        let before = self.state.clone();
        if shown {
            self.state
                .views_without_above
                .retain(|held| !held.eq_ignore_ascii_case(view));
        } else {
            self.state.views_without_above.push(view.to_owned());
        }
        self.record_change(before);
    }
}

#[cfg(test)]
mod tests {
    use crate::Document;

    /// The switch is on by default, turns off and on again per view, and each change is one undo step.
    #[test]
    fn the_switch_is_per_view_and_undoes_as_one_step() {
        let mut doc = Document::default();
        assert!(doc.shows_above("Ground plan"));
        doc.set_shows_above("Ground plan", false);
        assert!(!doc.shows_above("ground PLAN"), "names are not case sensitive");
        assert!(doc.shows_above("Roof plan"), "another view keeps its own");
        doc.set_shows_above("Ground plan", true);
        assert!(doc.shows_above("Ground plan"));
        // One undo brings back the state before the last change: off again.
        assert!(doc.undo());
        assert!(!doc.shows_above("Ground plan"));
    }
}

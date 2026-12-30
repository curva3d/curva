//! Undo: how a change becomes one step, what its name is, and how several steps are taken back at
//! once. These are the model's own steps; the commands' steps are named where they are recorded.

use super::undo_budget::weigh;
use super::*;

impl Document {
    /// `before` as an undo step, weighed against the state now. The styles and views are kept only
    /// when the step changed them (`None` otherwise).
    pub(crate) fn step(
        &self,
        before: State,
        styles: Option<Vec<style::ViewStyle>>,
        views: Option<Vec<SavedView>>,
        selection: BTreeSet<u64>,
    ) -> Step {
        Step {
            bytes: weigh(&before, &self.state),
            state: before,
            styles,
            views,
            selection,
            name: String::new(),
        }
    }

    /// The view styles as a step keeps them: only when they differ from the ones there are now.
    pub(crate) fn kept_styles(
        &self,
        styles: Vec<style::ViewStyle>,
    ) -> Option<Vec<style::ViewStyle>> {
        (self.styles != styles).then_some(styles)
    }

    /// The saved views as a step keeps them: only when they differ from the ones there are now.
    pub(crate) fn kept_views(&self, views: Vec<SavedView>) -> Option<Vec<SavedView>> {
        (self.views != views).then_some(views)
    }

    /// Puts back the styles and views a step kept, and returns what they replace, as the step that
    /// undoes or redoes this one keeps it: only where the step kept something, and only when it
    /// differs from what is put back.
    pub(crate) fn swap_view_kept(
        &mut self,
        styles: Option<Vec<style::ViewStyle>>,
        views: Option<Vec<SavedView>>,
    ) -> (Option<Vec<style::ViewStyle>>, Option<Vec<SavedView>>) {
        let now_styles = styles.and_then(|kept| {
            let now = std::mem::replace(&mut self.styles, kept);
            self.kept_styles(now)
        });
        let now_views = views.and_then(|kept| {
            let now = std::mem::replace(&mut self.views, kept);
            self.kept_views(now)
        });
        (now_styles, now_views)
    }

    /// Runs an edit of the model, its styles or its views as one undo step, if it changed any of
    /// them. Nothing is recorded while a command runs: the processor records the whole run. A
    /// nested edit must not be run inside another: the outer one records the whole change.
    pub(crate) fn styles_edit<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        if self.command_running {
            return edit(self);
        }
        let before = self.state.clone();
        let styles = self.styles.clone();
        let views = self.views.clone();
        let result = edit(self);
        if self.state != before || self.styles != styles || self.views != views {
            let styles = self.kept_styles(styles);
            let views = self.kept_views(views);
            self.record_before(before, styles, views);
        }
        result
    }

    /// Records `before`, with the styles and views kept there (`None` when unchanged), as one undo
    /// step.
    pub(crate) fn record_before(
        &mut self,
        before: State,
        styles: Option<Vec<style::ViewStyle>>,
        views: Option<Vec<SavedView>>,
    ) {
        self.touch();
        let earlier: std::collections::BTreeMap<u64, &Shape> =
            before.objects.iter().map(|o| (o.id, &o.shape)).collect();
        self.last_changed = self
            .state
            .objects
            .iter()
            .filter(|o| earlier.get(&o.id) != Some(&&o.shape))
            .map(|o| o.id)
            .collect();
        // Without the selection from before the change, undo selects what was selected that existed
        // before it: never an object the undo takes away.
        let existing: BTreeSet<u64> = earlier.keys().copied().collect();
        let selection: BTreeSet<u64> = self
            .selection
            .iter()
            .copied()
            .filter(|id| existing.contains(id))
            .collect();
        let step = self.step(before, styles, views, selection);
        self.undo.push(step);
        self.redo.clear();
        self.trim_undo();
    }

    /// Names the step just recorded after the command that made it, as the menu shows it.
    pub fn name_undo_step(&mut self, name: &str) {
        if let Some(step) = self.undo.last_mut() {
            name.clone_into(&mut step.name);
        }
    }

    /// The command behind the step undo would take back, if it has one.
    #[must_use]
    pub fn undo_name(&self) -> Option<&str> {
        self.undo
            .last()
            .map(|step| step.name.as_str())
            .filter(|name| !name.is_empty())
    }

    /// The command behind the change redo would repeat, if it has one.
    #[must_use]
    pub fn redo_name(&self) -> Option<&str> {
        self.redo
            .last()
            .map(|step| step.name.as_str())
            .filter(|name| !name.is_empty())
    }

    /// The commands behind the last steps, newest first: at most twenty.
    #[must_use]
    pub fn undo_names(&self) -> Vec<String> {
        self.undo
            .iter()
            .rev()
            .take(UNDO_LIST)
            .map(|step| step.name.clone())
            .collect()
    }

    /// Steps back `count` changes at once, and says how many there were to undo.
    pub fn undo_steps(&mut self, count: usize) -> usize {
        (0..count).take_while(|_| self.undo()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ViewStyle;

    fn styled(name: &str) -> ViewStyle {
        ViewStyle {
            name: name.to_owned(),
            ..ViewStyle::shaded()
        }
    }

    #[test]
    fn a_command_that_changes_only_a_view_style_is_one_undo_step() {
        let mut doc = Document::default();
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        doc.save_style(styled("Plan")).expect("saved");
        doc.squash_undo(mark, before);
        assert_eq!(doc.undo_mark() - mark, 1, "one step");
        assert!(doc.undo());
        assert!(
            !doc.styles().iter().any(|s| s.name == "Plan"),
            "the style comes back"
        );
        assert!(!doc.undo(), "and nothing else");
    }

    #[test]
    fn a_command_that_changes_objects_and_a_style_is_one_undo_step() {
        let mut doc = Document::default();
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.save_style(styled("Plan")).expect("saved");
        doc.squash_undo(mark, before);
        assert_eq!(doc.undo_mark() - mark, 1, "one step, not two");
        assert!(doc.undo());
        assert!(doc.state().objects.is_empty(), "the object goes back");
        assert!(
            !doc.styles().iter().any(|s| s.name == "Plan"),
            "and so does the style"
        );
        assert!(!doc.undo());
    }
    #[test]
    fn a_command_that_changes_only_objects_is_one_undo_step_without_a_style() {
        let mut doc = Document::default();
        let mark = doc.undo_mark();
        let before = doc.state().clone();
        doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let styles = doc.styles().to_vec();
        doc.squash_undo(mark, before);
        assert_eq!(doc.undo_mark() - mark, 1, "one step");
        assert!(doc.undo());
        assert!(doc.state().objects.is_empty(), "the object goes back");
        assert_eq!(doc.styles(), styles.as_slice(), "no style was touched");
        assert!(!doc.undo(), "and nothing else");
    }
}

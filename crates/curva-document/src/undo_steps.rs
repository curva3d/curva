//! Undo: how a change becomes one step, what its name is, and how several steps are taken back at
//! once. These are the model's own steps; the commands' steps are named where they are recorded.

use super::undo_budget::weigh;
use super::*;

impl Document {
    /// `before` as an undo step, weighed against the state now.
    pub(crate) fn step(
        &self,
        before: State,
        styles: Vec<style::ViewStyle>,
        selection: BTreeSet<u64>,
    ) -> Step {
        Step {
            bytes: weigh(&before, &self.state),
            state: before,
            styles,
            selection,
            name: String::new(),
        }
    }

    /// Runs an edit of the model's styles as one undo step with the model, if it changed either.
    pub(crate) fn styles_edit<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.state.clone();
        let styles = self.styles.clone();
        let result = edit(self);
        if self.state != before || self.styles != styles {
            self.record_before(before, styles);
        }
        result
    }

    /// Records `before`, with the styles that were there, as one undo step.
    pub(crate) fn record_before(&mut self, before: State, styles: Vec<style::ViewStyle>) {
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
        let step = self.step(before, styles, selection);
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

impl Document {
    /// Runs `edit` as one undo step: the edits it makes, however many objects and styles they touch
    /// and whichever edit functions they call, are recorded together, and one undo takes them all
    /// back. Nothing is recorded when nothing changed. Nested calls join the outer step.
    pub fn one_undo_step<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        if self.grouping {
            return edit(self);
        }
        let before = self.state.clone();
        let styles = self.styles.clone();
        self.grouping = true;
        let result = edit(self);
        self.grouping = false;
        if self.state != before || self.styles != styles {
            self.record_before(before, styles);
        }
        result
    }
}

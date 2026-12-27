//! Background work: a recipe whose work runs on its own thread, and its result put in once the
//! model has not changed since the copy it ran on.

#[allow(clippy::wildcard_imports)]
use super::*;

impl<R: Recipe> RecipeCommand<R> {
    /// Runs the recipe's background work on its own thread, against a copy of the model. The
    /// result is put in on the main thread only if the model has not changed since the copy; if
    /// it has, the result is dropped and the command says so.
    pub(super) fn finish_on_work(&mut self, doc: &Document, work: Background) -> Step {
        let snapshot = doc.snapshot();
        let copy = snapshot.clone();
        let values = self.values.clone();
        let (mode, plane, cursor) = (self.mode, self.plane, self.cursor);
        let set_aside = self.set_aside.clone().unwrap_or_default();
        let flipped = self.flipped.clone();
        let names = self.names.clone();
        let settings = self.settings.clone();
        let remembered = self.points_to_remember(doc);
        let chose = Arc::clone(&self.chose);
        let job = Job::start("job.recipe", Vec::new());
        let stop = job.clone();
        Step::Working(Working::spawn(job, move || {
            let on_copy = copy.document();
            let stopping = || stop.stopping();
            let result = work(
                &context_of::<R>(
                    &on_copy,
                    &values,
                    &settings,
                    mode,
                    plane,
                    cursor,
                    crate::recipe::Carried {
                        set_aside: &set_aside,
                        flipped: &flipped,
                        names: &names,
                    },
                ),
                &stopping,
            );
            Box::new(move |doc: &mut Document| {
                if !doc.unchanged_since(&snapshot) {
                    return Step::Dropped(Message::new("error.model_changed"));
                }
                match result {
                    Ok(made) => Self::conclude(doc, made, &remembered, &chose),
                    Err(message) => Step::Failed(message),
                }
            })
        }))
    }
}

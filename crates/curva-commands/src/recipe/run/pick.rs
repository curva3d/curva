//! Choosing an option of a recipe: a toggle flips, a pick asks for what fills it. Split out of
//! `run.rs` to keep that file under the size limit.

use super::offers::option_def;
use super::*;

impl<R: Recipe> RecipeCommand<R> {
    /// Asks for the pick that fills the option `name`.
    pub(super) fn ask_pick(&mut self, name: &'static str, prompt: &'static str) -> Step {
        self.picking = Some(name);
        self.pick_memory.clear();
        Step::Ask(Request {
            allow_empty: true,
            ..Request::new(prompt, Kind::MeshParts)
        })
    }

    pub(super) fn choose_option(&mut self, doc: &mut Document, name: &'static str) -> Step {
        match option_def::<R>(name).map(|o| o.kind) {
            Some(OptionKind::Pick { prompt, .. }) => self.ask_pick(name, prompt),
            Some(OptionKind::Aim { prompt }) => {
                self.picking = Some(name);
                Step::Ask(Request::new(prompt, Kind::Point))
            }
            Some(OptionKind::Toggle(_)) => {
                let now = self.context(doc, &self.values).toggle(name);
                doc.remember(&key(R::NAME, name), f64::from(u8::from(!now)));
                self.ask(doc)
            }
            Some(OptionKind::Flip(first, second)) => {
                let now = self.context(doc, &self.values).name(name);
                let next = if now == first { second } else { first };
                doc.remember_text(&key(R::NAME, name), next);
                self.ask(doc)
            }
            Some(OptionKind::ThisRun(_)) => {
                match self.flipped.iter().position(|f| *f == name) {
                    Some(at) => _ = self.flipped.remove(at),
                    None => self.flipped.push(name),
                }
                self.ask(doc)
            }
            Some(
                OptionKind::Number(_)
                | OptionKind::Area(_)
                | OptionKind::Whole { .. }
                | OptionKind::Distance { .. }
                | OptionKind::SignedDistance { .. }
                | OptionKind::Tolerance,
            ) => self.ask_number_option(doc, name),
            Some(OptionKind::Distances(_)) => self.ask_length(doc, name, false),
            Some(OptionKind::Name(_)) => self.ask_name_option(doc, name),
            Some(OptionKind::Mode) => {
                self.mode = Some(name);
                self.ask(doc)
            }
            Some(OptionKind::Finish) => {
                self.mode = Some(name);
                if let Err(message) = self.recipe.check(&self.context(doc, &self.values)) {
                    return Step::Failed(message);
                }
                self.finish(doc)
            }
            Some(OptionKind::Undo) => {
                self.values.pop();
                self.settings.pop();
                self.ask(doc)
            }
            Some(OptionKind::Act) => {
                let settings = self.snapshot(doc);
                self.values.push(Value::Word(name));
                self.settings.push(settings);
                self.ask(doc)
            }
            Some(OptionKind::Last) => match remembered_point(doc, &key(R::NAME, name)) {
                Some(point) => self.step(doc, Some(Answer::Point(point))),
                None => self.ask(doc),
            },
            Some(OptionKind::LastLine) => {
                if let Some(line) = remembered_line(doc, &key(R::NAME, name)) {
                    let settings = self.snapshot(doc);
                    for point in line {
                        self.values.push(Value::Point(point));
                        self.settings.push(settings.clone());
                    }
                }
                self.ask(doc)
            }
            None => crate::commands::unexpected_step(),
        }
    }
}

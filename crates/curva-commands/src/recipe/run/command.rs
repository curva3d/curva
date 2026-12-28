//! The `Command` every recipe runs as: how each answer moves it on, and its preview and cancel
//! behaviour. Moved here from `run.rs` unchanged (#1476).

use super::preview::shown_shapes;
#[allow(clippy::wildcard_imports)]
use super::*;
use std::ops::ControlFlow;

impl<R: Recipe> RecipeCommand<R> {
    /// The answer to a number or name typed for an option: a refused value keeps the option open.
    fn take_typed(
        &mut self,
        doc: &mut Document,
        name: &'static str,
        answer: Option<Answer>,
    ) -> Step {
        let option = R::OPTIONS.iter().find(|o| o.name == name);
        if option.is_some_and(|o| matches!(o.kind, OptionKind::Distances(_))) {
            let typed = match answer {
                Some(Answer::Number(value)) => Some(value),
                _ => None,
            };
            let step = self.take_length(doc, name, typed);
            // A refused value leaves the option being typed, so the next answer is still its value.
            if matches!(step, Step::Refused(_)) {
                self.typing_option = Some(name);
            }
            return step;
        }
        match answer {
            Some(Answer::Number(value)) => {
                let step = self.set_option(doc, name, value);
                if matches!(step, Step::Refused(_)) {
                    self.typing_option = Some(name);
                }
                step
            }
            Some(Answer::Path(typed)) => self.set_name(doc, name, &typed),
            _ => self.ask(doc),
        }
    }

    /// The answer to a pick that fills option `name`: the number the recipe gives it goes into
    /// the option, and the options come back. Nothing picked, or no value for it, asks again.
    /// The point an option that takes one was given: it is an answer, so Undo takes it back.
    /// Enter or anything else asks the step again, with nothing changed.
    fn take_aim(&mut self, doc: &mut Document, name: &'static str, answer: Option<Answer>) -> Step {
        let Some(Answer::Point(at)) = answer else {
            return self.ask(doc);
        };
        let settings = self.snapshot(doc);
        self.values.push(Value::Aim { option: name, at });
        self.settings.push(settings);
        self.ask(doc)
    }

    fn take_pick(
        &mut self,
        doc: &mut Document,
        name: &'static str,
        answer: Option<Answer>,
    ) -> Step {
        let Some(OptionKind::Pick { fills, prompt }) =
            R::OPTIONS.iter().find(|o| o.name == name).map(|o| o.kind)
        else {
            return crate::commands::unexpected_step();
        };
        let picked = match answer {
            Some(Answer::MeshParts(parts)) => parts.first().copied(),
            _ => None,
        };
        let Some(picked) = picked else {
            // Enter at the pick: back to the options, as Escape is.
            return self.ask(doc);
        };
        let value = self
            .recipe
            .value_of_pick(&self.context(doc, &self.values), name, picked);
        let Some(value) = value else {
            return self.ask_pick(name, prompt);
        };
        let options: Vec<&OptionDef> = fills
            .iter()
            .filter_map(|fill| R::OPTIONS.iter().find(|o| o.name == *fill))
            .collect();
        if options.len() != fills.len() || options.iter().any(|o| o.refuses(value).is_some()) {
            return self.ask_pick(name, prompt);
        }
        for option in options {
            let memory = self.context(doc, &self.values).memory_key(option);
            self.pick_memory
                .push((memory.clone(), doc.remembered(&memory)));
            doc.remember(&memory, value);
        }
        self.ask(doc)
    }
}

/// Puts back the values a pick kept, each as it was before the pick.
pub(super) fn undo_pick_memory(doc: &mut Document, memory: Vec<(String, Option<f64>)>) {
    for (key, was) in memory {
        match was {
            Some(value) => doc.remember(&key, value),
            None => doc.forget(&key),
        }
    }
}

/// The layer each derived object goes on: the made object's own, else the layer of its source.
pub(super) fn derived_layers(doc: &Document, made: &Made) -> Vec<Option<u64>> {
    let output_layer = made.output_layer;
    made.derived
        .iter()
        .map(|d| output_layer.or_else(|| doc.layer_of(d.from)))
        .collect()
}

/// Sets one setting for several objects in one step, each keeping its own default where it stores none.
pub(super) fn set_many(doc: &mut Document, ids: &[u64], key: &str, value: &serde_json::Value) {
    let default_of =
        |opo: &curva_document::opo::OpoObject| curva_architecture::settings::default_of(opo, key);
    doc.apply_many_value(ids, key, value, &default_of);
}

impl<R: Recipe> Command for RecipeCommand<R> {
    fn note_cursor(&mut self, cursor: Option<Point>) {
        self.cursor = cursor;
    }

    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if let Some(name) = self.picking.take() {
            if matches!(
                R::OPTIONS.iter().find(|o| o.name == name).map(|o| o.kind),
                Some(OptionKind::Aim { .. })
            ) {
                return self.take_aim(doc, name, answer);
            }
            return self.take_pick(doc, name, answer);
        }
        if let Some(name) = self.typing_option.take() {
            return self.take_typed(doc, name, answer);
        }
        let answer = self.snapped_to_wall(doc, answer);
        if let Some(step) = self.answered_early(doc, &answer) {
            return step;
        }
        let value = match self.value_of(doc, answer) {
            ControlFlow::Continue(value) => value,
            ControlFlow::Break(step) => return step,
        };
        if self.values.is_empty() {
            self.plane = Some(doc.work_plane());
        }
        let remembered = self
            .steps(doc)
            .get(self.values.len())
            .and_then(|s| s.remembered.map(|(name, _)| (name, s.remembered_is_length)));
        if let (Value::Number(n), Some((name, length))) = (&value, remembered) {
            keep_number(doc, &key(R::NAME, name), *n, length);
        }
        let settings = self.snapshot(doc);
        self.values.push(value);
        self.settings.push(settings);
        if let Err(reason) = self.recipe.accepts(&self.context(doc, &self.values)) {
            self.values.pop();
            self.settings.pop();
            self.refusal = Some(reason);
            return self.ask_again(doc);
        }
        if let Err(message) = self.recipe.check(&self.context(doc, &self.values)) {
            return Step::Failed(message);
        }
        if R::APPLIES_EACH_ANSWER && self.steps(doc).len() > self.values.len() {
            match self.recipe.make(&self.context(doc, &self.values)) {
                Ok(made) => {
                    self.applied |= !(made.add.is_empty()
                        && made.replace.is_empty()
                        && made.remove.is_empty()
                        && made.derived.is_empty());
                    Self::apply(doc, made);
                }
                Err(message) => return Step::Failed(message),
            }
        }
        if R::PLACES_AS_IT_GOES && self.steps(doc).len() > self.values.len() {
            doc.remove(&std::mem::take(&mut self.placed));
            match self.recipe.make(&self.context(doc, &self.values)) {
                Ok(made) => self.placed = Self::apply(doc, made),
                Err(message) => return Step::Failed(message),
            }
        }
        self.ask(doc)
    }

    fn escape_back(&mut self, doc: &mut Document) -> Option<Step> {
        self.picking.take()?;
        // Escape takes the pick back too: the values it kept go back as they were.
        undo_pick_memory(doc, std::mem::take(&mut self.pick_memory));
        Some(self.ask(doc))
    }

    fn keeps_on_cancel(&self) -> bool {
        !self.placed.is_empty() || self.applied
    }

    fn chose_selection(&self) -> bool {
        self.chose.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn selection_on_cancel(&self) -> Option<Vec<u64>> {
        self.set_aside.clone()
    }

    fn preview_replaces(&self, doc: &Document, live: &Live) -> Vec<u64> {
        self.preview_made(doc, live)
            .map(|made| made.replace.iter().map(|(id, _)| *id).collect())
            .unwrap_or_default()
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let Some(made) = self.preview_made(doc, live) else {
            return Vec::new();
        };
        let mut shown = made.guides.clone();
        for shape in &shown_shapes(&made, doc) {
            match shape {
                // Annotation previews as it will be drawn, with its style's arrows and text,
                // rather than as the bare lines between its points.
                Shape::Annotation(annotation) => shown.extend(
                    curva_document::shape::annotation_drawing(annotation, doc.state(), doc.space())
                        .lines,
                ),
                _ => shown.extend(shape.outlines()),
            }
        }
        shown
    }

    fn preview_bodies(&self, doc: &Document, live: &Live) -> Vec<curva_kernel::Body> {
        let Some(made) = self.preview_made(doc, live) else {
            return Vec::new();
        };
        shown_shapes(&made, doc)
            .iter()
            .filter_map(|shape| shape.body().cloned())
            .collect()
    }
}

impl<R: Recipe> RecipeCommand<R> {
    /// A click on a wall's path, where the step takes walls, answers at the nearest point on the path.
    pub(super) fn snapped_to_wall(&self, doc: &Document, answer: Option<Answer>) -> Option<Answer> {
        if let Some(Answer::Point(at)) = answer
            && let Some(step) = self.steps(doc).get(self.values.len())
            && step.kind == Kind::PickPart
            && step.walls
            && !matches!(crate::commands::curve_at(doc, at, ON_CURVE), Ok(Some(_)))
            && let Some(on) =
                crate::commands::wall_point_at(doc, at, crate::commands::WALL_PICK_REACH)
        {
            return Some(Answer::Point(on));
        }
        answer
    }
    pub(super) fn ask_name_option(&mut self, doc: &mut Document, name: &'static str) -> Step {
        self.typing_option = Some(name);
        let value = self.context(doc, &self.values).name(name);
        Step::Ask(Request {
            prompt: Message::with("prompt.option.name", vec![name.to_owned(), value]),
            allow_empty: true,
            ..Request::new("prompt.option.name", Kind::Path)
        })
    }
}

#[cfg(test)]
mod pick_memory_tests {
    use super::undo_pick_memory;
    use curva_document::Document;

    #[test]
    fn escape_puts_back_what_a_pick_replaced() {
        let mut doc = Document::default();
        doc.remember("Width", 900.0);
        let before = vec![
            ("Width".to_owned(), doc.remembered("Width")),
            ("Depth".to_owned(), doc.remembered("Depth")),
        ];
        doc.remember("Width", 1200.0);
        doc.remember("Depth", 300.0);
        undo_pick_memory(&mut doc, before);
        assert_eq!(doc.remembered("Width"), Some(900.0));
        assert_eq!(doc.remembered("Depth"), None);
    }
}

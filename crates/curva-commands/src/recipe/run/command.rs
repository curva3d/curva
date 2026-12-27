//! The `Command` every recipe runs as: how each answer moves it on, and its preview and cancel
//! behaviour. Moved here from `run.rs` unchanged (#1476).

use super::preview::shown_shapes;
#[allow(clippy::wildcard_imports)]
use super::*;
use std::ops::ControlFlow;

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
        if let Some(name) = self.typing_option.take() {
            let option = R::OPTIONS.iter().find(|o| o.name == name);
            if option.is_some_and(|o| matches!(o.kind, OptionKind::Distances(_))) {
                let typed = match answer {
                    Some(Answer::Number(value)) => Some(value),
                    _ => None,
                };
                return self.take_length(doc, name, typed);
            }
            return match answer {
                Some(Answer::Number(value)) => self.set_option(doc, name, value),
                Some(Answer::Path(typed)) => self.set_name(doc, name, &typed),
                _ => self.ask(doc),
            };
        }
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
        if let (Some(Value::Number(n)), Some((name, _))) = (
            Some(&value),
            self.steps(doc)
                .get(self.values.len())
                .and_then(|s| s.remembered),
        ) {
            doc.remember(&key(R::NAME, name), *n);
        }
        let settings = self.snapshot(doc);
        self.values.push(value);
        self.settings.push(settings);
        if !self.recipe.accepts(&self.context(doc, &self.values)) {
            self.values.pop();
            self.settings.pop();
            return self.ask(doc);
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

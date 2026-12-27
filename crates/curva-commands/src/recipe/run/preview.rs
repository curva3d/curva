//! The preview: what the answers so far and the pointer or typed number would make.

#[allow(clippy::wildcard_imports)]
use super::*;

/// What a preview shows of `made`: its shapes, with block instances opened into the shapes they
/// draw, placed, so a block being copied, moved or placed shows too (#507: instances showed
/// nothing, as their lines live in their definition).
pub(super) fn shown_shapes(made: &Made, doc: &Document) -> Vec<Shape> {
    let mut shown = Vec::new();
    for shape in made.shapes() {
        match shape {
            // A wall not built yet has no lines of its own in its definition, so its path shows.
            Shape::Opo(opo) if shape.as_instance().is_none() => {
                if let Some(path) = opo.inputs.get(curva_document::opo::PATH)
                    && let Ok(line) = curva_kernel::Curve::polyline(path.clone(), false)
                {
                    shown.push(Shape::Curve(line));
                }
            }
            Shape::Instance(_) | Shape::Opo(_) => shown.extend(
                (shape.as_instance().iter())
                    .flat_map(|instance| doc.instance_shapes(instance))
                    .map(|(shape, _)| shape),
            ),
            shape => shown.push(shape.clone()),
        }
    }
    shown
}

/// What a number step shows: a typed number, or else the pointer's distance from where the step
/// measures, as a click would give, or with nothing to measure yet the remembered size, as Enter
/// would give.
fn number_shown<R: Recipe>(step: &StepDef, doc: &Document, live: &Live) -> Option<Value> {
    live.number
        .or_else(|| {
            let cursor = live.cursor?;
            // Along a direction the size is signed, as a click gives it.
            Some(match step.along {
                Some((origin, direction)) => {
                    curva_kernel::dot(curva_kernel::sub(cursor, origin), direction)
                }
                None => curva_kernel::gap(cursor, step.from?),
            })
        })
        .filter(|size| size.abs() > f64::EPSILON)
        .or_else(|| {
            let (name, starting) = step.remembered?;
            Some(doc.remembered(&key(R::NAME, name)).unwrap_or(starting))
        })
        .map(Value::Number)
}

impl<R: Recipe> RecipeCommand<R> {
    /// What the answers so far and the pointer or typed number would make, kept while they and
    /// the options stay the same.
    pub(super) fn preview_made(&self, doc: &Document, live: &Live) -> Option<Made> {
        let steps = self.steps(doc);
        let mut values = self.values.clone();
        let mut held = None;
        if let Some(step) = steps.get(values.len()) {
            match (step.kind, step.sets, live.number) {
                // A number being typed for the option the step sets shows at once.
                (Kind::Point | Kind::PickPart, Some(name), Some(number)) => {
                    held = Some((name, number));
                    values.extend(live.cursor.map(Value::Point));
                }
                (Kind::Point | Kind::PickPart, _, _) => {
                    values.extend(live.cursor.map(Value::Point))
                }
                // A typed number, or else the pointer's distance from where the step measures,
                // as a click would give.
                (Kind::Number, _, _) => values.extend(number_shown::<R>(step, doc, live)),
                (Kind::PointOrNumber, _, _) => values.extend(
                    live.number
                        .map(Value::Number)
                        .or_else(|| live.cursor.map(Value::Point)),
                ),
                _ => {}
            }
        }
        let mut cx = self.context(doc, &values);
        cx.held = held;
        cx.previewing = true;
        cx.cursor = live.cursor;
        cx.answered = self.values.len();
        let options: Vec<f64> = R::OPTIONS
            .iter()
            .map(|o| match o.kind {
                OptionKind::Toggle(_) | OptionKind::ThisRun(_) => {
                    f64::from(u8::from(cx.toggle(o.name)))
                }
                _ => cx.number(o.name),
            })
            .collect();
        // A name option changed shows at once, as a number does.
        let names: Vec<String> = R::OPTIONS
            .iter()
            .filter(|o| matches!(o.kind, OptionKind::Name(_) | OptionKind::Flip(..)))
            .map(|o| cx.name(o.name))
            .collect();
        // While a number is typed the answers stay the same as the pointer moves, so it is kept too.
        let typed_at = live.number.and(live.cursor);
        let from = (values.clone(), self.mode, options, names, typed_at);
        if let Some((was, made)) = &*self.shown.borrow()
            && *was == from
        {
            return Some(made.clone());
        }
        let mut made = self.recipe.make(&cx).ok()?;
        // What is already in the model is not shown again.
        let placed = self.placed.len();
        let from_add = placed.min(made.add.len());
        made.add.drain(..from_add);
        made.derived
            .drain(..(placed - from_add).min(made.derived.len()));
        *self.shown.borrow_mut() = Some((from, made.clone()));
        Some(made)
    }
}

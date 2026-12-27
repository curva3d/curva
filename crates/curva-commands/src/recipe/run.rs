//! Running a recipe as a command: asking, options, the preview and the result.

#[allow(clippy::wildcard_imports)]
use super::*;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::Working;
use curva_document::progress::Job;

mod command;
mod pieces;
mod preview;

use pieces::{add_derived, group_runs, piece_looks, rehost};

/// A preview made, with the answers and mode it was made from.
type Shown = std::cell::RefCell<Option<(Preview, Made)>>;

/// What a preview was made from: the answers with the pointer or typed number standing in for the
/// step asked, the mode, the options' values (numbers, then names), and the pointer while a
/// number is typed.
type Preview = (
    Vec<Value>,
    Option<&'static str>,
    Vec<f64>,
    Vec<String>,
    Option<Point>,
);

/// Runs a [`Recipe`] as a [`Command`].
#[derive(Default)]
pub struct RecipeCommand<R: Recipe> {
    recipe: R,
    values: Vec<Value>,
    /// The settings each of `values` was given with, kept in step with it.
    settings: Vec<Settings>,
    mode: Option<&'static str>,
    /// Waiting for a number option's new value.
    typing_option: Option<&'static str>,
    /// Whether the number being typed is the second of a two-length option's.
    typing_second: bool,
    /// What the second is offered as: the first, when one was just typed.
    offered_second: Option<f64>,
    /// The last preview made and the answers it was made from, so the lines and the ghosted
    /// solids of one frame come from one `make`.
    shown: Shown,
    /// The construction plane when the first answer came.
    plane: Option<[Point; 2]>,
    /// What a recipe that places as it goes has put in the model so far.
    placed: Vec<u64>,
    /// Whether a recipe that applies each answer has changed the model yet.
    applied: bool,
    /// Where the pointer was when the latest answer was given, for [`Context::cursor`].
    cursor: Option<Point>,
    /// The selection made beforehand, once a step that it does not answer has set it aside.
    set_aside: Option<Vec<u64>>,
    /// Whether what was made set the selection, which then stays when the command ends. Shared
    /// with a background result, which sets it on the main thread too.
    chose: Arc<AtomicBool>,
    /// The options for this run only flipped so far ([`OptionKind::ThisRun`]).
    flipped: Vec<&'static str>,
}

impl<R: Recipe> RecipeCommand<R> {
    /// The settings as they stand now: the mode, and each option's value (toggles and numbers).
    fn snapshot(&self, doc: &Document) -> Settings {
        let cx = self.context(doc, &self.values);
        let options = R::OPTIONS
            .iter()
            .filter_map(|def| match def.kind {
                OptionKind::Toggle(_) | OptionKind::ThisRun(_) => {
                    let yes = cx.toggle(def.name);
                    Some((def.name, if yes { "Yes" } else { "No" }.to_owned()))
                }
                OptionKind::Number(_)
                | OptionKind::Whole { .. }
                | OptionKind::Distance { .. }
                | OptionKind::SignedDistance { .. }
                | OptionKind::Tolerance => Some((def.name, cx.number(def.name).to_string())),
                OptionKind::Distances(_) => {
                    let (first, second) = (cx.number(def.name), cx.second_number(def.name));
                    Some((def.name, format!("{first},{second}")))
                }
                OptionKind::Name(_) | OptionKind::Flip(..) => Some((def.name, cx.name(def.name))),
                _ => None,
            })
            .collect();
        Settings {
            mode: self.mode,
            options,
        }
    }

    fn context<'a>(&'a self, doc: &'a Document, values: &'a [Value]) -> Context<'a> {
        context_of::<R>(
            doc,
            values,
            &self.settings,
            self.mode,
            self.plane,
            self.cursor,
            self.set_aside.as_deref().unwrap_or_default(),
            &self.flipped,
        )
    }

    fn steps(&self, doc: &Document) -> Vec<StepDef> {
        self.recipe.steps(&self.context(doc, &self.values))
    }

    /// The options a step offers, and how each shows in the prompt.
    fn offered(&self, doc: &Document, step: &StepDef) -> (Vec<&'static str>, Vec<String>) {
        let cx = self.context(doc, &self.values);
        R::OPTIONS
            .iter()
            .filter(|o| {
                let listed = step.options.as_ref().map(|only| only.contains(&o.name));
                match o.kind {
                    // Only the step it belongs to offers it, and only once there is a point.
                    OptionKind::Last => {
                        listed == Some(true)
                            && remembered_point(doc, &key(R::NAME, o.name)).is_some()
                    }
                    OptionKind::LastLine => {
                        listed == Some(true)
                            && remembered_line(doc, &key(R::NAME, o.name)).is_some()
                    }
                    _ => listed != Some(false),
                }
            })
            .map(|o| {
                let label = match o.kind {
                    OptionKind::Toggle(_) | OptionKind::ThisRun(_) => {
                        format!(
                            "{}={}",
                            o.name,
                            if cx.toggle(o.name) { "Yes" } else { "No" }
                        )
                    }
                    OptionKind::Number(_)
                    | OptionKind::Whole { .. }
                    | OptionKind::Distance { .. }
                    | OptionKind::SignedDistance { .. }
                    | OptionKind::Tolerance => {
                        format!("{}={}", o.name, cx.number(o.name))
                    }
                    OptionKind::Distances(_) => {
                        let (first, second) = (cx.number(o.name), cx.second_number(o.name));
                        format!("{}={first},{second}", o.name)
                    }
                    OptionKind::Name(_) | OptionKind::Flip(..) => {
                        format!("{}={}", o.name, cx.name(o.name))
                    }
                    OptionKind::Mode
                    | OptionKind::Finish
                    | OptionKind::Undo
                    | OptionKind::Act
                    | OptionKind::Last
                    | OptionKind::LastLine => o.name.to_owned(),
                };
                (o.name, label)
            })
            .unzip()
    }

    /// What a selection made beforehand does at an objects step: at the first, it answers when it
    /// has enough of the right sort, as in Rhino, unless the step sets it aside; at a later one,
    /// what was chosen before must not count as chosen again. Returns what follows when it
    /// answered.
    fn take_selection(&mut self, doc: &mut Document, step: &StepDef) -> Option<Step> {
        if !self.values.is_empty() {
            doc.select(&[]);
            return None;
        }
        if step.aside {
            // A selection made beforehand is set aside, the first time the step is asked,
            // rather than taken as the answer: what is picked after that answers it. Then the
            // step is asked again, so it can speak of what was set aside, as SelBoundary's does.
            if self.set_aside.is_none() {
                self.set_aside = Some(doc.selection());
                doc.select(&[]);
                return Some(self.ask(doc));
            }
            return None;
        }
        // Edges picked with Ctrl+Shift stand in for curves, as Rhino lets a command take another
        // object's edge where it asks for curves.
        if step.only == Only::Curves
            && doc.selection().is_empty()
            && !doc.edge_selection().is_empty()
        {
            let lent = doc.lend_picked_edges();
            return Some(self.step(doc, Some(Answer::Objects(lent))));
        }
        if step.parts && doc.selection().is_empty() && doc.has_picked_parts() {
            let owners = doc.picked_part_owners();
            return Some(self.step(doc, Some(Answer::Objects(owners))));
        }
        let chosen = self.chosen(doc, step, doc.selection());
        if (step.least..=step.most).contains(&chosen.len()) {
            return Some(self.step(doc, Some(Answer::Objects(chosen))));
        }
        None
    }

    fn ask(&mut self, doc: &mut Document) -> Step {
        let steps = self.steps(doc);
        let Some(step) = steps.get(self.values.len()).cloned() else {
            return self.finish(doc);
        };
        if step.kind == Kind::Objects
            && let Some(answered) = self.take_selection(doc, &step)
        {
            return answered;
        }
        if let Some((option, words)) = step.choice {
            let shown = self.context(doc, &self.values).name(option);
            return Step::Ask(Request {
                prompt: Message::with(step.prompt, vec![shown]),
                allow_empty: true,
                options: words.to_vec(),
                ..Request::new(step.prompt, Kind::Choice)
            });
        }
        let (options, option_labels) = self.offered(doc, &step);
        // The points given so far, ending at the one this step measures from, so the drawing can
        // snap to its own points (a polyline closing on its start) as in Rhino.
        let preview = step.from.map_or_else(Vec::new, |from| {
            let mut points: Vec<Point> = self.values.iter().filter_map(Value::point).collect();
            if points.last() != Some(&from) {
                points.push(from);
            }
            points
        });
        // A step whose typed number sets an option takes numbers as well as positions.
        let kind = if step.sets.is_some() && step.kind == Kind::Point {
            Kind::PointOrNumber
        } else {
            step.kind
        };
        Step::Ask(Request {
            prompt: Self::prompt_of(doc, &step),
            allow_empty: step.optional,
            options,
            option_labels,
            preview,
            from: step.from,
            along: step.along,
            corner: step.corner,
            panel: step.panel,
            faces_only: step.faces_only,
            typed_words: step.words,
            members: step.members,
            hidden_only: step.only == Only::Hidden,
            in_box: step.in_box,
            ..Request::new(step.prompt, kind)
        })
    }

    /// What `step` asks; a remembered number shows its last value (or its starting one).
    fn prompt_of(doc: &Document, step: &StepDef) -> Message {
        match step.remembered {
            Some((name, starting)) => Message::with(
                step.prompt,
                vec![
                    doc.remembered(&key(R::NAME, name))
                        .unwrap_or(starting)
                        .to_string(),
                ],
            ),
            None => Message::new(step.prompt),
        }
    }

    /// The objects among `ids` that `step` takes.
    fn chosen(&self, doc: &Document, step: &StepDef, ids: Vec<u64>) -> Vec<u64> {
        let earlier: Vec<u64> = if step.apart {
            self.values
                .iter()
                .filter_map(|v| match v {
                    Value::Objects(ids) => Some(ids.clone()),
                    _ => None,
                })
                .flatten()
                .collect()
        } else {
            Vec::new()
        };
        ids.into_iter()
            .filter(|id| !earlier.contains(id))
            .filter(|id| {
                doc.state().objects.iter().any(|o| {
                    o.id == *id
                        && match step.only {
                            Only::Any => true,
                            Only::Curves => o.curve().is_some(),
                            Only::CurvesOrWalls => o.curve().is_some() || pieces::is_wall(o),
                            Only::Bodies => o.shape.body().is_some(),
                            Only::Measurable => {
                                o.shape.body().is_some() || o.shape.mesh().is_some()
                            }
                            Only::Meshable => {
                                o.shape.body().is_some()
                                    || matches!(o.shape, curva_document::Shape::SubD(_))
                            }
                            Only::Grouped => o.group.is_some(),
                            Only::Hidden => doc.can_show(o),
                            Only::ClosedCurves => {
                                o.curve().is_some_and(|c| c.is_closed().unwrap_or(false))
                                    && !doc.state().clipping_planes.iter().any(|c| c.frame == o.id)
                            }
                            Only::Walls => matches!(
                                &o.shape,
                                curva_document::Shape::Opo(x)
                                    if x.opo_type == curva_architecture::walls::WALL_TYPE
                            ),
                        }
                })
            })
            .collect()
    }

    /// Asks for the first length of a two-length option, or the second.
    fn ask_length(&mut self, doc: &Document, name: &'static str, second: bool) -> Step {
        self.typing_option = Some(name);
        self.typing_second = second;
        let cx = self.context(doc, &self.values);
        let (prompt, value) = if second {
            let held = cx.second_number(name);
            ("prompt.option.second", self.offered_second.unwrap_or(held))
        } else {
            ("prompt.option.first", cx.number(name))
        };
        Step::Ask(Request {
            prompt: Message::with(prompt, vec![name.to_owned(), value.to_string()]),
            allow_empty: true,
            ..Request::new(prompt, Kind::Number)
        })
    }

    /// Takes the answer to [`Self::ask_length`]: a length, or nothing to leave it as it is. The
    /// second is asked after the first.
    fn take_length(&mut self, doc: &mut Document, name: &'static str, typed: Option<f64>) -> Step {
        let second = std::mem::take(&mut self.typing_second);
        // The second is offered as the first just typed, and Enter takes it, as in Rhino (#895).
        let offered = std::mem::take(&mut self.offered_second);
        let typed = typed.or(offered);
        if let Some(value) = typed {
            let Some(option) = R::OPTIONS.iter().find(|o| o.name == name) else {
                return crate::commands::unexpected_step();
            };
            if let Some(message) = option.refuses(value) {
                return Step::Failed(message);
            }
            let memory = self.context(doc, &self.values).memory_key(option);
            let memory = if second { second_key(&memory) } else { memory };
            doc.remember(&memory, value);
        }
        if second {
            self.ask(doc)
        } else {
            self.offered_second = typed;
            self.ask_length(doc, name, true)
        }
    }

    /// Takes a typed value for the option `name`, unless the option refuses it.
    fn set_option(&mut self, doc: &mut Document, name: &'static str, value: f64) -> Step {
        let Some(option) = R::OPTIONS.iter().find(|o| o.name == name) else {
            return crate::commands::unexpected_step();
        };
        if let Some(message) = option.refuses(value) {
            return Step::Failed(message);
        }
        // The recipe's own refusal asks the number again, with its reason, and keeps the command.
        let cx = self.context(doc, &self.values);
        if let Some(refusal) = self.recipe.refusal(&cx, name, value) {
            return self.ask_again(name, refusal);
        }
        let memory = self.context(doc, &self.values).memory_key(option);
        let kept = if matches!(
            option.kind,
            OptionKind::Distance {
                millimetres: true,
                ..
            }
        ) {
            value * doc.state().unit.millimetres()
        } else {
            value
        };
        doc.remember(&memory, kept);
        // One number for a two-length option is both.
        if matches!(option.kind, OptionKind::Distances(_)) {
            doc.remember(&second_key(&memory), value);
        }
        self.ask(doc)
    }

    /// Sets a name option to what was typed: one of the recipe's choices, written as it gives
    /// it, or asked again when it is none of them.
    fn set_name(&mut self, doc: &mut Document, name: &'static str, typed: &str) -> Step {
        let typed = typed.trim();
        if typed.is_empty() {
            return self.ask(doc);
        }
        let choices = self.recipe.choices(&self.context(doc, &self.values), name);
        let taken = |list: &[String]| list.join(", ");
        let listed = choices.as_deref().map(taken).unwrap_or_default();
        let chosen = match choices {
            None => Some(typed.to_owned()),
            Some(list) => list.into_iter().find(|c| c.eq_ignore_ascii_case(typed)),
        };
        let Some(chosen) = chosen else {
            self.typing_option = Some(name);
            return Step::Ask(Request {
                // What it takes goes along, for `Name=Value` to say (#889).
                prompt: Message::with("prompt.option.no_such_name", vec![typed.to_owned(), listed]),
                allow_empty: true,
                ..Request::new("prompt.option.no_such_name", Kind::Path)
            });
        };
        doc.remember_text(&key(R::NAME, name), &chosen);
        self.ask(doc)
    }

    fn finish(&mut self, doc: &mut Document) -> Step {
        doc.remove(&std::mem::take(&mut self.placed));
        if let Some(work) = self.recipe.background(&self.context(doc, &self.values)) {
            return self.finish_on_work(doc, work);
        }
        let remembered = self.points_to_remember(doc);
        match self.recipe.make(&self.context(doc, &self.values)) {
            Ok(made) => Self::conclude(doc, made, &remembered, &self.chose),
            Err(message) => Step::Failed(message),
        }
    }

    /// Runs the recipe's background work on its own thread, against a copy of the model. The
    /// result is put in on the main thread only if the model has not changed since the copy; if
    /// it has, the result is dropped and the command says so.
    fn finish_on_work(&mut self, doc: &Document, work: Background) -> Step {
        let snapshot = doc.snapshot();
        let copy = snapshot.clone();
        let values = self.values.clone();
        let (mode, plane, cursor) = (self.mode, self.plane, self.cursor);
        let set_aside = self.set_aside.clone().unwrap_or_default();
        let flipped = self.flipped.clone();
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
                    &on_copy, &values, &settings, mode, plane, cursor, &set_aside, &flipped,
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

    /// Puts what was made into the model and remembers the answers' points; the step it ends in.
    fn conclude(
        doc: &mut Document,
        made: Made,
        remembered: &[(String, Point)],
        chose: &AtomicBool,
    ) -> Step {
        let message = made.message.clone();
        let view = made.view.clone();
        chose.store(
            made.edits
                .iter()
                .any(|edit| matches!(edit, Edit::Select(_) | Edit::SelectPieces)),
            Ordering::Relaxed,
        );
        for (name, point) in remembered {
            remember_point(doc, name, *point);
        }
        Self::apply(doc, made);
        match view {
            Some(view) => Step::View(view),
            None => Step::Done(message),
        }
    }

    /// The points to remember once a run finishes: the answer to each step that offers a
    /// [`OptionKind::Last`] option, and the points of each step and the next that offer a
    /// [`OptionKind::LastLine`] option, for the option to give in a later run. Only a run that
    /// finishes does this, so a cancelled one leaves the last point as it was, as in Rhino.
    fn points_to_remember(&self, doc: &Document) -> Vec<(String, Point)> {
        let mut out = Vec::new();
        let steps = self.steps(doc);
        for (step, value) in steps.iter().zip(&self.values) {
            let Value::Point(point) = value else {
                continue;
            };
            for name in step.options.iter().flatten() {
                if R::OPTIONS
                    .iter()
                    .any(|o| o.name == *name && o.kind == OptionKind::Last)
                {
                    out.push((key(R::NAME, name), *point));
                }
            }
        }
        for (index, step) in steps.iter().enumerate() {
            let (Some(Value::Point(first)), Some(Value::Point(second))) =
                (self.values.get(index), self.values.get(index + 1))
            else {
                continue;
            };
            for name in step.options.iter().flatten() {
                if R::OPTIONS
                    .iter()
                    .any(|o| o.name == *name && o.kind == OptionKind::LastLine)
                {
                    let memory = key(R::NAME, name);
                    out.push((memory.clone(), *first));
                    out.push((second_key(&memory), *second));
                }
            }
        }
        out
    }

    /// Puts what was made into the model, and returns the ids of the objects added.
    fn apply(doc: &mut Document, made: Made) -> Vec<u64> {
        let mut added = Vec::new();
        // Layers are looked up first, as a source may be among the objects taken away.
        let layers: Vec<Option<u64>> = made
            .derived
            .iter()
            .map(|d| made.output_layer.or_else(|| doc.layer_of(d.from)))
            .collect();
        let looks = piece_looks(doc, &made);
        let changed: Vec<u64> = made.replace.iter().map(|(id, _)| *id).collect();
        for id in &made.remove {
            doc.remove(&[*id]);
        }
        for (id, shape) in made.replace {
            doc.replace_shape(id, shape);
        }
        for shape in made.add {
            added.push(doc.add_shape(shape));
        }
        added.extend(add_derived(doc, made.derived, layers, looks));
        if let (Some((how, first, second)), [result]) = (made.live, added.as_slice()) {
            doc.make_live(*result, how, first, second);
        }
        for edit in made.edits {
            match edit {
                Edit::Lock(ids) => {
                    doc.lock(&ids);
                }
                Edit::UnlockAll => {
                    doc.unlock_all();
                }
                edit @ (Edit::UserText(_) | Edit::SetNumbers(_)) => apply_table(doc, &added, edit),
                Edit::WallPath(wall, path) => {
                    doc.edit_opo(wall, |o| {
                        o.inputs.insert(curva_document::opo::PATH.to_owned(), path);
                    });
                }
                Edit::UserTextLink(links) => {
                    for (index, key, target) in links {
                        if let (Some(&id), Some(&to)) = (added.get(index), added.get(target)) {
                            doc.add_user_text(id, &[(key, to.to_string())]);
                        }
                    }
                }
                Edit::Rehost(moves) => rehost(doc, moves, &added),
                Edit::Follow(pairs) => {
                    let remap: Vec<(u64, Vec<u64>)> = pairs
                        .into_iter()
                        .map(|(old, targets)| {
                            let became = targets
                                .into_iter()
                                .filter_map(|t| match t {
                                    Target::Kept(id) => Some(id),
                                    Target::Added(i) => added.get(i).copied(),
                                })
                                .collect();
                            (old, became)
                        })
                        .collect();
                    curva_architecture::followers::remap_walls(doc, &remap);
                }
                Edit::LayerNew(path) => {
                    let layer = doc.layer_at_path(&path);
                    doc.move_to_layer(&added, layer);
                }
                Edit::UserTextNew(key, value) => doc.set_user_text(&added, &key, &value),
                Edit::NameNew(name) => {
                    for &id in &added {
                        doc.set_object_name(id, &name);
                    }
                }
                Edit::GroupNew(counts) => group_runs(doc, &added, &counts),
                Edit::Group(ids) => {
                    doc.group(&ids);
                }
                Edit::Ungroup(ids) => {
                    doc.ungroup(&ids);
                }
                Edit::NameGroups(ids, name) => {
                    doc.name_groups(&ids, &name);
                }
                Edit::AddToGroup(ids, name) => {
                    doc.add_to_group(&ids, &name);
                }
                Edit::LeaveGroups(ids) => {
                    doc.remove_from_groups(&ids);
                }
                Edit::CopyOutOfGroups(ids) => {
                    let copies = doc.copy_out_of_groups(&ids);
                    doc.select(&copies);
                }
                Edit::Select(ids) => doc.select(&ids),
                Edit::SelectPieces => doc.select(&[changed.as_slice(), &added].concat()),
                Edit::Show(ids) => doc.show(&ids),
                Edit::SectionStyle(ids, style) => doc.set_section_style(&ids, style),
                Edit::LayerSectionStyle(layers, style) => {
                    for layer in layers {
                        doc.set_layer_section_style(layer, style.clone());
                    }
                }
                Edit::Purge(what) => {
                    doc.purge_with(what);
                }
            }
        }
        added
    }

    /// Answers taken before the step's own: a number that sets an option, a pick that missed, and a word at a choice step.
    fn answered_early(&mut self, doc: &mut Document, answer: &Option<Answer>) -> Option<Step> {
        if let Some(Answer::Number(value)) = *answer
            && let Some(name) = self
                .steps(doc)
                .get(self.values.len())
                .and_then(|step| step.sets)
        {
            return Some(self.set_option(doc, name, value));
        }
        // A pick must land on a curve, or on a wall's path where the step takes walls; a click on
        // nothing asks again.
        if let Some(Answer::Point(at)) = *answer
            && let Some(step) = self.steps(doc).get(self.values.len()).cloned()
            && step.kind == Kind::PickPart
            && !matches!(crate::commands::curve_at(doc, at, ON_CURVE), Ok(Some(_)))
            && !(step.walls && pieces::on_a_wall(doc, at))
        {
            return Some(self.ask(doc));
        }
        // A word picked at a choice step sets its name option and answers the step.
        if let Some(Answer::Option(word)) = answer
            && let Some((option, words)) = self
                .steps(doc)
                .get(self.values.len())
                .and_then(|step| step.choice)
            && words.contains(word)
        {
            doc.remember_text(&key(R::NAME, option), word);
            return Some(self.step(doc, Some(Answer::Empty)));
        }
        None
    }

    /// What an answer gives the step it answers, or what to do instead: ask again, take an
    /// option, or stop at an answer the step does not take.
    fn value_of(&mut self, doc: &mut Document, answer: Option<Answer>) -> ControlFlow<Step, Value> {
        let step = self.steps(doc).get(self.values.len()).cloned();
        ControlFlow::Continue(match answer {
            None => return ControlFlow::Break(self.ask(doc)),
            Some(Answer::Option(name)) => return ControlFlow::Break(self.choose_option(doc, name)),
            Some(Answer::Point(p)) => Value::Point(p),
            Some(Answer::Number(n)) => Value::Number(n),
            // A box dragged where a point step takes one answers it with what the box took.
            Some(Answer::Objects(ids)) if step.as_ref().is_some_and(|s| s.in_box.is_some()) => {
                Value::Objects(ids)
            }
            Some(Answer::Objects(ids)) => {
                let Some(step) = step.filter(|s| s.kind == Kind::Objects) else {
                    return ControlFlow::Break(crate::commands::unexpected_step());
                };
                let chosen = self.chosen(doc, &step, ids);
                if !(step.least..=step.most).contains(&chosen.len()) {
                    return ControlFlow::Break(self.ask(doc));
                }
                Value::Objects(chosen)
            }
            // Picking nothing asks again.
            Some(Answer::Edges(picked) | Answer::Faces(picked)) if picked.is_empty() => {
                return ControlFlow::Break(self.ask(doc));
            }
            Some(Answer::MeshParts(picked)) if picked.is_empty() => {
                return ControlFlow::Break(self.ask(doc));
            }
            Some(Answer::MeshParts(picked)) => Value::MeshParts(picked),
            Some(Answer::Edges(picked)) => Value::Edges(picked),
            Some(Answer::Faces(picked)) => Value::Faces(picked),
            Some(Answer::Empty) => match step.and_then(|s| s.remembered) {
                Some((name, starting)) => {
                    Value::Number(doc.remembered(&key(R::NAME, name)).unwrap_or(starting))
                }
                None => Value::Empty,
            },
            Some(Answer::Path(typed)) if step.is_some_and(|s| s.kind == Kind::Path || s.words) => {
                Value::Text(typed)
            }
            Some(_) => return ControlFlow::Break(crate::commands::unexpected_step()),
        })
    }

    /// Asks for a number to set the option to.
    fn ask_number_option(&mut self, doc: &mut Document, name: &'static str) -> Step {
        self.typing_option = Some(name);
        let value = self.context(doc, &self.values).number(name);
        Step::Ask(Request {
            prompt: Message::with(
                "prompt.option.number",
                vec![
                    name.to_owned(),
                    format!("{value}{}", pieces::value_suffix::<R>(doc, name)),
                ],
            ),
            allow_empty: true,
            ..Request::new("prompt.option.number", Kind::Number)
        })
    }

    /// Asks for a name to set the option to.
    fn ask_name_option(&mut self, doc: &mut Document, name: &'static str) -> Step {
        self.typing_option = Some(name);
        let value = self.context(doc, &self.values).name(name);
        Step::Ask(Request {
            prompt: Message::with("prompt.option.name", vec![name.to_owned(), value]),
            allow_empty: true,
            ..Request::new("prompt.option.name", Kind::Path)
        })
    }

    fn choose_option(&mut self, doc: &mut Document, name: &'static str) -> Step {
        match R::OPTIONS.iter().find(|o| o.name == name).map(|o| o.kind) {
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

/// Applies a table's edit: the marks of the objects just made, or the numbers of existing ones.
fn apply_table(doc: &mut Document, added: &[u64], edit: Edit) {
    match edit {
        Edit::UserText(tags) => set_marks(doc, added, tags),
        Edit::SetNumbers(numbers) => set_numbers(doc, numbers),
        _ => {}
    }
}

/// Writes a table's marks onto the objects just made, each by its place in `added`.
fn set_marks(doc: &mut Document, added: &[u64], tags: Vec<(usize, Vec<(String, String)>)>) {
    for (index, pairs) in tags {
        if let Some(&id) = added.get(index) {
            for (key, value) in &pairs {
                doc.set_user_text(&[id], key, value);
            }
        }
    }
}

/// Sets the numbers of existing objects, each by its id.
fn set_numbers(doc: &mut Document, numbers: Vec<(u64, String)>) {
    for (id, number) in numbers {
        doc.set_user_text(&[id], curva_document::schedule::NUMBER_KEY, &number);
    }
}

/// Puts runs of `added` in new groups, these many in each.
fn group_runs(doc: &mut Document, added: &[u64], counts: &[usize]) {
    let mut rest = added;
    for &count in counts {
        let (group, after) = rest.split_at(count.min(rest.len()));
        // Rhino leaves one object on its own out of any group.
        if group.len() > 1 {
            doc.group(group);
        }
        rest = after;
    }
}

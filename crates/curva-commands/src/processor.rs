//! Runs commands: turns typed text and clicks into answers, and makes each command one undo step.

use crate::commands::{CommandDef, autofilled, completions, resolve};
use crate::{
    Answer, Command, Kind, Live, Lock, Message, Request, Step, Translations, ViewRequest, Working,
};
use curva_document::units::parse_length;
use curva_document::{Document, State};
use curva_kernel::{Curve, Point};

mod distance;
mod enter;
mod history;
mod named_value;
mod parse;
mod pointer;
mod submit;
use enter::let_go_of_picks;
pub use history::HistoryLine;
use parse::{TypedLock, parse_lock, parse_point};

struct Active {
    def: &'static CommandDef,
    command: Box<dyn Command>,
    request: Option<Request>,
    before: State,
    /// The selection when the command began, which an undo of it brings back.
    selection_before: Vec<u64>,
    /// The objects picked as answers while it ran, which it lets go of when it ends.
    picked: Vec<u64>,
    /// The selection just after the last of them was given: if the command leaves another, it
    /// chose that selection itself (as SelColor does, #758), and it stays as it is.
    selection_at_pick: Vec<u64>,
    /// Started with a dash, such as `-Open`: file locations are typed, not picked in a dialog.
    typed: bool,
}

/// The command line's engine.
pub struct Processor {
    active: Option<Active>,
    last: Option<&'static CommandDef>,
    last_point: Option<Point>,
    /// A distance or angle typed for the next point, until it is placed.
    lock: Lock,
    /// A distance or angle being typed in the command line for the current point, held before
    /// Enter as it will be after (#510); and a number being typed for a size.
    pending: Lock,
    pending_number: Option<f64>,
    /// Whether a click just used what was being typed, so the interface clears it.
    typed_used: bool,
    log: Vec<String>,
    /// The past as the command line shows it.
    history: history::History,
    /// Which lines of the log are errors, by index, so the interface can show them as errors.
    error_lines: Vec<usize>,
    text: Translations,
    view_requests: std::collections::VecDeque<ViewRequest>,
    /// Whether the interface shows file dialogs; off for scripts and agents.
    dialogs: bool,
    /// The running command's long work on its own thread, while it lasts (#480).
    working: Option<Working>,
    /// Solids read quickly being healed in the background, as they come (#476).
    repairing: Vec<crate::repairing::Repairing>,
}

impl Default for Processor {
    fn default() -> Self {
        // Walls, doors and other OPO objects are built by curva-architecture (#988), for every
        // document from the first command processor on: the app, the MCP server and tests alike.
        curva_document::opo::set_builder(curva_architecture::builder::rebuild);
        Self {
            active: None,
            last: None,
            last_point: None,
            lock: Lock::default(),
            pending: Lock::default(),
            pending_number: None,
            typed_used: false,
            log: Vec::new(),
            error_lines: Vec::new(),
            history: history::History::default(),
            text: Translations::english(),
            view_requests: std::collections::VecDeque::new(),
            dialogs: false,
            working: None,
            repairing: Vec::new(),
        }
    }
}

impl Processor {
    /// What the running command is asking, ready to show.
    #[must_use]
    pub fn prompt(&self) -> Option<String> {
        let request = self.request()?;
        let mut shown = self.text.render(&request.prompt);
        if !request.option_labels.is_empty() {
            shown = format!("{shown} ( {} )", request.option_labels.join("  "));
        } else if !request.options.is_empty() {
            shown = format!("{shown} ({})", request.options.join(", "));
        }
        Some(shown)
    }

    /// The running command's question alone, without its options, for a prompt that shows the
    /// options as buttons.
    #[must_use]
    pub fn question(&self) -> Option<String> {
        Some(self.text.render(&self.request()?.prompt))
    }

    /// The options the current question offers: each one's name, to answer with, and how it shows
    /// ("Diameter=No").
    #[must_use]
    pub fn options(&self) -> Vec<(&'static str, String)> {
        let Some(request) = self.request() else {
            return Vec::new();
        };
        request
            .options
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let label = request
                    .option_labels
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| (*name).to_owned());
                (*name, label)
            })
            .collect()
    }

    fn request(&self) -> Option<&Request> {
        self.active.as_ref()?.request.as_ref()
    }

    /// The running command's current question.
    #[must_use]
    pub fn current_request(&self) -> Option<&Request> {
        self.request()
    }

    /// Whether a command is running.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.active.is_some()
    }

    /// Whether the running command offers to take back its last point (its Undo option), so that
    /// Ctrl+Z can answer it rather than end the command.
    #[must_use]
    pub fn offers_undo(&self) -> bool {
        self.active
            .as_ref()
            .and_then(|active| active.request.as_ref())
            .is_some_and(|request| request.options.contains(&"Undo"))
    }

    /// The name of the command running, if any.
    #[must_use]
    pub fn running(&self) -> Option<&'static str> {
        self.active.as_ref().map(|active| active.def.name)
    }

    /// Whether the running command is asking whether to overwrite a file another window or program
    /// changed. A script or agent cannot answer that, so it is refused rather than asked.
    #[must_use]
    pub fn waiting_on_overwrite_question(&self) -> bool {
        self.request()
            .is_some_and(|request| request.prompt.key == "prompt.save.changed")
    }

    /// Messages so far, oldest first.
    #[must_use]
    pub fn log(&self) -> &[String] {
        &self.log
    }

    /// The curves the running command would make or move, for the viewport to draw.
    #[must_use]
    pub fn preview(&self, doc: &Document, cursor: Option<Point>, typed: &str) -> Vec<Curve> {
        let live = self.live(doc, cursor, typed);
        self.active
            .as_ref()
            .map_or_else(Vec::new, |active| active.command.preview(doc, &live))
    }

    /// The surfaces and solids the running command would make or change, for the viewport to show
    /// ghosted.
    #[must_use]
    pub fn preview_bodies(
        &self,
        doc: &Document,
        cursor: Option<Point>,
        typed: &str,
    ) -> Vec<curva_kernel::Body> {
        let live = self.live(doc, cursor, typed);
        self.active
            .as_ref()
            .map_or_else(Vec::new, |active| active.command.preview_bodies(doc, &live))
    }

    /// The objects the running command's preview changes in place, which the viewport hides
    /// while the changed ones show, as FilletEdge's rounded solid replaces the original.
    #[must_use]
    pub fn preview_replaces(&self, doc: &Document, cursor: Option<Point>, typed: &str) -> Vec<u64> {
        let live = self.live(doc, cursor, typed);
        self.active.as_ref().map_or_else(Vec::new, |active| {
            active.command.preview_replaces(doc, &live)
        })
    }

    /// What a preview follows: the pointer, with any typed distance or angle held, and the typed
    /// number, or the size along the step's direction at the pointer.
    fn live(&self, doc: &Document, cursor: Option<Point>, typed: &str) -> Live {
        let cursor = cursor.map(|at| self.constrained(doc, at));
        let typed_number = parse_length(typed, doc.state().unit);
        // A size measured along a direction follows the pointer until a number is typed.
        let along = cursor.and_then(|at| self.request()?.along_value(at));
        Live {
            cursor,
            number: typed_number.or(along),
        }
    }

    /// The distance or angle held for the next point: entered, or being typed (#510).
    #[must_use]
    pub fn lock(&self) -> Lock {
        Lock {
            distance: self.pending.distance.or(self.lock.distance),
            angle: self.pending.angle.or(self.lock.angle),
        }
    }

    /// What is typed in the command line now, called each frame by the interface: a distance or
    /// angle for a point measured from a base, or a number for a size, holds the preview at once
    /// and a click uses it, as long as it stays typed (#510, the owner's rule for every command).
    pub fn set_typed(&mut self, doc: &Document, typed: &str) {
        self.pending = Lock::default();
        self.pending_number = None;
        let Some(request) = self.request() else {
            return;
        };
        let unit = doc.state().unit;
        match request.kind {
            Kind::Point if request.base().is_some() => {
                self.pending = match parse_lock(typed, unit) {
                    Some(TypedLock::Distance(d)) => Lock {
                        distance: Some(d),
                        angle: None,
                    },
                    Some(TypedLock::Angle(a)) => Lock {
                        distance: None,
                        angle: Some(a),
                    },
                    Some(TypedLock::Both(d, a)) => Lock {
                        distance: Some(d),
                        angle: Some(a),
                    },
                    None => Lock::default(),
                };
            }
            Kind::Number | Kind::PointOrNumber => self.pending_number = parse_length(typed, unit),
            _ => {}
        }
    }

    /// Whether a click just used what was being typed; asking clears it, so the interface clears
    /// the command line once.
    pub fn take_typed_used(&mut self) -> bool {
        std::mem::take(&mut self.typed_used)
    }

    /// Where the pointer at `cursor` lands for the current step, with any typed distance or angle
    /// held (Rhino's typed constraints).
    #[must_use]
    pub fn constrained(&self, doc: &Document, cursor: Point) -> Point {
        match self.request().and_then(Request::base) {
            Some(base) if self.lock().is_set() && self.takes_point() => {
                self.lock().apply(base, cursor, doc.work_plane())
            }
            _ => cursor,
        }
    }

    /// What the current step measures at the pointer, for the tag beside it: a size along its
    /// direction, or the distance from its base point.
    #[must_use]
    pub fn measure(&self, doc: &Document, cursor: Point) -> Option<f64> {
        let request = self.request()?;
        if let Some(value) = request.along_value(cursor) {
            return Some(value);
        }
        let takes_distance = self.takes_point() || request.kind == Kind::Number;
        let base = request.base().filter(|_| takes_distance)?;
        let at = self.constrained(doc, cursor);
        Some(curva_kernel::gap(at, base))
    }

    /// For a step picking a rectangle's far corner: its width and depth on the construction plane
    /// with the pointer there.
    #[must_use]
    pub fn corner_size(&self, doc: &Document, cursor: Point) -> Option<(f64, f64)> {
        let request = self.request().filter(|r| r.corner)?;
        let base = request.from?;
        let at = self.constrained(doc, cursor);
        let [x, y] = doc.work_plane();
        let across: Point = std::array::from_fn(|i| at[i] - base[i]);
        let along = |axis: Point| (0..3).map(|i| across[i] * axis[i]).sum::<f64>().abs();
        Some((along(x), along(y)))
    }

    /// Whether the current step asks for a position that typed constraints apply to.
    fn takes_point(&self) -> bool {
        self.request().is_some_and(|r| r.kind == Kind::Point)
    }

    /// Adds a line to the log, for reports from outside the command line.
    pub fn note(&mut self, line: String) {
        self.history.say(line.clone(), false);
        self.log.push(line);
    }

    /// The oldest change of view a command asked for that is still waiting to be carried out.
    pub fn take_view_request(&mut self) -> Option<ViewRequest> {
        self.view_requests.pop_front()
    }

    /// Commands the typed text could be, best first.
    #[must_use]
    pub fn completions(&self, prefix: &str) -> Vec<&'static str> {
        completions(prefix)
    }

    /// What Enter or Space should submit for the typed text and highlighted completion.
    #[must_use]
    pub fn autofilled(&self, typed: &str, highlighted: usize) -> String {
        if self.is_running() {
            typed.to_owned()
        } else {
            autofilled(typed, highlighted)
        }
    }

    fn say(&mut self, message: &Message) {
        let line = self.text.render(message);
        let error = message.key.starts_with("error.");
        if error {
            self.error_lines.push(self.log.len());
        }
        self.history.say(line.clone(), error);
        self.log.push(line);
    }

    /// Whether line `index` of the log is an error, which the interface shows as one.
    #[must_use]
    pub fn is_error_line(&self, index: usize) -> bool {
        self.error_lines.binary_search(&index).is_ok()
    }

    fn submit_line(&mut self, doc: &mut Document, typed: &str, cursor: Option<Point>) {
        let cursor = cursor.map(|at| self.constrained(doc, at));
        if let Some(active) = self.active.as_mut() {
            active.command.note_cursor(cursor);
        }
        if self.working.is_some() {
            // While a command works on its own thread, typing waits; Escape stops the work.
            self.say(&Message::new("note.still_working"));
            return;
        }
        let typed = typed.trim();
        if self.active.is_some() {
            if !self.answer_named(doc, typed) {
                self.answer_typed(doc, typed);
            }
        } else if typed.is_empty() {
            if let Some(def) = self.last {
                self.start(doc, def);
            }
        } else if let Some(def) = resolve(typed) {
            self.start(doc, def);
        } else if let Some(def) = typed.strip_prefix('-').and_then(resolve) {
            // As in Rhino, a dash asks for file locations on the command line.
            self.start(doc, def);
            if let Some(active) = self.active.as_mut() {
                active.typed = true;
                if let Some(request) = active.request.as_mut() {
                    request.file = None;
                    request.panel = None;
                }
            }
        } else {
            self.say(&Message::with(
                "error.unknown_command",
                vec![typed.to_owned()],
            ));
        }
    }

    fn start(&mut self, doc: &mut Document, def: &'static CommandDef) {
        if def.repeatable {
            self.last = Some(def);
        }
        self.active = Some(Active {
            def,
            command: (def.make)(),
            request: None,
            before: doc.state().clone(),
            selection_before: doc.selection(),
            picked: Vec::new(),
            selection_at_pick: Vec::new(),
            typed: false,
        });
        self.history.start(def.name);
        self.advance(doc, None);
    }

    fn answer_typed(&mut self, doc: &mut Document, typed: &str) {
        let Some(request) = self.request().cloned() else {
            return;
        };
        if typed.is_empty() {
            self.answer_enter(doc, &request);
            return;
        }
        if let Some(option) = request
            .options
            .iter()
            .find(|option| option.eq_ignore_ascii_case(typed))
        {
            self.advance(doc, Some(Answer::Option(option)));
            return;
        }
        // A point measured from a base takes a typed distance, angle or both, as in Rhino.
        if request.kind == Kind::Point
            && let Some(base) = request.base()
            && let Some(typed_lock) = parse_lock(typed, doc.state().unit)
        {
            match typed_lock {
                TypedLock::Distance(distance) => {
                    self.lock.distance = Some(distance);
                    self.say(&Message::with(
                        "note.lock.distance",
                        vec![distance.to_string()],
                    ));
                }
                TypedLock::Angle(angle) => {
                    self.lock.angle = Some(angle);
                    self.say(&Message::with("note.lock.angle", vec![angle.to_string()]));
                }
                TypedLock::Both(distance, angle) => {
                    let both = Lock {
                        distance: Some(distance),
                        angle: Some(angle),
                    };
                    let at = both.apply(base, base, doc.work_plane());
                    self.advance(doc, Some(Answer::Point(at)));
                }
            }
            return;
        }
        match self.parse_typed(doc, &request, typed) {
            Ok(answer) => self.advance(doc, Some(answer)),
            Err(message) => self.say(&message),
        }
    }

    /// What typed words answer `request` with, by the sort of answer it wants, or the option
    /// they start, as in Rhino; else what to say.
    fn parse_typed(
        &self,
        doc: &Document,
        request: &Request,
        typed: &str,
    ) -> Result<Answer, Message> {
        let answer = match request.kind {
            Kind::Point => parse_point(typed, self.last_point, doc.work_frame(), doc.state().unit)
                .map(Answer::Point)
                .ok_or_else(|| Message::with("error.bad_point", vec![typed.to_owned()])),
            Kind::PointOrNumber => parse_length(typed, doc.state().unit)
                .map(Answer::Number)
                .or_else(|| {
                    parse_point(typed, self.last_point, doc.work_frame(), doc.state().unit)
                        .map(Answer::Point)
                })
                .ok_or_else(|| Message::with("error.bad_point", vec![typed.to_owned()])),
            Kind::Number => self
                .typed_number(doc, request, typed)
                .ok_or_else(|| Message::with("error.bad_number", vec![typed.to_owned()])),
            Kind::Path => Ok(Answer::Path(typed.to_owned())),
            // Words where objects are asked for, as Rhino's AddToGroup takes a group's name.
            Kind::Objects if request.typed_words => Ok(Answer::Path(typed.to_owned())),
            Kind::Objects => Err(Message::new("error.pick_objects")),
            Kind::Edges => Err(Message::new("error.pick_edges")),
            Kind::Faces => Err(Message::new("error.pick_faces")),
            Kind::MeshParts => Err(Message::new("error.pick_mesh_parts")),
            Kind::PickPart => parse_length(typed, doc.state().unit)
                .map(Answer::Number)
                .ok_or_else(|| Message::new("error.pick_part")),
            Kind::Choice => Err(Message::with(
                "error.bad_choice",
                vec![request.options.join(", ")],
            )),
        };
        // As in Rhino, the start of an option's name is enough when no other option shares it.
        answer.or_else(|message| {
            let lowered = typed.to_lowercase();
            let mut starting = request
                .options
                .iter()
                .filter(|option| option.to_lowercase().starts_with(&lowered));
            match (starting.next(), starting.next()) {
                (Some(option), None) => Ok(Answer::Option(option)),
                _ => Err(message),
            }
        })
    }

    /// Lets requests for files carry a file dialog for the interface to show
    /// ([`crate::Request::file`]); scripts and agents leave this off and type locations.
    pub fn use_file_dialogs(&mut self, on: bool) {
        self.dialogs = on;
    }

    /// Stops the running command and discards what it changed.
    pub fn cancel(&mut self, doc: &mut Document) {
        // Work on its own thread is asked to stop, and what it would have done is dropped.
        if let Some(working) = self.working.take() {
            working.job.stop();
        }
        if let Some(active) = self.active.take() {
            if active.def.records_undo {
                if active.command.keeps_on_cancel() && doc.state() != &active.before {
                    // What it placed stays, as one undo step.
                    doc.record_change_with(active.before, &active.selection_before);
                    doc.name_undo_step(active.def.name);
                } else {
                    doc.restore(active.before);
                }
            }
            // A selection it set aside comes back.
            if let Some(selection) = active.command.selection_on_cancel() {
                doc.select(&selection);
            }
            self.say(&Message::new("note.cancelled"));
            self.history.end();
        }
    }

    fn advance(&mut self, doc: &mut Document, answer: Option<Answer>) {
        if let Some(answer) = &answer {
            self.keep_answer(doc, answer);
        }
        if let Some(Answer::Point(point)) = &answer {
            self.last_point = Some(*point);
        }
        // A typed distance or angle holds for one point only.
        if !matches!(answer, Some(Answer::Option(_))) {
            self.lock = Lock::default();
        }
        let Some(active) = self.active.as_mut() else {
            return;
        };
        if let Some(Answer::Objects(ids)) = &answer {
            active.picked.extend(ids.iter().copied());
            active.selection_at_pick = doc.selection();
        }
        let step = active.command.step(doc, answer);
        self.take_step(doc, step);
    }

    /// The running command's long work, if it has some going on its own thread (#480).
    #[must_use]
    pub fn working(&self) -> Option<&Working> {
        self.working.as_ref()
    }

    /// Carries on once the running command's long work is done, called each frame by the
    /// interface; returns whether work is still going, so the interface keeps checking back.
    pub fn poll(&mut self, doc: &mut Document) -> bool {
        self.collect_repairs(doc);
        let working = self.poll_working(doc);
        working || !self.repairing.is_empty()
    }

    /// Carries on once the running command's long work is done; whether it is still going.
    fn poll_working(&mut self, doc: &mut Document) -> bool {
        let Some(working) = &self.working else {
            return false;
        };
        let Some(finished) = working.try_finish() else {
            return true;
        };
        self.working = None;
        let step = match finished {
            Ok(finish) => finish(doc),
            Err(()) => Step::Failed(Message::new("error.work_failed")),
        };
        self.take_step(doc, step);
        self.working.is_some()
    }

    /// Starts healing the solids the model was read with quickly (#476): in the background with
    /// the interface, at once for scripts and agents, which want the healed model straight away.
    fn start_repairs(&mut self, doc: &mut Document) {
        if !doc.has_repairs() {
            return;
        }
        if self.dialogs {
            self.repairing
                .push(crate::repairing::Repairing::start(doc.take_repairs()));
        } else {
            doc.repair_all_now();
        }
    }

    /// Puts the solids healed so far in their places, dropping repairs that are done.
    fn collect_repairs(&mut self, doc: &mut Document) {
        self.repairing
            .retain_mut(|repairing| repairing.collect(doc));
    }

    /// Stops all background work: the running command's, and healing solids, which keep the
    /// shapes they were read with. For the command bar's Stop button.
    pub fn stop_background(&mut self, doc: &mut Document) {
        for repairing in self.repairing.drain(..) {
            repairing.stop();
        }
        if self.working.is_some() {
            self.cancel(doc);
        }
    }

    /// Ends the command with its note and nothing put in: the model stays as it is, with no undo
    /// step, as the work may have been out of date.
    fn drop_command(&mut self, doc: &mut Document, message: &Message) {
        if let Some(active) = self.active.take() {
            if let Some(selection) = active.command.selection_on_cancel() {
                doc.select(&selection);
            }
            let_go_of_picks(doc, &active);
        }
        self.say(message);
    }

    /// A model just opened shows whole in every viewport, rather than wherever the views were
    /// looking in the model before it; then each viewport the file saved a view for shows that
    /// view, as Rhino does (#479).
    fn show_opened(&mut self, doc: &mut Document) {
        if doc.take_just_opened() {
            self.view_requests.push_back(ViewRequest::ZoomExtents);
            if doc.has_opened_views() {
                self.view_requests.push_back(ViewRequest::OpenedViews);
            }
        }
    }

    /// What the command does with its next `step`.
    fn take_step(&mut self, doc: &mut Document, step: Step) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        match step {
            Step::Working(working) => {
                if self.dialogs {
                    // The interface checks back each frame (`poll`) and shows the job; the old
                    // question is done with.
                    active.request = None;
                    self.working = Some(working);
                } else {
                    // Scripts and agents have no frames: they wait for it.
                    let step = match working.wait() {
                        Ok(finish) => finish(doc),
                        Err(()) => Step::Failed(Message::new("error.work_failed")),
                    };
                    self.take_step(doc, step);
                }
            }
            Step::Ask(mut request) => {
                if !self.dialogs || active.typed {
                    request.file = None;
                    if request.panel.take().is_some() && request.panel_only {
                        // A step only for a panel the interface is not showing: Enter at once.
                        self.advance(doc, Some(Answer::Empty));
                        return;
                    }
                }
                active.request = Some(request);
            }
            Step::Done(message) => {
                doc.take_back_lent();
                doc.refresh_history();
                let active = self.active.take();
                if let Some(active) = &active {
                    let_go_of_picks(doc, active);
                }
                if let Some(active) = active {
                    history::keep_undo(doc, active);
                }
                if let Some(message) = message {
                    self.say(&message);
                }
                self.history.end();
                self.show_opened(doc);
                // Solids the file was read with quickly are healed in the background (#476).
                self.start_repairs(doc);
            }
            Step::View(request) => {
                // A change made before a view is asked for is one undo step, as when done.
                if let Some(active) = self.active.take() {
                    history::keep_undo(doc, active);
                }
                self.history.end();
                self.view_requests.push_back(request);
            }
            Step::Dropped(message) => self.drop_command(doc, &message),
            Step::Failed(message) => {
                if let Some(active) = self.active.take() {
                    if active.def.records_undo {
                        doc.restore(active.before);
                    }
                    // A selection it set aside comes back, as on Escape.
                    if let Some(selection) = active.command.selection_on_cancel() {
                        doc.select(&selection);
                    }
                }
                self.say(&message);
                self.history.end();
            }
        }
    }
}

#[cfg(test)]
mod tests;

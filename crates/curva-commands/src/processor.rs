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
mod escape;
mod history;
mod lines;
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
    /// The view styles and saved views at its start, which an undo of it brings back with `before`.
    styles_before: Vec<curva_document::style::ViewStyle>,
    views_before: Vec<curva_document::SavedView>,
    /// The selection when the command began, which an undo of it brings back.
    selection_before: Vec<u64>,
    /// The undo mark when it began: what it records after this is one step with its change.
    mark: usize,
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

    /// Ctrl+Z, Ctrl+Y and the Edit menu's Undo and Redo. A running command that offers to take
    /// back its last point answers Undo itself; any other running command is only ended, and the
    /// last step stays. Nothing running: the last step goes back, or forward for Redo.
    pub fn undo_or_redo(&mut self, doc: &mut Document, redo: bool) {
        if self.is_running() && !(!redo && self.offers_undo()) {
            self.cancel(doc);
            return;
        }
        self.submit(doc, if redo { "redo" } else { "undo" });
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

    /// The name of the command that Enter on an empty line runs again, if any.
    #[must_use]
    pub fn repeats(&self) -> Option<&'static str> {
        self.last.map(|def| def.name)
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

    /// A kernel failure, `error.geometry`, shown as the running command's own sentence: its words
    /// go to the log, where the details can be found. Any other message is returned as it was.
    fn named_geometry_failure(&self, message: Message) -> Message {
        if message.key != "error.geometry" {
            return message;
        }
        let name = self
            .active
            .as_ref()
            .map_or("Curva", |active| active.def.name);
        let words = message.args.join(" ");
        curva_document::log_file::log_line(&format!("{name} could not make a shape: {words}"));
        match crate::reasons::plain_reason(&words) {
            Some(key) => Message::new(key),
            None => Message::with("error.geometry_named", vec![name.to_owned()]),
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
        } else if let Some(closest) = crate::commands::closest_command(typed) {
            self.say(&Message::with(
                "error.unknown_command_closest",
                vec![typed.to_owned(), closest.to_owned()],
            ));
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
        // Counts from outside a command (a refresh, a change made between commands) do not carry
        // into this command's line.
        doc.take_left_out();
        self.active = Some(Active {
            def,
            command: (def.make)(),
            request: None,
            before: doc.state().clone(),
            styles_before: doc.view_styles().to_vec(),
            views_before: doc.views().to_vec(),
            selection_before: doc.selection(),
            mark: doc.undo_mark(),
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
                if active.command.keeps_on_cancel() {
                    // What it placed stays, as one undo step.
                    history::keep_undo(doc, &active);
                } else {
                    doc.restore_with_views(
                        active.before,
                        active.styles_before,
                        active.views_before,
                    );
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
        let records = active.def.records_undo;
        let step = run_command(doc, records, |doc| active.command.step(doc, answer));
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
        let records = self.active.as_ref().is_some_and(|a| a.def.records_undo);
        let step = match finished {
            Ok(finish) => run_command(doc, records, finish),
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
        let records = active.def.records_undo;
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
                        Ok(finish) => run_command(doc, records, finish),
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
            Step::Done(message) => self.done_step(doc, message),
            Step::View(request) => {
                // A change made before a view is asked for is one undo step, as when done.
                if let Some(active) = self.active.take() {
                    history::keep_undo(doc, &active);
                }
                self.history.end();
                self.view_requests.push_back(request);
            }
            Step::Dropped(message) => self.drop_command(doc, &message),
            Step::Failed(message) => {
                let message = self.named_geometry_failure(message);
                self.failed_step(doc, &message);
            }
        }
    }

    /// A command finished: its change is one undo step, and its messages and what follows are said.
    fn done_step(&mut self, doc: &mut Document, message: Option<Message>) {
        doc.take_back_lent();
        doc.refresh_history();
        if let Some(active) = self.active.take() {
            let_go_of_picks(doc, &active);
            history::keep_undo(doc, &active);
        }
        if let Some(message) = message {
            self.say(&message);
        }
        // The lock counted the hidden and locked objects it left alone: one line says so.
        self.say_left_out(doc);
        self.say_openings_stayed(doc);
        self.history.end();
        self.show_opened(doc);
        // Solids the file was read with quickly are healed in the background (#476).
        self.start_repairs(doc);
    }

    /// A command failed: its change is taken back, and its reason is said.
    fn failed_step(&mut self, doc: &mut Document, message: &Message) {
        if let Some(active) = self.active.take() {
            if active.def.records_undo {
                doc.restore_with_views(active.before, active.styles_before, active.views_before);
            }
            // A selection it set aside comes back, as on Escape.
            if let Some(selection) = active.command.selection_on_cancel() {
                doc.select(&selection);
            }
        }
        self.say(message);
        self.history.end();
    }
}

/// Runs the code of a command on the model. When the command records undo, the document is told a
/// command runs for the time, so its own edits record nothing and the whole run is one step, kept by
/// `history::keep_undo`. The flag is put back as it was, as a command may run another inside it.
fn run_command<R>(doc: &mut Document, records: bool, run: impl FnOnce(&mut Document) -> R) -> R {
    let outer = doc.set_command_running(records);
    let result = run(doc);
    doc.set_command_running(outer);
    result
}

#[cfg(test)]
mod tests {
    use super::parse::Frame;
    use super::*;
    use curva_document::Unit;

    const WORLD: Frame = ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);

    const FRONT: Frame = ([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]);
    const RAISED: Frame = ([5.0, 5.0, 5.0], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]);

    #[test]
    fn file_commands_offer_a_dialog_only_where_the_interface_shows_them() {
        let mut doc = Document::default();
        let mut scripted = Processor::default();
        scripted.submit(&mut doc, "Open");
        assert_eq!(
            scripted.current_request().map(|r| r.file.is_some()),
            Some(false)
        );
        let mut app = Processor::default();
        app.use_file_dialogs(true);
        app.submit(&mut doc, "Open");
        let dialog = app.current_request().and_then(|r| r.file.clone()).unwrap();
        assert!(!dialog.save);
        assert_eq!(dialog.formats[0], crate::CURVA_FILES);
        app.cancel(&mut doc);
        app.submit(&mut doc, "SaveAs");
        let dialog = app.current_request().and_then(|r| r.file.clone()).unwrap();
        assert!(dialog.save);
        assert_eq!(dialog.name, None);
    }

    #[test]
    fn mesh_settings_open_the_panel_only_where_the_interface_shows_it() {
        let panel = |dialogs: bool, typed: &str| {
            let mut doc = curva_formats::new_document();
            let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
            doc.select(&[id]);
            let mut processor = Processor::default();
            processor.use_file_dialogs(dialogs);
            processor.submit(&mut doc, typed);
            processor.current_request().map(|r| r.panel)
        };
        assert_eq!(panel(true, "Mesh"), Some(Some(crate::Panel::MeshSettings)));
        assert_eq!(panel(false, "Mesh"), Some(None));
        assert_eq!(panel(true, "-Mesh"), Some(None));
    }

    #[test]
    fn export_to_a_dwg_asks_its_version_and_remembers_the_answer() {
        let folder = std::env::temp_dir().join(format!("curva-dwgversion-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("drawing.dwg");
        let mut doc = curva_formats::new_document();
        doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        let mut processor = Processor::default();
        processor.submit(&mut doc, "Export");
        processor.submit(&mut doc, &file.display().to_string());
        let asked = processor.current_request().map(|r| r.options.clone());
        assert_eq!(asked.map(|o| o.contains(&"2013")), Some(true));
        processor.submit(&mut doc, "2013");
        assert!(processor.current_request().is_none());
        assert!(file.exists());
        assert_eq!(doc.remembered("dwg.version"), Some(4.0));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn export_to_a_mesh_file_asks_the_panel_in_the_interface_and_writes_at_once_elsewhere() {
        let folder = std::env::temp_dir().join(format!("curva-meshpanel-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |dialogs: bool, command: &str, name: &str| {
            let file = folder.join(name);
            let mut doc = curva_formats::new_document();
            doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
            let mut processor = Processor::default();
            processor.use_file_dialogs(dialogs);
            processor.submit(&mut doc, command);
            processor.submit(&mut doc, &file.display().to_string());
            let asked = processor.current_request().and_then(|r| r.panel);
            let before = file.exists();
            if asked.is_some() {
                processor.submit(&mut doc, "");
            }
            (asked, before, file.exists())
        };
        // The interface: the panel, then Enter writes the file.
        assert_eq!(
            write(true, "Export", "a.stl"),
            (Some(crate::Panel::MeshSettings), false, true)
        );
        // Scripts and the dashed command: written at once, no extra step.
        assert_eq!(write(false, "Export", "b.stl"), (None, true, true));
        assert_eq!(write(true, "-Export", "c.obj"), (None, true, true));
        // A format that does not mesh asks nothing.
        assert_eq!(write(true, "Export", "d.3dm"), (None, true, true));
        std::fs::remove_dir_all(&folder).ok();
    }

    #[test]
    fn a_format_s_options_are_asked_before_its_file_is_read_in_the_interface_only() {
        use curva_document::formats::{Done, Format, Formats, Panel as FormatPanel};
        // A format that reads a choice remembered in the model open now.
        fn opened(
            _: &std::path::Path,
            shown: &str,
            from: &Document,
        ) -> Result<(Document, Done), String> {
            let mut doc = Document::default();
            doc.remember("chosen", from.remembered("chosen").unwrap_or(0.0));
            let done = Done {
                key: "done.open",
                args: vec![shown.to_owned()],
            };
            Ok((doc, done))
        }
        let mut formats = Formats::default();
        formats.add(Format {
            open: Some(opened),
            asks: Some(FormatPanel::SketchUpImport),
            ..Format::new("files.skp", &["skp"])
        });
        let formats = std::sync::Arc::new(formats);
        let open = |dialogs: bool| {
            let mut doc = Document::default();
            doc.set_formats(std::sync::Arc::clone(&formats));
            doc.remember("chosen", 7.0);
            let mut processor = Processor::default();
            processor.use_file_dialogs(dialogs);
            processor.submit(&mut doc, "Open");
            processor.submit(&mut doc, "model.skp");
            let asked = processor.current_request().and_then(|r| r.panel);
            if asked.is_some() {
                processor.submit(&mut doc, "");
            }
            // With the interface the file is read on its own thread (#480): wait for it.
            while processor.poll(&mut doc) {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            (asked, doc.remembered("chosen"), processor.is_running())
        };
        let panel = crate::Panel::Format(FormatPanel::SketchUpImport);
        assert_eq!(open(true), (Some(panel), Some(7.0), false));
        assert_eq!(open(false), (None, Some(7.0), false));
    }

    #[test]
    fn a_dash_asks_for_the_location_on_the_command_line() {
        let folder = std::env::temp_dir().join(format!("curva-dash-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("dashed.curva");
        let mut doc = Document::default();
        let mut app = Processor::default();
        app.use_file_dialogs(true);
        app.submit(&mut doc, "-SaveAs");
        assert_eq!(app.current_request().map(|r| r.file.is_some()), Some(false));
        app.submit(&mut doc, &path.display().to_string());
        assert!(app.current_request().is_none());
        assert_eq!(doc.path(), Some(path.as_path()));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    fn near(a: Point, b: Point) -> bool {
        curva_kernel::gap(a, b) < 1e-9
    }

    fn line_end(doc: &Document) -> Point {
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        points[points.len() - 1]
    }

    #[test]
    fn typed_locks_are_read_before_enter_too() {
        // A distance being typed holds the preview and the click at once (#510): the mouse only
        // gives the direction.
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "line");
        processor.submit(&mut doc, "0,0");
        processor.set_typed(&doc, "5");
        let held = processor.constrained(&doc, [1.0, 1.0, 0.0]);
        let length = (held[0] * held[0] + held[1] * held[1]).sqrt();
        assert!((length - 5.0).abs() < 1e-9, "{held:?}");
        processor.click(&mut doc, [1.0, 1.0, 0.0]);
        assert!(
            processor.take_typed_used(),
            "the command line is cleared once"
        );
        let curve = doc.state().objects[0].curve().unwrap();
        assert!((curve.length().unwrap() - 5.0).abs() < 1e-9);
        // Deleted from the command line, the mouse decides again.
        processor.submit(&mut doc, "line");
        processor.submit(&mut doc, "0,0");
        processor.set_typed(&doc, "5");
        processor.set_typed(&doc, "");
        assert_eq!(
            processor.constrained(&doc, [1.0, 1.0, 0.0]),
            [1.0, 1.0, 0.0]
        );
        // A size along a line takes the number typed, wherever the pointer is.
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for typed in ["box", "0,0", "2,2"] {
            processor.submit(&mut doc, typed);
        }
        processor.set_typed(&doc, "3");
        processor.click(&mut doc, [9.0, 9.0, 40.0]);
        let (low, high) = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .bounds()
            .unwrap();
        assert!((high[2] - low[2] - 3.0).abs() < 1e-6, "{low:?} {high:?}");
    }

    #[test]
    fn typed_locks_are_read() {
        assert_eq!(
            parse_lock("25", Unit::Millimetres),
            Some(TypedLock::Distance(25.0))
        );
        assert_eq!(
            parse_lock("<30", Unit::Millimetres),
            Some(TypedLock::Angle(30.0))
        );
        assert_eq!(
            parse_lock("25<30", Unit::Millimetres),
            Some(TypedLock::Both(25.0, 30.0))
        );
        assert_eq!(parse_lock("-5", Unit::Millimetres), None);
        assert_eq!(parse_lock("3,4", Unit::Millimetres), None);
    }

    #[test]
    fn a_typed_distance_holds_while_the_mouse_gives_the_direction() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for line in ["line", "1,1", "25"] {
            processor.submit(&mut doc, line);
        }
        assert!(processor.lock().is_set());
        // The pointer is 3, 4 away; the end is 25 away in that direction.
        processor.click(&mut doc, [4.0, 5.0, 0.0]);
        assert!(
            near(line_end(&doc), [16.0, 21.0, 0.0]),
            "{:?}",
            line_end(&doc)
        );
    }

    #[test]
    fn a_typed_angle_holds_while_the_mouse_gives_the_distance() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for line in ["line", "0,0", "<90"] {
            processor.submit(&mut doc, line);
        }
        processor.click(&mut doc, [3.0, 7.0, 0.0]);
        assert!(
            near(line_end(&doc), [0.0, 7.0, 0.0]),
            "{:?}",
            line_end(&doc)
        );
    }

    #[test]
    fn a_typed_distance_and_angle_place_the_point_at_once() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for line in ["line", "0,0", "10<90"] {
            processor.submit(&mut doc, line);
        }
        assert!(
            near(line_end(&doc), [0.0, 10.0, 0.0]),
            "{:?}",
            line_end(&doc)
        );
    }

    #[test]
    fn solid_previews_come_as_bodies_to_ghost() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for line in ["box", "0,0", "10,10"] {
            processor.submit(&mut doc, line);
        }
        // Choosing the base: no solid yet. A height: one solid, exactly the box Enter would make.
        assert!(processor.preview_bodies(&doc, None, "").is_empty());
        let bodies = processor.preview_bodies(&doc, None, "5");
        assert_eq!(bodies.len(), 1);
        assert!((bodies[0].volume().unwrap() - 500.0).abs() < 1e-6);
        // A fillet's preview is the rounded solid.
        let mut doc = Document::default();
        let id = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        doc.select_edges(&[(id, 0)]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "filletedge");
        processor.submit(&mut doc, "");
        let rounded = processor.preview_bodies(&doc, None, "2");
        assert_eq!(rounded.len(), 1);
        assert!(rounded[0].volume().unwrap() < 1000.0);
        assert!(
            doc.state().objects[0]
                .shape
                .body()
                .unwrap()
                .volume()
                .unwrap()
                > 999.0
        );
    }

    #[test]
    fn a_height_follows_a_point_off_the_plane() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for line in ["box", "0,0", "10,10"] {
            processor.submit(&mut doc, line);
        }
        // A point snapped 7 above the plane, off to the side, gives a height of 7.
        let above = [30.0, -4.0, 7.0];
        assert_eq!(processor.measure(&doc, above), Some(7.0));
        processor.click(&mut doc, above);
        let volume = doc.state().objects[0]
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap();
        assert!((volume - 700.0).abs() < 1e-6, "{volume}");
    }

    #[test]
    fn typed_polar_points_are_read_in_the_model_unit() {
        let near = |p: Option<[f64; 3]>, q: [f64; 3]| {
            p.is_some_and(|p| (0..3).all(|i| (p[i] - q[i]).abs() < 1e-9))
        };
        // Millimetres: 5 at 90 degrees from the X direction is 5 along Y.
        assert!(near(
            parse_point("5<90", None, WORLD, Unit::Millimetres),
            [0.0, 5.0, 0.0]
        ));
        // Metres: a bare number is already in the model unit, so the same typed 5 is 5 m.
        assert!(near(
            parse_point("5<90", None, WORLD, Unit::Metres),
            [0.0, 5.0, 0.0]
        ));
        // A typed unit is converted to the model's: 20 mm is 0.02 m.
        assert!(near(
            parse_point("20mm<90", None, WORLD, Unit::Metres),
            [0.0, 0.02, 0.0]
        ));
        // Relative: r is from the last point.
        assert!(near(
            parse_point("r10<0", Some([1.0, 1.0, 0.0]), WORLD, Unit::Millimetres),
            [11.0, 1.0, 0.0]
        ));
        // On a tilted plane the angle is measured in that plane, from its X direction.
        assert!(near(
            parse_point("5<90", None, FRONT, Unit::Millimetres),
            [0.0, 0.0, 5.0]
        ));
        assert_eq!(parse_point("5,5<45", None, WORLD, Unit::Millimetres), None);
        assert_eq!(parse_point("5<", None, WORLD, Unit::Millimetres), None);
    }

    #[test]
    fn typed_points_follow_the_plane() {
        assert_eq!(
            parse_point("3,2", None, FRONT, Unit::Millimetres),
            Some([3.0, 0.0, 2.0])
        );
        assert_eq!(
            parse_point("1,1", None, RAISED, Unit::Millimetres),
            Some([6.0, 6.0, 5.0])
        );
        assert_eq!(
            parse_point("0,0,2", None, RAISED, Unit::Millimetres),
            Some([5.0, 5.0, 7.0])
        );
    }

    #[test]
    fn relative_points_follow_the_plane_from_the_last_point() {
        let last = Some([1.0, 1.0, 1.0]);
        assert_eq!(
            parse_point("r3,2", last, FRONT, Unit::Millimetres),
            Some([4.0, 1.0, 3.0])
        );
    }

    #[test]
    fn w_means_world_coordinates_whatever_the_plane() {
        assert_eq!(
            parse_point("w3,2", None, RAISED, Unit::Millimetres),
            Some([3.0, 2.0, 0.0])
        );
        assert_eq!(
            parse_point("w1,2,3", None, FRONT, Unit::Millimetres),
            Some([1.0, 2.0, 3.0])
        );
    }

    #[test]
    fn a_typed_point_uses_the_plane_being_drawn_on() {
        let mut doc = Document::default();
        doc.set_work_origin([0.0, 0.0, 10.0]);
        let mut processor = Processor::default();
        for typed in ["line", "0,0", "1,0"] {
            processor.submit(&mut doc, typed);
        }
        let points = doc.state().objects[0].curve().unwrap().sample().unwrap();
        assert_eq!(points[0], [0.0, 0.0, 10.0]);
    }
    #[test]
    fn points_read_like_rhino() {
        assert_eq!(
            parse_point("1,2", None, WORLD, Unit::Millimetres),
            Some([1.0, 2.0, 0.0])
        );
        assert_eq!(
            parse_point("1,2,3", None, WORLD, Unit::Millimetres),
            Some([1.0, 2.0, 3.0])
        );
        let last = Some([10.0, 10.0, 10.0]);
        assert_eq!(
            parse_point("r1,2", last, WORLD, Unit::Millimetres),
            Some([11.0, 12.0, 10.0])
        );
        assert_eq!(
            parse_point("@1,2,3", last, WORLD, Unit::Millimetres),
            Some([11.0, 12.0, 13.0])
        );
        assert_eq!(parse_point("abc", None, WORLD, Unit::Millimetres), None);
        assert_eq!(parse_point("1,2,3,4", None, WORLD, Unit::Millimetres), None);
    }

    #[test]
    fn enter_on_an_empty_line_repeats_the_last_command() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for typed in ["line", "0,0", "1,0"] {
            processor.submit(&mut doc, typed);
        }
        for typed in ["", "0,0", "0,1"] {
            processor.submit(&mut doc, typed);
        }
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn a_length_option_says_its_unit_in_the_prompt() {
        let mut doc = Document::default();
        let line = doc.add(curva_kernel::Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "wallfromcurves");
        processor.submit(&mut doc, "height");
        let question = processor.question().unwrap_or_default();
        assert!(question.contains("3000 mm"), "{question}");
    }

    #[test]
    fn a_length_default_shows_its_real_size_in_a_metre_model() {
        let mut doc = Document::default();
        doc.set_unit(curva_document::Unit::Metres, false);
        let line = doc.add(curva_kernel::Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        let mut processor = Processor::default();
        processor.submit(&mut doc, "wallfromcurves");
        processor.submit(&mut doc, "height");
        let question = processor.question().unwrap_or_default();
        assert!(question.contains("<3 m>"), "{question}");
    }

    #[test]
    fn the_start_of_an_option_is_enough_when_only_one_option_has_it() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for line in ["polyline", "0,0", "5,0", "5,5", "c"] {
            processor.submit(&mut doc, line);
        }
        assert!(!processor.is_running());
        assert!(matches!(
            doc.state().objects[0].curve().unwrap(),
            curva_kernel::Curve::Polyline { closed: true, .. }
        ));
        let id = doc.state().objects[0].id;
        doc.select(&[id]);
        for line in ["setpt", "SetX"] {
            processor.submit(&mut doc, line);
        }
        let before = processor.log().len();
        // `set` starts all three options, so it is not taken as any of them.
        processor.submit(&mut doc, "set");
        assert!(processor.is_running());
        assert!(processor.log().len() > before);
    }

    #[test]
    fn an_unknown_command_names_the_closest_command_when_it_is_close() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "extrudec");
        assert!(
            processor.log()[0].contains("ExtrudeCrv"),
            "{:?}",
            processor.log()
        );
        let mut processor = Processor::default();
        processor.submit(&mut doc, "nonsense");
        assert!(!processor.log()[0].contains("Did you mean"));
    }

    #[test]
    fn an_unknown_command_is_reported() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "nonsense");
        assert!(processor.log()[0].contains("nonsense"));
        assert!(!processor.is_running());
    }

    /// Errors are known as errors, so the command bar can show them in red, apart from notes.
    #[test]
    fn errors_are_marked_and_notes_are_not() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.note("Saved".to_owned());
        processor.submit(&mut doc, "nonsense");
        assert!(!processor.is_error_line(0));
        assert!(processor.is_error_line(1));
    }

    #[test]
    fn a_bad_answer_asks_again() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "line");
        processor.submit(&mut doc, "not a point");
        assert!(processor.is_running());
        processor.submit(&mut doc, "0,0");
        processor.submit(&mut doc, "1,0");
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn clicks_answer_point_steps_and_measure_distances() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.submit(&mut doc, "circle");
        processor.click(&mut doc, [1.0, 1.0, 0.0]);
        processor.click(&mut doc, [4.0, 5.0, 0.0]);
        let radius = match doc.state().objects[0].curve().unwrap() {
            curva_kernel::Curve::Circle { radius, .. } => *radius,
            _ => 0.0,
        };
        assert!((radius - 5.0).abs() < 1e-12);
    }

    #[test]
    fn cancel_discards_the_commands_changes() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for typed in ["line", "0,0", "1,0"] {
            processor.submit(&mut doc, typed);
        }
        let before = doc.state().clone();
        // A command that has placed nothing leaves the model as it was.
        for typed in ["line", "3,3"] {
            processor.submit(&mut doc, typed);
        }
        processor.cancel(&mut doc);
        assert_eq!(doc.state(), &before);
    }

    #[test]
    fn cancel_keeps_the_copies_already_placed_as_rhino_does() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for typed in ["line", "0,0", "1,0"] {
            processor.submit(&mut doc, typed);
        }
        doc.select(&[0]);
        for typed in ["copy", "0,0", "5,0"] {
            processor.submit(&mut doc, typed);
        }
        processor.cancel(&mut doc);
        assert_eq!(doc.state().objects.len(), 2);
        // One undo takes the copy away.
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn undo_during_a_command_only_ends_it_and_keeps_the_last_step() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for typed in ["line", "0,0", "1,0"] {
            processor.submit(&mut doc, typed);
        }
        let drawn = doc.state().clone();
        // ReduceMesh waits for its meshes, and offers no Undo of its own.
        processor.submit(&mut doc, "reducemesh");
        assert!(processor.is_running());
        processor.undo_or_redo(&mut doc, false);
        assert!(!processor.is_running());
        assert_eq!(doc.state(), &drawn);
        processor.undo_or_redo(&mut doc, false);
        assert!(
            doc.state().objects.is_empty(),
            "the next undo takes back the line"
        );
    }

    #[test]
    fn a_whole_command_is_one_undo_step() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        for typed in ["line", "0,0", "1,0"] {
            processor.submit(&mut doc, typed);
        }
        let before = doc.state().clone();
        doc.select(&[0]);
        for typed in ["copy", "0,0", "5,0", "9,0", ""] {
            processor.submit(&mut doc, typed);
        }
        assert_eq!(doc.state().objects.len(), 3);
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state(), &before);
    }

    /// A command that adds a line and a saved view in one run, as the view commands add views.
    #[derive(Default)]
    struct LineAndView;

    impl Command for LineAndView {
        fn step(&mut self, doc: &mut Document, _answer: Option<Answer>) -> Step {
            doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
            doc.save_view(curva_document::SavedView {
                shows_above: false,
                level: None,
                name: "Plan".to_owned(),
                kind: "Top".to_owned(),
                target: [0.0; 3],
                yaw: 0.0,
                pitch: 0.0,
                distance: 10.0,
                axes: None,
                parallel: true,
                lens: None,
                style: None,
                hidden_layers: None,
                sun: None,
                locked: false,
                id: 0,
                crop: None,
                folder: None,
                scale: None,
                section_cut: None,
            });
            Step::Done(None)
        }
    }

    fn make_line_and_view() -> Box<dyn Command> {
        Box::new(LineAndView)
    }

    static LINE_AND_VIEW: CommandDef = CommandDef {
        name: "LineAndView",
        aliases: &[],
        repeatable: false,
        records_undo: true,
        make: make_line_and_view,
        options: &[],
        recipe: false,
    };

    #[test]
    fn a_command_that_adds_a_line_and_a_view_is_one_undo_step() {
        let mut doc = Document::default();
        let mut processor = Processor::default();
        processor.start(&mut doc, &LINE_AND_VIEW);
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.views().len(), 1);
        assert!(doc.undo());
        assert!(doc.state().objects.is_empty());
        assert!(doc.views().is_empty(), "one undo takes the view away too");
        assert!(
            !doc.undo(),
            "the command was one step, not one for each change"
        );
        assert!(doc.redo());
        assert_eq!(doc.state().objects.len(), 1);
        assert_eq!(doc.views().len(), 1, "one redo brings both back");
    }
}

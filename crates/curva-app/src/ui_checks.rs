//! `curva --ui-checks <folder> [--check <name>]`: checks that drive Curva's panels and viewports the
//! way a person would. They feed egui the pointer and key events a mouse and keyboard send, through
//! `raw_input_hook`, a few frames apart, so the real panel and viewport code answers them. Some steps
//! also read Curva's own state (the command line, the document, the camera, the snaps) to assert what
//! happened. Nothing moves the Windows mouse or keyboard. Everything Curva keeps per user goes to
//! `<folder>\app-data`, never to the owner's folder. Each check writes PASS, FAIL and INFO lines, with
//! what it measured, to `<folder>\report.txt`, and saves its pictures in that folder.
//!
//! The checks are lists of [`Step`]s in `checks.rs`, one per name: `layouts` (the floating Layouts
//! panel's close cross and hide V, each in two timings), `typing`, `options`, `escape`, `previews`,
//! `snapping`, `clipboard`, `print`, `plan-hatch` and `plan-print`.
//!
//! Not covered here: input Curva takes from the operating system rather than from egui (the window's
//! own frame and buttons, shortcuts the system handles first). Nothing writes the Windows clipboard:
//! the clipboard check pastes Curva's own copy, and says so.

mod checks;

use crate::*;
use curva_viewport::Handle;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether a check is running. Only then does the app keep what checks read (the option chips'
/// rectangles), so an ordinary run does nothing different.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// The folder of the running check, set when `--ui-checks` starts; a check writes its files there.
static FOLDER: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// A file in the running check's own folder, such as its log. `None` outside `--ui-checks`, so a
/// normal run writes nothing.
pub(crate) fn file_in_folder(name: &str) -> Option<std::path::PathBuf> {
    FOLDER.get().map(|folder| folder.join(name))
}

/// Whether a check is running (see [`RECORDING`]).
pub(crate) fn recording() -> bool {
    RECORDING.load(Ordering::Relaxed)
}

/// Keeps where `what`, a kind of thing and its name, was drawn, for a running check to click it.
pub(crate) fn note_spot(ctx: &egui::Context, what: (&'static str, &'static str), rect: egui::Rect) {
    if recording() {
        ctx.data_mut(|data| data.insert_temp(spot_id(what), rect));
    }
}

fn spot_id(what: (&'static str, &'static str)) -> egui::Id {
    egui::Id::unique(("ui-checks-spot", what))
}

/// Frames a state settles for (panels slide in, the scene draws) before a check looks at it.
pub(crate) const SETTLE: u32 = 40;
/// Frames the pointer rests on a control before a press: egui hits what it drew last frame.
const HOVER: u32 = 3;
/// Frames to let a click's result settle before it is looked at.
const AFTER: u32 = 12;
/// The most frames a run may take; past it the run fails rather than hangs.
const LIMIT: u32 = 6000;
/// Frames before a model is looked for: its open starts after the frame it is asked for.
pub(crate) const LOAD_FRAMES: u32 = 30;
/// Points the pointer comes in from before a press, so every press follows a move.
const RUN_UP: f32 = 120.0;

/// What a run starts from, from its command line.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    /// `--saved-layout`: the arrangement in the run's app data is used, not the standard one, and
    /// the window is maximised.
    pub(crate) saved_layout: bool,
    /// `--first-sheet`: after the model opens, its first sheet is shown.
    pub(crate) first_sheet: bool,
    /// `--check <name>`: the check to run; `layouts` when none is given.
    pub(crate) check: String,
}

/// Which of the floating Layouts panel's title-row buttons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Target {
    /// The close cross.
    Close,
    /// The hide V.
    Fold,
}

/// A place the pointer is sent to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Spot {
    /// A point in a viewport, as fractions of its visible area from its left and top edges.
    Pane(usize, f32, f32),
    /// A point on the model, where a viewport's camera shows it.
    Model(usize, [f64; 3]),
    /// An option chip in the command line, by the answer it gives.
    Option(&'static str),
    /// So far, in points right and down, from the middle of something noted with [`note_spot`]:
    /// a part of the row along the top ("top"), a command on the bar ("bar") or in its sheet
    /// ("sheet"), or a group's dots ("dots").
    Noted(&'static str, &'static str, f32, f32),
    /// A button of the floating Layouts panel's title row.
    Layouts(Target),
    /// The title row of a panel, on its left, where a drag moves the panel.
    Grip(layout::Piece),
    /// A tab in a panel's title row, by the piece it shows.
    Tab(layout::Piece),
    /// A point inside a panel, as fractions of its width and height from its top left.
    Inside(layout::Piece, f32, f32),
    /// A point on the window, as fractions of its width and height.
    Screen(f32, f32),
    /// The right edge of a panel, just inside it, where a drag resizes it.
    RightEdge(layout::Piece),
    /// A point the given distance to the right of a panel's right edge, level with its middle.
    Beyond(layout::Piece, f32),
    /// The gumball's handle, where it is held in the perspective view.
    Handle(Handle),
    /// The point a number of points beyond a gumball handle, on the line out from the gumball's centre.
    Outward(Handle, f32),
}

/// What a step does with Curva and the run. Ok is what it measured; Err is why it failed.
pub(crate) type Act = fn(&mut Curva, &egui::Ui, &mut UiChecks) -> Result<String, String>;

/// One step of a check, run in order.
#[derive(Clone, Copy)]
pub(crate) enum Step {
    /// Sets the window and, unless the saved layout is used, the standard arrangement.
    Start,
    /// Waits until the model has loaded and no command is running.
    Settle,
    /// Runs code against Curva and reports what it did.
    Do(&'static str, Act),
    /// Asserts what the code finds: PASS if it returns Ok, FAIL with its message if it does not.
    Check(&'static str, Act),
    /// Hands a line to the command processor, as Enter does for a typed command name.
    Command(&'static str),
    /// Types text into the command line, as keys would, with no Enter.
    Type(&'static str),
    /// Presses Enter.
    Enter,
    /// Presses Escape.
    Escape,
    /// Clicks a spot with the primary button. `true` releases in the frame the press is in.
    Click(Spot, bool),
    /// Clicks a spot with the secondary button.
    RightClick(Spot),
    /// Drags from one spot to another with a button held.
    Drag(Spot, Spot, egui::PointerButton),
    /// Presses a button on a spot and keeps it down, with these modifiers held, until a
    /// [`Step::Release`]. Steps between them see the button held.
    Press(Spot, egui::PointerButton, egui::Modifiers),
    /// Moves the held pointer to a spot in steps, the button still down.
    Move(Spot),
    /// Releases the held button on the spot it is at, with these modifiers for that frame. The
    /// modifiers go off after the release.
    Release(egui::PointerButton, egui::Modifiers),
    /// Moves the pointer onto a spot and rests it there, so it is aimed and drawn.
    Hover(Spot),
    /// Waits this many frames.
    Wait(u32),
    /// Saves a picture of the window as this file in the check's folder.
    Picture(&'static str),
}

/// A check's run: its steps, where it is in them, the input still to deliver, and what its steps keep
/// for one another.
pub(crate) struct UiChecks {
    folder: std::path::PathBuf,
    name: String,
    options: Options,
    steps: Vec<Step>,
    /// The step that runs next.
    next: usize,
    /// Frames left before the next step runs.
    wait: u32,
    /// Frames run so far.
    spent: u32,
    /// Input still to deliver, each with the frames left before it goes.
    timed: Vec<(u32, egui::Event)>,
    /// Where the pointer is while a button is held by [`Step::Press`], if one is.
    held: Option<egui::Pos2>,
    /// The Layouts title row and the window's scale, as last logged.
    last_row: Option<egui::Rect>,
    last_scale: Option<(f32, egui::Rect)>,
    /// What steps keep for the ones after them.
    count: usize,
    ids: Vec<u64>,
    numbers: Vec<f64>,
    text: String,
    mode: Option<curva_commands::DisplayMode>,
    passed: u32,
    failed: u32,
}

impl UiChecks {
    pub(crate) fn new(folder: &std::path::Path, options: Options) -> Self {
        RECORDING.store(true, Ordering::Relaxed);
        let _ = FOLDER.set(folder.to_owned());
        let mut run = Self {
            folder: folder.to_owned(),
            name: options.check.clone(),
            options,
            steps: Vec::new(),
            next: 0,
            wait: 0,
            spent: 0,
            timed: Vec::new(),
            held: None,
            last_row: None,
            last_scale: None,
            count: 0,
            ids: Vec::new(),
            numbers: Vec::new(),
            text: String::new(),
            mode: None,
            passed: 0,
            failed: 0,
        };
        match checks::steps(&run.options) {
            Ok(steps) => run.steps = steps,
            Err(error) => {
                run.failed += 1;
                run.record(&format!("FAIL {}: {error}", run.name));
            }
        }
        run
    }

    /// The input due this frame, handed to egui before it reads the frame's input.
    pub(crate) fn due_events(&mut self) -> Vec<egui::Event> {
        let mut due = Vec::new();
        let mut later = Vec::new();
        for (frames, event) in std::mem::take(&mut self.timed) {
            if frames == 0 {
                due.push(event);
            } else {
                later.push((frames - 1, event));
            }
        }
        self.timed = later;
        due
    }

    /// Moves the pointer from `from` to `at` in steps, as a hand does, then presses the primary button
    /// there and releases it in the same frame or one frame later. Returns the frame, counted from now,
    /// in which the release is delivered.
    pub(crate) fn click_at(&mut self, from: egui::Pos2, at: egui::Pos2, same_frame: bool) -> u32 {
        const STEPS: u32 = 10;
        self.timed.push((0, egui::Event::PointerMoved(from)));
        for step in 1..=STEPS {
            let pos = from + (at - from) * (step as f32 / STEPS as f32);
            self.timed.push((2 * step, egui::Event::PointerMoved(pos)));
        }
        let press = 2 * STEPS + HOVER;
        let release = if same_frame { press } else { press + 1 };
        self.timed.push((
            press,
            pointer_button(at, egui::PointerButton::Primary, true),
        ));
        self.timed.push((
            release,
            pointer_button(at, egui::PointerButton::Primary, false),
        ));
        release
    }

    /// Presses `button` at `from`, moves to `to` in steps, and releases it there. Returns the frame in
    /// which the release is delivered.
    pub(crate) fn drag_at(
        &mut self,
        from: egui::Pos2,
        to: egui::Pos2,
        button: egui::PointerButton,
    ) -> u32 {
        const STEPS: u32 = 10;
        self.timed.push((0, egui::Event::PointerMoved(from)));
        self.timed.push((HOVER, pointer_button(from, button, true)));
        for step in 1..=STEPS {
            let pos = from + (to - from) * (step as f32 / STEPS as f32);
            self.timed
                .push((HOVER + 2 * step, egui::Event::PointerMoved(pos)));
        }
        let release = HOVER + 2 * STEPS + 1;
        self.timed
            .push((release, pointer_button(to, button, false)));
        release
    }

    /// Presses a key, then releases it a frame later.
    pub(crate) fn key(&mut self, key: egui::Key) {
        for (frames, pressed) in [(0, true), (1, false)] {
            self.timed.push((
                frames,
                egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ));
        }
    }

    /// Appends a line to the report, and says it on the console too.
    pub(crate) fn record(&self, line: &str) {
        eprintln!("{line}");
        let _ = std::fs::create_dir_all(&self.folder);
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.folder.join("report.txt"))
        {
            use std::io::Write;
            let _ = writeln!(file, "{line}");
        }
    }

    /// Records what a step found: a check is PASS or FAIL; any other step is INFO, or FAIL if it failed.
    pub(crate) fn report(&mut self, check: bool, name: &str, result: Result<String, String>) {
        match (check, result) {
            (true, Ok(measured)) => {
                self.passed += 1;
                self.record(&format!("PASS {name}: {measured}"));
            }
            (true, Err(measured)) => {
                self.failed += 1;
                self.record(&format!("FAIL {name}: {measured}"));
            }
            (false, Ok(measured)) => self.record(&format!("INFO {name}: {measured}")),
            (false, Err(measured)) => {
                self.failed += 1;
                self.record(&format!("FAIL {name}: {measured}"));
            }
        }
    }

    /// Saves a picture of the window as it is now, as `name` in the folder.
    pub(crate) fn snapshot(&self, ctx: &egui::Context, name: &str) {
        let file = self.folder.join(name);
        let callback = egui::ScreenshotCallback::new(move |image| {
            if let Err(error) = ui_pictures::save_picture(&image, &file) {
                eprintln!("{}: {error}", file.display());
            }
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
    }
}

fn pointer_button(pos: egui::Pos2, button: egui::PointerButton, pressed: bool) -> egui::Event {
    pointer_button_with(pos, button, pressed, egui::Modifiers::NONE)
}

/// A button press or release with `modifiers` held, as the keyboard would hold them.
fn pointer_button_with(
    pos: egui::Pos2,
    button: egui::PointerButton,
    pressed: bool,
    modifiers: egui::Modifiers,
) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    }
}

/// Ends the run with its summary line; the window is closed next.
fn finish(run: &mut UiChecks) {
    run.record(&format!(
        "DONE {}: {} passed, {} failed",
        run.name, run.passed, run.failed
    ));
}

impl Curva {
    /// The title row of the floating Layouts panel, as drawn now, if it is drawn.
    fn layouts_title_row(&self) -> Option<egui::Rect> {
        self.title_row_of(layout::Piece::Layouts)
    }

    /// The rectangle the panel showing `piece` is drawn at, if it is drawn.
    fn drawn_of(&self, piece: layout::Piece) -> Option<egui::Rect> {
        let panel = self.layout.panel_of(piece)?;
        self.frames
            .drawn_panels
            .iter()
            .find(|(p, _)| *p == panel)
            .map(|(_, rect)| *rect)
    }

    /// The title row of the panel showing `piece`, as drawn now, if it is drawn.
    fn title_row_of(&self, piece: layout::Piece) -> Option<egui::Rect> {
        let panel = self.layout.panel_of(piece)?;
        let (_, drawn) = self
            .frames
            .drawn_panels
            .iter()
            .find(|(drawn_panel, _)| *drawn_panel == panel)?;
        Some(panels::title_row::title_row_in(*drawn))
    }

    /// Records, whenever they change, the Layouts title row and the window's scale and size.
    fn watch_layouts(&self, ctx: &egui::Context, run: &mut UiChecks) {
        let row = self.layouts_title_row();
        if row != run.last_row {
            run.record(&format!(
                "ROW frame {}: {:?} -> {:?}",
                run.spent, run.last_row, row
            ));
            run.last_row = row;
        }
        let scale = (ctx.pixels_per_point(), ctx.content_rect());
        if run.last_scale != Some(scale) {
            run.record(&format!(
                "SCALE frame {}: pixels_per_point {} window {:?}",
                run.spent, scale.0, scale.1
            ));
            run.last_scale = Some(scale);
        }
    }

    /// Where a gumball handle is held in the perspective view now, in points from the view's corner.
    fn gumball_screen(&self, handle: Handle) -> Option<[f64; 2]> {
        let (rect, _) = self.pane_areas.get(crate::PERSPECTIVE).copied().flatten()?;
        let size = viewports::pane_size(rect);
        let camera = &self.panes[crate::PERSPECTIVE].camera;
        let at = self.gumball()?.handle_point(camera, size, handle)?;
        camera.project(at, size)
    }

    /// Where a spot is on the screen now, if it is.
    fn resolve(&self, ctx: &egui::Context, spot: Spot) -> Option<egui::Pos2> {
        match spot {
            Spot::Pane(pane, fx, fy) => {
                let (_, visible) = self.pane_areas.get(pane).copied().flatten()?;
                Some(visible.min + egui::vec2(visible.width() * fx, visible.height() * fy))
            }
            Spot::Model(pane, at) => {
                let (rect, _) = self.pane_areas.get(pane).copied().flatten()?;
                let [x, y] = self.panes[pane]
                    .camera
                    .project(at, viewports::pane_size(rect))?;
                Some(rect.min + egui::vec2(x as f32, y as f32))
            }
            Spot::Option(name) => ctx
                .data(|data| {
                    data.get_temp::<egui::Rect>(egui::Id::unique(("ui-checks-option", name)))
                })
                .map(|rect| rect.center()),
            Spot::Noted(kind, name, right, down) => ctx
                .data(|data| data.get_temp::<egui::Rect>(spot_id((kind, name))))
                .map(|rect| rect.center() + egui::vec2(right, down)),
            Spot::Layouts(target) => {
                let (hide, close) =
                    panels::title_row::title_button_centres(self.layouts_title_row()?);
                Some(match target {
                    Target::Close => close,
                    Target::Fold => hide,
                })
            }
            Spot::Grip(piece) => {
                let row = self.title_row_of(piece)?;
                Some(egui::pos2(row.min.x + 40.0, row.center().y))
            }
            Spot::Tab(piece) => ctx
                .data(|data| {
                    data.get_temp::<egui::Rect>(egui::Id::unique(("ui-checks-tab", piece)))
                })
                .map(|rect| rect.center()),
            Spot::Inside(piece, fx, fy) => {
                let panel = self.layout.panel_of(piece)?;
                let (_, drawn) = self.frames.drawn_panels.iter().find(|(p, _)| *p == panel)?;
                Some(drawn.min + egui::vec2(drawn.width() * fx, drawn.height() * fy))
            }
            Spot::Screen(fx, fy) => {
                let area = ctx.content_rect();
                Some(area.min + egui::vec2(area.width() * fx, area.height() * fy))
            }
            Spot::RightEdge(piece) => {
                let drawn = self.drawn_of(piece)?;
                Some(egui::pos2(drawn.max.x - 2.0, drawn.center().y))
            }
            Spot::Beyond(piece, dx) => {
                let drawn = self.drawn_of(piece)?;
                Some(egui::pos2(drawn.max.x + dx, drawn.center().y))
            }
            Spot::Handle(handle) => {
                let (rect, _) = self.pane_areas.get(crate::PERSPECTIVE).copied().flatten()?;
                let [x, y] = self.gumball_screen(handle)?;
                Some(rect.min + egui::vec2(x as f32, y as f32))
            }
            Spot::Outward(handle, distance) => {
                let (rect, _) = self.pane_areas.get(crate::PERSPECTIVE).copied().flatten()?;
                let [hx, hy] = self.gumball_screen(handle)?;
                let camera = &self.panes[crate::PERSPECTIVE].camera;
                let [cx, cy] =
                    camera.project(self.gumball()?.centre, viewports::pane_size(rect))?;
                let (dx, dy) = (hx - cx, hy - cy);
                let length = (dx * dx + dy * dy).sqrt().max(1e-9);
                let distance = f64::from(distance);
                let (x, y) = (hx + dx / length * distance, hy + dy / length * distance);
                Some(rect.min + egui::vec2(x as f32, y as f32))
            }
        }
    }

    /// Runs one step. Returns whether the step after it may run in the same frame: true for steps
    /// that only read or assert, false for steps that set the frames to wait in `run.wait`.
    fn run_step(&mut self, ui: &egui::Ui, run: &mut UiChecks, step: Step) -> bool {
        let ctx = ui.ctx().clone();
        match step {
            Step::Start => self.start_step(&ctx, run),
            Step::Settle => self.settle_step(run),
            Step::Do(name, act) => {
                let result = act(self, ui, run);
                run.report(false, name, result);
                true
            }
            Step::Check(name, act) => {
                let result = act(self, ui, run);
                run.report(true, name, result);
                true
            }
            Step::Command(text) => {
                self.processor.submit(&mut self.doc, text);
                run.wait = 2;
                false
            }
            Step::Type(text) => {
                run.timed.push((0, egui::Event::Text(text.to_owned())));
                run.wait = 2;
                false
            }
            Step::Enter => {
                run.key(egui::Key::Enter);
                run.wait = 3;
                false
            }
            Step::Escape => {
                run.key(egui::Key::Escape);
                run.wait = 3;
                false
            }
            Step::RightClick(spot) => self.right_click_step(&ctx, run, spot),
            Step::Click(spot, same_frame) => self.click_step(&ctx, run, spot, same_frame),
            Step::Drag(from, to, button) => self.drag_step(&ctx, run, from, to, button),
            Step::Press(spot, button, modifiers) => {
                self.press_step(&ctx, run, spot, button, modifiers)
            }
            Step::Move(spot) => self.move_step(&ctx, run, spot),
            Step::Release(button, modifiers) => self.release_step(run, button, modifiers),
            Step::Hover(spot) => self.hover_step(&ctx, run, spot),
            Step::Wait(frames) => {
                run.wait = frames;
                false
            }
            Step::Picture(name) => {
                run.snapshot(&ctx, name);
                run.wait = 2;
                false
            }
        }
    }

    /// The first step of a check. The window is maximised so that every check sees the same one, and
    /// the standard arrangement is set unless the check keeps the saved layout.
    fn start_step(&mut self, ctx: &egui::Context, run: &mut UiChecks) -> bool {
        // Maximised, so every check sees the same window: a requested size is not honoured on
        // this desktop (1280 x 800).
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
        if !run.options.saved_layout {
            self.layout = layout::Layout::default();
        }
        run.record(&format!(
            "INFO start: check {}, saved layout {}, pixels_per_point {}",
            run.name,
            run.options.saved_layout,
            ctx.pixels_per_point()
        ));
        run.wait = 2;
        false
    }

    /// Waits until the model has loaded and no command is running, then reports what is there.
    fn settle_step(&mut self, run: &mut UiChecks) -> bool {
        if run.spent < LOAD_FRAMES || self.processor.is_running() {
            run.next -= 1;
            run.wait = 1;
            return false;
        }
        let measured = format!(
            "{} objects, {} sheets",
            self.doc.state().objects.len(),
            self.doc.layouts().len()
        );
        run.report(false, "settled", Ok(measured));
        true
    }

    /// A click at a spot: the press and the release are placed as the step asks.
    fn click_step(
        &mut self,
        ctx: &egui::Context,
        run: &mut UiChecks,
        spot: Spot,
        same_frame: bool,
    ) -> bool {
        match self.resolve(ctx, spot) {
            Some(at) => {
                let release = run.click_at(at - egui::vec2(RUN_UP, 0.0), at, same_frame);
                let timing = if same_frame {
                    "released in the press frame"
                } else {
                    "released one frame later"
                };
                run.record(&format!("INFO click {spot:?} at {at:?}, {timing}"));
                run.wait = release + AFTER;
                false
            }
            None => {
                run.report(true, "click", Err(format!("{spot:?} is not on screen")));
                true
            }
        }
    }

    fn right_click_step(&mut self, ctx: &egui::Context, run: &mut UiChecks, spot: Spot) -> bool {
        let Some(at) = self.resolve(ctx, spot) else {
            run.report(
                true,
                "right-click",
                Err(format!("{spot:?} is not on screen")),
            );
            return true;
        };
        let button = egui::PointerButton::Secondary;
        run.timed.extend([
            (0, egui::Event::PointerMoved(at)),
            (HOVER, pointer_button(at, button, true)),
            (HOVER + 1, pointer_button(at, button, false)),
        ]);
        run.wait = HOVER + 1 + AFTER;
        false
    }

    /// A drag from one spot to another, with the button held.
    fn drag_step(
        &mut self,
        ctx: &egui::Context,
        run: &mut UiChecks,
        from: Spot,
        to: Spot,
        button: egui::PointerButton,
    ) -> bool {
        match (self.resolve(ctx, from), self.resolve(ctx, to)) {
            (Some(a), Some(b)) => {
                let release = run.drag_at(a, b, button);
                run.record(&format!("INFO drag {from:?} to {to:?} with {button:?}"));
                run.wait = release + AFTER;
                false
            }
            _ => {
                run.report(
                    true,
                    "drag",
                    Err(format!("{from:?} or {to:?} is not on screen")),
                );
                true
            }
        }
    }

    /// Presses a button on a spot and keeps it down with `modifiers` held.
    fn press_step(
        &mut self,
        ctx: &egui::Context,
        run: &mut UiChecks,
        spot: Spot,
        button: egui::PointerButton,
        modifiers: egui::Modifiers,
    ) -> bool {
        match self.resolve(ctx, spot) {
            Some(at) => {
                run.timed.push((0, egui::Event::PointerMoved(at)));
                // egui reads the held keys from these events, so they come before the press.
                run.timed
                    .push((HOVER, egui::Event::ModifiersChanged(modifiers)));
                run.timed
                    .push((HOVER, pointer_button_with(at, button, true, modifiers)));
                run.held = Some(at);
                run.record(&format!("INFO press {spot:?} with {button:?}, held"));
                run.wait = HOVER + 2;
                false
            }
            None => {
                run.report(true, "press", Err(format!("{spot:?} is not on screen")));
                true
            }
        }
    }

    /// Moves the held pointer to a spot in steps, the button still down.
    fn move_step(&mut self, ctx: &egui::Context, run: &mut UiChecks, spot: Spot) -> bool {
        let (Some(from), Some(to)) = (run.held, self.resolve(ctx, spot)) else {
            run.report(
                true,
                "move",
                Err("no button is held, or the spot is not on screen".to_owned()),
            );
            return true;
        };
        const STEPS: u32 = 10;
        for step in 1..=STEPS {
            let pos = from + (to - from) * (step as f32 / STEPS as f32);
            run.timed.push((2 * step, egui::Event::PointerMoved(pos)));
        }
        run.held = Some(to);
        run.record(&format!("INFO move {spot:?}, button still held"));
        run.wait = 2 * STEPS + AFTER;
        false
    }

    /// Releases the held button where the pointer is, with `modifiers` for that frame.
    fn release_step(
        &mut self,
        run: &mut UiChecks,
        button: egui::PointerButton,
        modifiers: egui::Modifiers,
    ) -> bool {
        let Some(at) = run.held.take() else {
            run.report(true, "release", Err("no button is held".to_owned()));
            return true;
        };
        run.timed
            .push((0, egui::Event::ModifiersChanged(modifiers)));
        run.timed
            .push((0, pointer_button_with(at, button, false, modifiers)));
        // The modifiers go off on the frame after the release.
        run.timed
            .push((1, egui::Event::ModifiersChanged(egui::Modifiers::NONE)));
        run.record("INFO release");
        run.wait = AFTER;
        false
    }

    /// The pointer moved onto a spot and resting there, so that the spot is aimed and drawn.
    fn hover_step(&mut self, ctx: &egui::Context, run: &mut UiChecks, spot: Spot) -> bool {
        match self.resolve(ctx, spot) {
            Some(at) => {
                run.timed.push((0, egui::Event::PointerMoved(at)));
                run.wait = HOVER + 4;
                false
            }
            None => {
                run.report(true, "hover", Err(format!("{spot:?} is not on screen")));
                true
            }
        }
    }

    /// The harnesses' per-frame hooks: the pictures first, then the checks. `frame_ui` calls both here.
    pub(crate) fn take_ui_harnesses(&mut self, ui: &egui::Ui) {
        self.take_ui_pictures(ui.ctx());
        self.take_ui_checks(ui);
    }

    /// Keeps the update offer off the command bar while the checks run. Its line installs the update
    /// when clicked, and no check may install anything: the answer of the update check is dropped
    /// unread, and any update line already there is removed.
    fn keep_update_offer_away(&mut self) {
        self.startup.update_check = None;
        self.notices
            .retain(|notice| notice.action != crate::notices::NoticeAction::Update);
    }

    /// Runs the check's steps as far as they go this frame.
    pub(crate) fn take_ui_checks(&mut self, ui: &egui::Ui) {
        let Some(mut run) = self.startup.ui_checks.take() else {
            return;
        };
        self.keep_update_offer_away();
        let ctx = ui.ctx().clone();
        ctx.request_repaint();
        run.spent += 1;
        if run.spent > LIMIT {
            run.failed += 1;
            run.record(&format!(
                "FAIL {}: did not finish within {LIMIT} frames",
                run.name
            ));
            self.close_now(&ctx);
            return;
        }
        self.watch_layouts(&ctx, &mut run);
        if run.wait > 0 {
            run.wait -= 1;
            self.startup.ui_checks = Some(run);
            return;
        }
        loop {
            let Some(step) = run.steps.get(run.next).copied() else {
                finish(&mut run);
                self.close_now(&ctx);
                return;
            };
            run.next += 1;
            if !self.run_step(ui, &mut run, step) {
                break;
            }
        }
        self.startup.ui_checks = Some(run);
    }
}

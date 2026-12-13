//! `curva --ui-checks <folder>`: checks that drive Curva's own panels. They feed egui the pointer
//! events a mouse would send, through `raw_input_hook`, a few frames apart, so the real panel and
//! viewport code answers them. Nothing moves the Windows mouse or keyboard. Everything Curva keeps
//! per user goes to `<folder>\app-data`, never the owner's folder. Each check saves pictures and
//! appends PASS or FAIL, with the measured value, to `<folder>\report.txt`.
//!
//! Not covered: input Curva reads from the operating system or winit directly instead of from
//! egui (keys the window system handles itself, the window's own frame and buttons, the mouse
//! wheel). Step 1 covers the floating Layouts panel's close cross and its hide V only.
//!
//! Options: by default the arrangement is the standard one. `--saved-layout` starts from the
//! `layout.json` already in the run's app data (copy the file there before the run) and maximises
//! the window. `--first-sheet` shows the model's first sheet once `--open <file>` has loaded it.

use crate::*;

/// The window's size in the checks, in points, so positions never depend on the screen.
const WINDOW: egui::Vec2 = egui::vec2(1600.0, 1000.0);
/// Frames a state settles for (panels slide in, the scene draws) before a click.
const SETTLE: u32 = 40;
/// Frames the pointer rests on a button before the press: egui hits what it drew last frame.
const HOVER: u32 = 3;
/// Frames to let a click's result settle before it is looked at.
const AFTER: u32 = 12;
/// Most frames the whole run may take; past it the run fails rather than hangs.
const LIMIT: u32 = 4000;
/// Frames before a model is looked for: the open starts on the frame after it is asked for.
const LOAD_FRAMES: u32 = 30;

/// What a run starts from, from its command line.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Options {
    /// `--saved-layout`: the arrangement in the run's app data is used, not the standard one.
    pub(crate) saved_layout: bool,
    /// `--first-sheet`: after the model opens, its first sheet is shown.
    pub(crate) first_sheet: bool,
}

/// Which button of the floating Layouts panel a click is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    /// The close cross.
    Close,
    /// The hide V.
    Fold,
}

/// One click on a button of the floating Layouts panel, and how its release is timed.
#[derive(Clone, Copy, Debug)]
struct Click {
    target: Target,
    /// Press and release in the same frame, rather than the release one frame later.
    same_frame: bool,
    /// The check's name in the report.
    name: &'static str,
}

/// Step 1, as the checks have always run it: the standard arrangement.
const STANDARD: [Click; 2] = [
    Click {
        target: Target::Close,
        same_frame: false,
        name: "1 close cross closes the floating Layouts panel",
    },
    Click {
        target: Target::Fold,
        same_frame: false,
        name: "2 hide V folds the floating Layouts panel",
    },
];

/// The saved-layout run: each button pressed with its release in the same frame, and one frame
/// later, with the panel reopened by the Layouts command between clicks.
const SAVED: [Click; 4] = [
    Click {
        target: Target::Close,
        same_frame: true,
        name: "R1 close cross, press and release in one frame",
    },
    Click {
        target: Target::Fold,
        same_frame: false,
        name: "R2 hide V, release one frame later",
    },
    Click {
        target: Target::Close,
        same_frame: false,
        name: "R3 close cross, release one frame later",
    },
    Click {
        target: Target::Fold,
        same_frame: true,
        name: "R4 hide V, press and release in one frame",
    },
];

/// The checks, and where the run is in them.
pub(crate) struct UiChecks {
    folder: std::path::PathBuf,
    options: Options,
    plan: Vec<Click>,
    /// The click in the plan that is next, or being judged.
    index: usize,
    stage: Stage,
    /// Frames left in the current stage before it acts.
    wait: u32,
    /// Frames run so far.
    spent: u32,
    /// Input still to deliver, each with the frames left before it goes.
    timed: Vec<(u32, egui::Event)>,
    /// The Layouts title row, as the last frame drew it.
    last_row: Option<egui::Rect>,
    /// The scale and the window's size, as the last frame saw them.
    last_scale: Option<(f32, egui::Rect)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// The arrangement and the window are set.
    Open,
    /// The model opens in the background; once it has, the first sheet is shown if asked.
    Loading,
    /// The next click, once the panel is drawn.
    Ready,
    /// What the last click did is measured, then the panel is reopened.
    Judge,
    /// The window closes.
    Done,
}

impl UiChecks {
    pub(crate) fn new(folder: &std::path::Path, options: Options) -> Self {
        Self {
            folder: folder.to_owned(),
            options,
            plan: if options.saved_layout {
                SAVED.to_vec()
            } else {
                STANDARD.to_vec()
            },
            index: 0,
            stage: Stage::Open,
            wait: 0,
            spent: 0,
            timed: Vec::new(),
            last_row: None,
            last_scale: None,
        }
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

    /// Moves the pointer from `from` to `at` in steps, as a hand does, rests it there, then presses
    /// the primary button and releases it in the same frame or one frame later. Returns the frame,
    /// counted from now, in which the release is delivered.
    fn click_from(&mut self, from: egui::Pos2, at: egui::Pos2, same_frame: bool) -> u32 {
        const STEPS: u32 = 10;
        self.timed.push((0, egui::Event::PointerMoved(from)));
        for step in 1..=STEPS {
            let pos = from + (at - from) * (step as f32 / STEPS as f32);
            self.timed.push((2 * step, egui::Event::PointerMoved(pos)));
        }
        let press = 2 * STEPS + HOVER;
        let release = if same_frame { press } else { press + 1 };
        self.timed.push((press, button(at, true)));
        self.timed.push((release, button(at, false)));
        release
    }

    fn next(&mut self, stage: Stage, wait: u32) {
        self.stage = stage;
        self.wait = wait;
    }

    /// Appends a line to the report, and says it on the console too.
    fn record(&self, line: &str) {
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

    /// Saves a picture of the window as it is now, as `name` in the folder.
    fn snapshot(&self, ctx: &egui::Context, name: &str) {
        let file = self.folder.join(name);
        let callback = egui::ScreenshotCallback::new(move |image| {
            if let Err(error) = ui_pictures::save_picture(&image, &file) {
                eprintln!("{}: {error}", file.display());
            }
        });
        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
    }
}

fn button(at: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// Whether the checks run at the owner's panel positions and clicks (`CURVA_CHECK_GEOMETRY=owner`).
fn owner_geometry() -> bool {
    std::env::var("CURVA_CHECK_GEOMETRY").is_ok_and(|v| v == "owner")
}

/// The pointer's path to a button: under the owner's geometry, the owner's click at `owner_at`,
/// coming in from x 640; otherwise a run-up from the left to the button's centre.
fn click_path(centre: egui::Pos2, owner_at: egui::Pos2) -> (egui::Pos2, egui::Pos2) {
    if owner_geometry() {
        (egui::pos2(640.0, owner_at.y), owner_at)
    } else {
        (centre - egui::vec2(120.0, 0.0), centre)
    }
}

/// `PASS` or `FAIL`, the name of the check, and what was measured.
fn verdict(pass: bool, name: &str, measured: &str) -> String {
    format!("{} {name}: {measured}", if pass { "PASS" } else { "FAIL" })
}

impl Curva {
    /// The title row of the floating Layouts panel, as drawn now, if it is drawn.
    fn layouts_title_row(&self) -> Option<egui::Rect> {
        let panel = self.layout.panel_of(layout::Piece::Layouts)?;
        let (_, drawn) = self
            .frames
            .drawn_panels
            .iter()
            .find(|(drawn_panel, _)| *drawn_panel == panel)?;
        Some(panels::title_row::title_row_in(*drawn))
    }

    /// Opens Layouts the way the command does. Under the owner's geometry it is then moved to the
    /// owner's place, so every open puts the title row where the owner's sits.
    fn open_layouts_for_check(&mut self) {
        if !owner_geometry() {
            self.open_piece(layout::Piece::Layouts);
            return;
        }
        // What `open_piece` does, without its save (the checks keep nothing in the owner's folder).
        self.layout = self
            .layout
            .restored(layout::Piece::Layouts, self.window_rect);
        if let Some(panel) = self.layout.panel_of(layout::Piece::Layouts) {
            self.layout = self.layout.moved(
                panel,
                layout::Dock::Floating { x: 360.0, y: 159.0 },
                egui::vec2(560.0, 460.0),
            );
        }
    }

    /// Records, whenever they change, the Layouts title row and the scale and size of the window.
    fn watch_layouts(&self, ctx: &egui::Context, checks: &mut UiChecks) {
        let row = self.layouts_title_row();
        if row != checks.last_row {
            checks.record(&format!(
                "ROW frame {}: {:?} -> {:?}",
                checks.spent, checks.last_row, row
            ));
            checks.last_row = row;
        }
        let scale = (ctx.pixels_per_point(), ctx.content_rect());
        if checks.last_scale != Some(scale) {
            checks.record(&format!(
                "SCALE frame {}: pixels_per_point {} window {:?}",
                checks.spent, scale.0, scale.1
            ));
            checks.last_scale = Some(scale);
        }
    }

    /// Moves the checks along: each stage waits its frames, then acts on the window as it is.
    pub(crate) fn take_ui_checks(&mut self, ctx: &egui::Context) {
        let Some(mut checks) = self.startup.ui_checks.take() else {
            return;
        };
        ctx.request_repaint();
        checks.spent += 1;
        if checks.spent > LIMIT {
            checks.record("FAIL run: did not finish within the frame limit");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.watch_layouts(ctx, &mut checks);
        if checks.wait > 0 {
            checks.wait -= 1;
            self.startup.ui_checks = Some(checks);
            return;
        }
        match checks.stage {
            Stage::Open => {
                let owner = owner_geometry();
                if checks.options.saved_layout {
                    // The arrangement is the copy the run started with: nothing is reset here.
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                } else {
                    // The owner's panel positions: Layouts floats at x 360 with its title row at y
                    // 223 to 243, where the owner's live numbers put it (panel top 219, row about 232).
                    // This desktop is 1280 x 800 (work area 1280 x 752): the owner's 1704 x 886 cannot
                    // fit, so the owner's placement is tried in the largest window this screen gives.
                    let size = if owner {
                        egui::vec2(1280.0, 752.0)
                    } else {
                        WINDOW
                    };
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
                    if owner {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                    }
                    self.layout = layout::Layout::default();
                    self.open_layouts_for_check();
                }
                checks.record(&format!(
                    "INFO start: saved layout {}, first sheet {}, pixels_per_point {}",
                    checks.options.saved_layout,
                    checks.options.first_sheet,
                    ctx.pixels_per_point(),
                ));
                checks.next(Stage::Loading, 0);
            }
            Stage::Loading => {
                // The model opens in the background: its sheets are there only once it has.
                if checks.spent >= LOAD_FRAMES && !self.processor.is_running() {
                    let first = self.doc.layouts().first().map(|sheet| sheet.id);
                    checks.record(&format!(
                        "INFO model: {} objects, {} sheets",
                        self.doc.state().objects.len(),
                        self.doc.layouts().len(),
                    ));
                    if let (true, Some(sheet)) = (checks.options.first_sheet, first) {
                        self.go_to_space(Some(sheet));
                        checks.record(&format!("INFO sheet shown: layout {sheet}"));
                    }
                    checks.next(Stage::Ready, SETTLE);
                }
            }
            Stage::Ready => match checks.plan.get(checks.index).copied() {
                None => checks.next(Stage::Done, AFTER),
                Some(click) => match self.layouts_title_row() {
                    Some(row) => {
                        let (hide, close) = panels::title_row::title_button_centres(row);
                        let (centre, owner_at) = match click.target {
                            Target::Close => (close, egui::pos2(904.0, 231.0)),
                            Target::Fold => (hide, egui::pos2(884.0, 231.0)),
                        };
                        let (from, at) = click_path(centre, owner_at);
                        let timing = if click.same_frame {
                            "press and release in one frame"
                        } else {
                            "release one frame later"
                        };
                        checks.record(&format!(
                            "INFO {}: Layouts drawn with title row {row:?}, pressing {at:?}, {timing}",
                            click.name
                        ));
                        checks.snapshot(ctx, &format!("{}-before.png", checks.index + 1));
                        let release = checks.click_from(from, at, click.same_frame);
                        checks.next(Stage::Judge, release + AFTER);
                    }
                    None => {
                        checks.record(&format!("FAIL {}: Layouts panel not drawn", click.name));
                        checks.next(Stage::Done, 0);
                    }
                },
            },
            Stage::Judge => {
                let click = checks.plan[checks.index];
                let place = self
                    .layout
                    .panel_of(layout::Piece::Layouts)
                    .and_then(|panel| self.layout.place(panel));
                let placed = place.is_some();
                let hidden = place.is_some_and(|place| place.hidden);
                let closed = self.layout.closed.contains(&layout::Piece::Layouts);
                let (pass, measured) = match click.target {
                    Target::Close => (
                        !placed && closed,
                        format!("still placed: {placed}; in closed list: {closed}"),
                    ),
                    Target::Fold => (hidden, format!("placed: {placed}; hidden: {hidden}")),
                };
                checks.record(&verdict(
                    pass,
                    click.name,
                    &format!("{measured}; pixels_per_point {}", ctx.pixels_per_point()),
                ));
                checks.snapshot(ctx, &format!("{}-after.png", checks.index + 1));
                checks.index += 1;
                self.open_layouts_for_check();
                checks.next(Stage::Ready, SETTLE);
            }
            Stage::Done => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }
        self.startup.ui_checks = Some(checks);
    }
}

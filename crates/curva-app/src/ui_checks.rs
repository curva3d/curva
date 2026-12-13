//! `curva --ui-checks <folder>`: checks that drive Curva's own panels. They feed egui the pointer
//! events a mouse would send, through `raw_input_hook`, a few frames apart, so the real panel and
//! viewport code answers them. Nothing moves the Windows mouse or keyboard. Everything Curva keeps
//! per user goes to `<folder>\app-data`, never the owner's folder, and the arrangement starts from
//! the standard one. Each check saves pictures and appends PASS or FAIL, with the measured value,
//! to `<folder>\report.txt`.
//!
//! Not covered: input Curva reads from the operating system or winit directly instead of from
//! egui (keys the window system handles itself, the window's own frame and buttons, the mouse
//! wheel). Step 1 covers the floating Layouts panel's close cross and its hide V only.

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

/// The checks, and where the run is in them.
pub(crate) struct UiChecks {
    folder: std::path::PathBuf,
    stage: Stage,
    /// Frames left in the current stage before it acts.
    wait: u32,
    /// Frames run so far.
    spent: u32,
    /// Input still to deliver, each with the frames left before it goes.
    timed: Vec<(u32, egui::Event)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// The standard arrangement, then the Layouts command.
    Open,
    /// The floating Layouts panel's close cross is clicked.
    Close,
    /// What the close cross did is measured.
    AfterClose,
    /// The Layouts command again.
    Reopen,
    /// The panel's hide V is clicked.
    Fold,
    /// What the hide V did is measured.
    AfterFold,
    /// The window closes.
    Done,
}

impl UiChecks {
    pub(crate) fn new(folder: &std::path::Path) -> Self {
        Self {
            folder: folder.to_owned(),
            stage: Stage::Open,
            wait: 0,
            spent: 0,
            timed: Vec::new(),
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
    /// and releases the primary button. Returns the frames until the release.
    fn click_from(&mut self, from: egui::Pos2, at: egui::Pos2) -> u32 {
        const STEPS: u32 = 10;
        self.timed.push((0, egui::Event::PointerMoved(from)));
        for step in 1..=STEPS {
            let pos = from + (at - from) * (step as f32 / STEPS as f32);
            self.timed.push((2 * step, egui::Event::PointerMoved(pos)));
        }
        let press = 2 * STEPS + HOVER;
        self.timed.push((press, button(at, true)));
        self.timed.push((press + 1, button(at, false)));
        press + 1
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
        if checks.wait > 0 {
            checks.wait -= 1;
            self.startup.ui_checks = Some(checks);
            return;
        }
        match checks.stage {
            Stage::Open => {
                // The owner's panel positions: Layouts floats at x 360 with its title row at y 223
                // to 243, where the owner's live numbers put it (panel top 219, row about 232).
                let owner = owner_geometry();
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
                checks.next(Stage::Close, SETTLE);
            }
            Stage::Close => match self.layouts_title_row() {
                Some(row) => {
                    let (_, close) = panels::title_row::title_button_centres(row);
                    let (from, at) = click_path(close, egui::pos2(904.0, 231.0));
                    checks.record(&format!(
                        "INFO 1 close cross: Layouts drawn with title row {row:?}, clicking {at:?}"
                    ));
                    checks.snapshot(ctx, "0-before-close.png");
                    let release = checks.click_from(from, at);
                    checks.next(Stage::AfterClose, release + AFTER);
                }
                None => {
                    checks.record("FAIL 1 close cross: Layouts panel not drawn after its command");
                    checks.next(Stage::Done, 0);
                }
            },
            Stage::AfterClose => {
                let placed = self.layout.panel_of(layout::Piece::Layouts).is_some();
                let closed = self.layout.closed.contains(&layout::Piece::Layouts);
                checks.record(&verdict(
                    !placed && closed,
                    "1 close cross closes the floating Layouts panel",
                    &format!("still placed: {placed}; in closed list: {closed}"),
                ));
                checks.snapshot(ctx, "1-after-close.png");
                checks.next(Stage::Reopen, 0);
            }
            Stage::Reopen => {
                self.open_layouts_for_check();
                checks.next(Stage::Fold, SETTLE);
            }
            Stage::Fold => match self.layouts_title_row() {
                Some(row) => {
                    let (hide, _) = panels::title_row::title_button_centres(row);
                    let (from, at) = click_path(hide, egui::pos2(884.0, 231.0));
                    checks.record(&format!(
                        "INFO 2 hide V: Layouts drawn again with title row {row:?}, clicking {at:?}"
                    ));
                    checks.snapshot(ctx, "2-before-fold.png");
                    let release = checks.click_from(from, at);
                    checks.next(Stage::AfterFold, release + AFTER);
                }
                None => {
                    checks.record("FAIL 2 hide V: Layouts panel not drawn after its command");
                    checks.next(Stage::Done, 0);
                }
            },
            Stage::AfterFold => {
                let place = self
                    .layout
                    .panel_of(layout::Piece::Layouts)
                    .and_then(|panel| self.layout.place(panel));
                let hidden = place.is_some_and(|place| place.hidden);
                checks.record(&verdict(
                    hidden,
                    "2 hide V folds the floating Layouts panel",
                    &format!("placed: {}; hidden: {hidden}", place.is_some()),
                ));
                checks.snapshot(ctx, "3-after-fold.png");
                checks.next(Stage::Done, AFTER);
            }
            Stage::Done => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }
        self.startup.ui_checks = Some(checks);
    }
}

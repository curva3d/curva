//! The live plan's timings, measured in the app, for spec `live-plans.md` §6. Two numbers: how long
//! opening a plan never opened before takes (its first build), and how long an added wall takes to
//! show on the plan, from the start of its command. Each is printed as an INFO line; nothing fails,
//! because the numbers depend on the machine. They are recorded in `docs/performance.md`.
//!
//! The edit time is approximate: the check's steps run a frame apart, so the end is read at the
//! first step after the page has changed, not at the instant it changed.

use super::*;
use std::sync::Mutex;
use std::time::Instant;

/// When the edit's timer started, and how many marks the plan had then.
static EDIT_TIMER: Mutex<Option<(Instant, usize)>> = Mutex::new(None);

/// The steps: two walls, the plan opened from its page (timed), then a wall added with its timer.
pub(super) fn plan_timing() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("wall"),
        Step::Command("5000,0"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("open a plan never opened before (timed)", open_plan_timed),
        Step::Settle,
        Step::Do("start the edit's timer", start_edit_timer),
        Step::Command("wall"),
        Step::Command("0,3000"),
        Step::Command("5000,3000"),
        Step::Command(""),
        Step::Wait(6),
        Step::Do("read the edit's time on the plan", read_edit_timer),
    ]
}

/// Marks on the active pane's built page, or `None` when no page is built.
fn marks_on_plan(c: &Curva) -> Option<usize> {
    c.plan_pages
        .borrow()
        .built_page(c.active)
        .map(|(marks, _)| marks.len())
}

/// Shows the active pane as its plan, then times the first build of its page. The first build is
/// made on the spot, so the time is the work of opening a plan that was never opened.
fn open_plan_timed(c: &mut Curva, ui: &egui::Ui, run: &mut UiChecks) -> Result<String, String> {
    super::printing::show_plan_page(c, ui, run)?;
    let pane = c.active;
    let started = Instant::now();
    let built = c.plan_page_drawing(pane).is_some();
    let elapsed = started.elapsed();
    let marks = marks_on_plan(c).unwrap_or(0);
    verdict(
        built,
        format!(
            "INFO open a plan (first build): {:.1} ms for {marks} marks on the page",
            elapsed.as_secs_f64() * 1000.0
        ),
    )
}

fn start_edit_timer(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let _ = c.plan_page_drawing(c.active);
    let before = marks_on_plan(c).unwrap_or(0);
    if let Ok(mut timer) = EDIT_TIMER.lock() {
        *timer = Some((Instant::now(), before));
    }
    verdict(
        true,
        format!("timer started with {before} marks on the plan"),
    )
}

/// Reads the edit's time: from the start of its timer to the first step at which the plan holds more
/// marks than it did.
fn read_edit_timer(c: &mut Curva, _ui: &egui::Ui, _run: &mut UiChecks) -> Result<String, String> {
    let _ = c.plan_page_drawing(c.active);
    let started = EDIT_TIMER
        .lock()
        .map_err(|_| "the timer is poisoned".to_owned())?
        .take()
        .ok_or("no edit timer was started")?;
    let (at, before) = started;
    let now = marks_on_plan(c).unwrap_or(0);
    verdict(
        now > before,
        format!(
            "INFO an added wall on the plan: about {:.1} ms from its command (approximate, {before} to {now} marks)",
            at.elapsed().as_secs_f64() * 1000.0
        ),
    )
}

//! Every time of the interface, each written once and here only, and Reduce motion, which every
//! movement asks. To change how fast something moves, change it here; a test
//! (`sizes_and_times_are_written_once`) fails the build if a time is written anywhere else.

use eframe::egui;

// Movements, in seconds.

/// How long a fade takes.
pub(crate) const FADE_TIME: f32 = 0.15;
/// How long the tabs and buttons take to fade in when the group changes.
pub(crate) const GROUP_FADE: f64 = 0.18;
/// How long a panel takes to slide in or out.
pub(crate) const SLIDE_TIME: f32 = 0.2;

// How long things stay, and how long the pointer waits.

/// How long the command bar's opening lines glow, in seconds.
pub(crate) const NOTICE_GLOW: f32 = 2.0;
/// How long the glow and the note show after the path is copied, in seconds.
pub(crate) const COPIED_FOR: f64 = 1.6;
/// How long the pointer rests on a snap point to hold it, or let it go, in seconds.
pub(crate) const HOLD_AFTER: f64 = 0.5;
/// How soon a second click on the same handle must come to make a double-click.
pub(crate) const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);
/// How long changes to one style count as one step of the panel's undo, in seconds, so a
/// slider's drag is undone at once.
pub(crate) const STYLE_MERGE_SECONDS: f64 = 0.8;
/// How often work on a thread of its own is looked at, so that its progress moves.
pub(crate) const PROGRESS_EVERY: std::time::Duration = std::time::Duration::from_millis(100);
/// How often the window is drawn again while a plan updates or an edit's preview is held, so that the
/// update shows as it lands.
pub(crate) const REPAINT_EVERY: std::time::Duration = std::time::Duration::from_millis(100);
/// How long an edit's preview may hold over the plan before the status line says the plan is updating
/// (spec `live-plans.md` §3).
pub(crate) const UPDATING_AFTER: std::time::Duration = std::time::Duration::from_millis(300);

// Reduce motion.

/// Whether things appear and go at once rather than fading or pulsing: Settings' Reduce motion,
/// as Apple's accessibility setting.
static REDUCE_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Sets Reduce motion for the whole interface.
pub(crate) fn set_reduce_motion(on: bool) {
    REDUCE_MOTION.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether Reduce motion is on.
pub(crate) fn reduce_motion() -> bool {
    REDUCE_MOTION.load(std::sync::atomic::Ordering::Relaxed)
}

/// How far something that shows while `on` has faded in, from 0 to 1: at once with Reduce
/// motion on.
pub(crate) fn fade(ctx: &egui::Context, id: egui::Id, on: bool) -> f32 {
    if reduce_motion() {
        return if on { 1.0 } else { 0.0 };
    }
    ctx.animate_bool_with_time(id, on, FADE_TIME)
}

/// How long a movement of `seconds` takes: no time at all with Reduce motion on.
pub(crate) fn motion(seconds: f32) -> f32 {
    if reduce_motion() { 0.0 } else { seconds }
}

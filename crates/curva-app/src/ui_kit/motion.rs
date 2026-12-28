//! Every time of the interface, each written once and here only, and Reduce motion, which every
//! movement asks. To change how fast something moves, change it here; a test
//! (`sizes_and_times_are_written_once`) fails the build if a time is written anywhere else.

use eframe::egui;

// Movements, in seconds.

/// How long what answers at once takes: washes, and anything closing.
pub(crate) const QUICK_TIME: f32 = 0.1;
/// How long a fade takes.
pub(crate) const FADE_TIME: f32 = 0.15;
/// How long the tabs and buttons take to fade in when the group changes.
pub(crate) const GROUP_FADE: f64 = 0.18;
/// How long a panel takes to slide in or out.
pub(crate) const SLIDE_TIME: f32 = 0.2;
/// How long the camera takes to another view.
pub(crate) const VIEW_TIME: f32 = 0.35;

// How long things stay, and how long the pointer waits.

/// How long the pointer rests in the Focus view before it and the small bar fade, in seconds.
pub(crate) const FOCUS_REST: f64 = 2.0;
/// How long the Focus view shows what a command did, in seconds.
pub(crate) const FOCUS_TOLD: f64 = 2.6;

/// How long the command bar's opening lines glow, in seconds.
pub(crate) const NOTICE_GLOW: f32 = 2.0;
/// How long the glow and the note show after the path is copied, in seconds.
pub(crate) const COPIED_FOR: f64 = 1.6;
/// How long the pointer rests on a snap point to hold it, or let it go, in seconds.
pub(crate) const HOLD_AFTER: f64 = 0.5;
/// How long the right button is held still before the menu of what is under it opens, in seconds.
pub(crate) const MENU_AFTER: f64 = 0.35;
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
/// How long the model must stay unchanged before a picture is started.
pub(crate) const STILL: std::time::Duration = std::time::Duration::from_millis(500);
/// How often the open file is saved to its recovery copy.
pub(crate) const RECOVERY_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5 * 60);
/// How long a test waits between looks at a background result, when the result comes quickly.
#[cfg(test)]
pub(crate) const POLL_FAST: std::time::Duration = std::time::Duration::from_millis(2);
/// How long a test waits between looks at a background result, when the result takes longer.
#[cfg(test)]
pub(crate) const POLL_SLOW: std::time::Duration = std::time::Duration::from_millis(10);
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

/// Where something on its way was, where it goes and since when.
#[derive(Clone, Copy)]
struct Glide {
    from: f32,
    target: f32,
    since: f64,
    /// The last pass that asked, so what has not been seen for a while starts afresh.
    seen: u64,
}

impl Glide {
    /// Where it is at `now`, on a journey of `time` seconds: quickly at first, then settling.
    fn at(self, now: f64, time: f32) -> f32 {
        let part = if time > 0.0 {
            ((now - self.since) as f32 / time).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // Exactly there at the end, whatever the rounding.
        if part >= 1.0 {
            return self.target;
        }
        self.from + (self.target - self.from) * egui::emath::easing::cubic_out(part)
    }
}

/// Passes something may go unseen and still go on from where it was: egui may draw a frame twice.
const UNSEEN: u64 = 2;

/// The way of `id` to `target` in `time` seconds: it settles gently, and sent elsewhere half way it
/// goes on from where it is. What was not shown just before is at `target` at once, as is
/// everything with Reduce motion on. Asks for another frame only while it moves.
pub(crate) fn glide(ctx: &egui::Context, id: egui::Id, target: f32, time: f32) -> f32 {
    let time = motion(time);
    let (now, seen) = (ctx.input(|input| input.time), ctx.cumulative_pass_nr());
    let there = Glide {
        from: target,
        target,
        since: now,
        seen,
    };
    let before = ctx
        .data(|data| data.get_temp::<Glide>(id))
        .filter(|glide| seen.saturating_sub(glide.seen) <= UNSEEN);
    let glide = match before {
        Some(glide) if glide.target == target => Glide { seen, ..glide },
        Some(glide) => Glide {
            from: glide.at(now, time),
            ..there
        },
        None => there,
    };
    let at = glide.at(now, time);
    ctx.data_mut(|data| data.insert_temp(id, glide));
    if at != target {
        ctx.request_repaint();
    }
    at
}

/// [`glide`] for a rectangle, in the time a change of place takes.
pub(crate) fn glide_rect(ctx: &egui::Context, id: egui::Id, target: egui::Rect) -> egui::Rect {
    let side = |k: usize, to: f32| glide(ctx, id.with(k), to, SLIDE_TIME);
    egui::Rect::from_min_max(
        egui::pos2(side(0, target.min.x), side(1, target.min.y)),
        egui::pos2(side(2, target.max.x), side(3, target.max.y)),
    )
}

/// Puts the rectangle `id` at `rect` at once, as while it follows the pointer; a later
/// [`glide_rect`] goes on from there.
pub(crate) fn place_rect(ctx: &egui::Context, id: egui::Id, rect: egui::Rect) {
    let (since, seen) = (ctx.input(|input| input.time), ctx.cumulative_pass_nr());
    for (k, at) in [rect.min.x, rect.min.y, rect.max.x, rect.max.y]
        .into_iter()
        .enumerate()
    {
        let there = Glide {
            from: at,
            target: at,
            since,
            seen,
        };
        ctx.data_mut(|data| data.insert_temp(id.with(k), there));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `glide` says at `time` on a clock set by hand.
    fn glided(ctx: &egui::Context, time: f64, target: f32) -> f32 {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut at = 0.0;
        ctx.run_ui(input, |ui| {
            at = glide(ui.ctx(), egui::Id::NULL.with("test"), target, 0.2);
        })
        .drop_without_applying_deltas();
        at
    }

    #[test]
    fn a_glide_starts_there_arrives_exactly_and_turns_back_without_a_jump() {
        let ctx = egui::Context::default();
        assert_eq!(glided(&ctx, 0.0, 10.0), 10.0, "at first it is there");
        assert_eq!(glided(&ctx, 1.0, 110.0), 10.0);
        let half = glided(&ctx, 1.1, 110.0);
        assert!(half > 60.0 && half < 110.0, "quick at first: {half}");
        // Sent back half way, it goes on from where it is.
        assert_eq!(glided(&ctx, 1.1, 10.0), half);
        let back = glided(&ctx, 1.15, 10.0);
        assert!(back < half && back > 10.0, "{back}");
        assert_eq!(glided(&ctx, 1.31, 10.0), 10.0);
    }

    #[test]
    fn what_was_not_shown_starts_afresh() {
        let ctx = egui::Context::default();
        glided(&ctx, 0.0, 10.0);
        for _ in 0..5 {
            ctx.run_ui(egui::RawInput::default(), |_| {})
                .drop_without_applying_deltas();
        }
        assert_eq!(glided(&ctx, 1.0, 90.0), 90.0);
    }

    #[test]
    fn with_no_time_a_glide_is_there_at_once() {
        // Reduce motion makes every time none.
        let glide = Glide {
            from: 0.0,
            target: 5.0,
            since: 1.0,
            seen: 0,
        };
        assert_eq!(glide.at(1.0, 0.0), 5.0);
    }
}

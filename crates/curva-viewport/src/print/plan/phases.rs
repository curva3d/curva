//! The phase timing of a kept sheet, for timing runs: recorded only while `record_phases` is on.

use super::*;

// The phases of the kept sheet being timed, when recording; see `record_phases`.
thread_local! {
    static PHASES: std::cell::RefCell<Option<Vec<(&'static str, f64)>>> = const { std::cell::RefCell::new(None) };
}

/// The phase recorder: starts (`true`) or stops (`false`) recording the time of each phase of a
/// kept sheet, for timing runs. Off by default; a sheet made while it is off records nothing.
pub fn record_phases(on: bool) {
    PHASES.with(|phases| *phases.borrow_mut() = on.then(Vec::new));
}

/// The phases recorded since the last call, each with its time in milliseconds, in the order they ran.
pub fn take_phases() -> Vec<(&'static str, f64)> {
    PHASES.with(|phases| {
        phases
            .borrow_mut()
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    })
}

/// Records the time since `clock` as the phase `name`, when recording, and restarts `clock`.
pub(super) fn phase(name: &'static str, clock: &mut std::time::Instant) -> f64 {
    let now = std::time::Instant::now();
    let ms = now.duration_since(*clock).as_secs_f64() * 1000.0;
    record(name, ms);
    *clock = now;
    ms
}

/// Records `value` as `name`, when recording.
pub(super) fn record(name: &'static str, value: f64) {
    PHASES.with(|phases| {
        if let Some(list) = phases.borrow_mut().as_mut() {
            list.push((name, value));
        }
    });
}

/// Adds `value` to the phase `name`, when recording. A phase that happens once for each object is
/// summed over them, so the total for the sheet is one line.
pub(super) fn add(name: &'static str, value: f64) {
    PHASES.with(|phases| {
        if let Some(list) = phases.borrow_mut().as_mut() {
            match list.iter_mut().find(|(known, _)| *known == name) {
                Some((_, total)) => *total += value,
                None => list.push((name, value)),
            }
        }
    });
}

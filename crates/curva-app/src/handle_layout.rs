//! Keeps one object's handles apart on screen. A handle that is fixed stays where its own code drew
//! it. A handle that may move is pushed out along a side until it is clear of every handle listed
//! before it, so the one listed last is the one that moves out of the way.

use eframe::egui;

/// How far a movable handle steps at a time, in pixels.
const STEP: f32 = 4.0;

/// The most steps a handle takes, so one that can never get clear does not loop for ever.
const MAX_STEPS: usize = 200;

/// A handle on screen: where it is, and whether it may be moved out of the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Handle {
    pub(crate) at: egui::Pos2,
    pub(crate) movable: bool,
}

impl Handle {
    /// A handle that stays where it is.
    pub(crate) fn fixed(at: egui::Pos2) -> Self {
        Self { at, movable: false }
    }

    /// A handle that moves out of the way of the handles listed before it.
    pub(crate) fn movable(at: egui::Pos2) -> Self {
        Self { at, movable: true }
    }
}

/// Moves each movable handle along `side` until it is at least `gap` pixels from every handle
/// before it in the list. Fixed handles never move. Nothing moves when `side` is zero.
pub(crate) fn settle(handles: &mut [Handle], side: egui::Vec2, gap: f32) {
    if side.length() <= f32::EPSILON {
        return;
    }
    let step = side.normalized() * STEP;
    let mut placed: Vec<egui::Pos2> = Vec::with_capacity(handles.len());
    for handle in handles.iter_mut() {
        if handle.movable {
            handle.at = clear_of(handle.at, &placed, step, gap);
        }
        placed.push(handle.at);
    }
}

/// The first point along `step` from `at` that is at least `gap` from every point in `placed`,
/// or the last point tried when none within `MAX_STEPS` is clear.
fn clear_of(at: egui::Pos2, placed: &[egui::Pos2], step: egui::Vec2, gap: f32) -> egui::Pos2 {
    let mut at = at;
    for _ in 0..MAX_STEPS {
        if placed.iter().all(|p| p.distance(at) >= gap) {
            break;
        }
        at += step;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAP: f32 = 24.0;

    #[test]
    fn a_clear_handle_stays_where_it_is() {
        let mut handles = [
            Handle::fixed(egui::pos2(0.0, 0.0)),
            Handle::movable(egui::pos2(100.0, 0.0)),
        ];
        settle(&mut handles, egui::vec2(0.0, 1.0), GAP);
        assert_eq!(handles[1].at, egui::pos2(100.0, 0.0));
    }

    #[test]
    fn an_overlapping_handle_moves_out_along_the_side_until_clear() {
        let mut handles = [
            Handle::fixed(egui::pos2(0.0, 0.0)),
            Handle::movable(egui::pos2(10.0, 0.0)),
        ];
        settle(&mut handles, egui::vec2(0.0, 1.0), GAP);
        let moved = handles[1].at;
        assert!(moved.y > 0.0, "it moves along the side: {moved:?}");
        assert!((moved.x - 10.0).abs() < 1e-6, "not across it: {moved:?}");
        assert!(moved.distance(egui::pos2(0.0, 0.0)) >= GAP);
    }

    #[test]
    fn a_fixed_handle_never_moves_even_when_it_overlaps() {
        let mut handles = [
            Handle::fixed(egui::pos2(0.0, 0.0)),
            Handle::fixed(egui::pos2(1.0, 0.0)),
        ];
        settle(&mut handles, egui::vec2(0.0, 1.0), GAP);
        assert_eq!(handles[1].at, egui::pos2(1.0, 0.0));
    }

    #[test]
    fn a_zero_side_moves_nothing() {
        let mut handles = [
            Handle::fixed(egui::pos2(0.0, 0.0)),
            Handle::movable(egui::pos2(5.0, 0.0)),
        ];
        settle(&mut handles, egui::Vec2::ZERO, GAP);
        assert_eq!(handles[1].at, egui::pos2(5.0, 0.0));
    }

    #[test]
    fn a_handle_is_cleared_of_every_handle_before_it_not_only_the_first() {
        let mut handles = [
            Handle::fixed(egui::pos2(0.0, 0.0)),
            Handle::fixed(egui::pos2(0.0, 30.0)),
            Handle::movable(egui::pos2(0.0, 0.0)),
        ];
        settle(&mut handles, egui::vec2(0.0, 1.0), GAP);
        let moved = handles[2].at;
        assert!(
            handles[..2].iter().all(|h| h.at.distance(moved) >= GAP),
            "{moved:?}"
        );
    }
}

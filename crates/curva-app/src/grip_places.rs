//! Where the grips of a pane were drawn in its last frame, so the gumball can move clear of them
//! and a click on a grip wins over the gumball. Each grip notes its place as it is drawn; the
//! gumball reads the places its pane's grips noted, and forgets them once it is painted, so a
//! click, which is handled before the frame's painting, sees the grips of the frame before.

use crate::ui_kit::{GRIP_NEAR, GUMBALL_SHIFT};
use crate::*;

/// The grip places noted, as (pane, place on the screen).
#[derive(Clone, Default)]
struct Places(Vec<(usize, egui::Pos2)>);

fn id() -> egui::Id {
    egui::Id::NULL.with("curva grip places")
}

/// Notes that a grip of `pane` was drawn at `at`.
pub(crate) fn note(ui: &egui::Ui, pane: usize, at: egui::Pos2) {
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Places>(id())
            .0
            .push((pane, at));
    });
}

/// Forgets the grip places of `pane`.
pub(crate) fn clear(ui: &egui::Ui, pane: usize) {
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Places>(id())
            .0
            .retain(|(p, _)| *p != pane);
    });
}

/// Whether a grip of `pane` is within reach of `at`, a place on the screen.
pub(crate) fn near(ui: &egui::Ui, pane: usize, at: egui::Pos2) -> bool {
    ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_default::<Places>(id())
            .0
            .iter()
            .any(|(p, place)| *p == pane && place.distance(at) <= GRIP_NEAR)
    })
}

/// How far the gumball moves on the screen: `GUMBALL_SHIFT` right and up when a grip of `pane`
/// is at its centre `centre`, and nothing otherwise.
pub(crate) fn gumball_shift(ui: &egui::Ui, pane: usize, centre: egui::Pos2) -> egui::Vec2 {
    if near(ui, pane, centre) {
        egui::vec2(GUMBALL_SHIFT, -GUMBALL_SHIFT)
    } else {
        egui::Vec2::ZERO
    }
}

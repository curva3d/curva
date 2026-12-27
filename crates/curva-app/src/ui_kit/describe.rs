//! Descriptions under the pointer: after a moment's rest on a button, its name, its keys and one
//! short line on what it does (`docs/specs/ui-frame.md`, step 4b). The words come from
//! `crates/curva-commands/locales/en-about.txt`, through [`crate::descriptions`].

use super::{ITEM_GAP, MENU_GAP, colours};
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether descriptions show: Settings' Descriptions on hover.
static SHOWN: AtomicBool = AtomicBool::new(true);

/// Turns every description on or off.
pub(crate) fn set_descriptions(on: bool) {
    SHOWN.store(on, Ordering::Relaxed);
}

/// What is said of a control. Empty keys and an empty line are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Description {
    pub(crate) name: String,
    /// The keys that do the same.
    pub(crate) keys: String,
    /// What it does, in one short line.
    pub(crate) line: String,
}

impl From<String> for Description {
    /// Only the words themselves.
    fn from(name: String) -> Self {
        Self {
            name,
            ..Self::default()
        }
    }
}

/// Shows `what` under `response` once the pointer has rested on it, or over it where there is no
/// room below. It goes on a press, a key, a scroll or when the pointer leaves.
pub(crate) fn described(
    response: egui::Response,
    what: impl FnOnce() -> Description,
) -> egui::Response {
    show(response, egui::RectAlign::BOTTOM, what)
}

/// As [`described`], over a control low in the window whose response is needed again.
pub(crate) fn described_over(response: &egui::Response, what: impl FnOnce() -> Description) {
    show(response.clone(), egui::RectAlign::TOP, what);
}

/// As [`described`], for a control whose response is needed again.
pub(crate) fn described_under(response: &egui::Response, what: impl FnOnce() -> Description) {
    show(response.clone(), egui::RectAlign::BOTTOM, what);
}

/// As [`described`], beside a row of a list, so that the rows under it stay in sight.
pub(crate) fn described_beside(
    response: egui::Response,
    what: impl FnOnce() -> Description,
) -> egui::Response {
    show(response, egui::RectAlign::RIGHT, what)
}

/// The whole of a text that is shown cut short, whatever the setting for descriptions.
pub(crate) fn whole_text(response: egui::Response, text: String) -> egui::Response {
    tip(response, egui::RectAlign::BOTTOM, || text.into())
}

fn show(
    response: egui::Response,
    place: egui::RectAlign,
    what: impl FnOnce() -> Description,
) -> egui::Response {
    if !SHOWN.load(Ordering::Relaxed) || hushed(&response) {
        return response;
    }
    tip(response, place, what)
}

/// How much of the ink the line under the name has, and the keys beside it.
const LINE_INK: f32 = 0.78;
const KEYS_INK: f32 = 0.7;

fn tip(
    response: egui::Response,
    place: egui::RectAlign,
    what: impl FnOnce() -> Description,
) -> egui::Response {
    let mut tooltip = if response.enabled() {
        egui::Tooltip::for_enabled(&response)
    } else {
        egui::Tooltip::for_disabled(&response)
    };
    tooltip.popup = tooltip
        .popup
        .align(place)
        .gap(MENU_GAP)
        .frame(super::tip_frame());
    tooltip.show(|ui| {
        let what = what();
        ui.spacing_mut().item_spacing = egui::vec2(ITEM_GAP, 0.0);
        ui.set_max_width(super::TIP_WIDEST - 2.0 * super::OPTION_PAD);
        let ink = colours::on_text();
        let small = super::small_font();
        let words = |text: String, ink: egui::Color32| {
            egui::RichText::new(text).font(small.clone()).color(ink)
        };
        // A name alone reads as the words themselves; over a line it is the heavier of the two.
        let name = words(what.name, ink);
        let name = if what.line.is_empty() {
            name
        } else {
            name.font(super::semibold(super::SMALL_FONT))
        };
        if what.keys.is_empty() {
            ui.label(name);
        } else {
            ui.horizontal(|ui| {
                ui.label(name);
                ui.label(words(what.keys, ink.gamma_multiply(KEYS_INK)));
            });
        }
        if !what.line.is_empty() {
            ui.label(words(what.line, ink.gamma_multiply(LINE_INK)));
        }
    });
    response
}

/// Whether a key was pressed while the pointer rested here: nothing shows again until it leaves.
fn hushed(response: &egui::Response) -> bool {
    let kept = egui::Id::NULL.with("description hushed");
    let ctx = &response.ctx;
    let over = response.contains_pointer();
    let key = ctx.input(|input| {
        input
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }))
    });
    if over && key {
        ctx.data_mut(|data| data.insert_temp(kept, response.id));
    }
    let here = ctx.data(|data| data.get_temp::<egui::Id>(kept)) == Some(response.id);
    if here && !over {
        ctx.data_mut(|data| data.remove::<egui::Id>(kept));
    }
    here && over
}

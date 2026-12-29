//! Left-button clicks and drags, read from the raw mouse events.

use crate::egui;

pub(crate) mod typed_ahead;

/// Finds left-button clicks and drags from the raw mouse events.
///
/// egui's own click signal drops a press if the mouse travels 6 points before release, and
/// reports at most one per frame, which loses points clicked quickly while moving to the next.
#[derive(Default)]
pub(crate) struct LeftGestures {
    pub(crate) pressed_at: Option<egui::Pos2>,
    /// The keys held when the last press began, which decide what the click picks: they may be
    /// let go before the frame ends, as in a quick Ctrl+Shift click (#686).
    pub(crate) pressed_with: egui::Modifiers,
}

impl LeftGestures {
    /// Where each press finished in these events began and ended. A press only counts if it
    /// was `inside` the viewport.
    pub(crate) fn take(
        &mut self,
        events: &[egui::Event],
        inside: impl Fn(egui::Pos2) -> bool,
    ) -> Vec<(egui::Pos2, egui::Pos2)> {
        let mut gestures = Vec::new();
        for event in events {
            // Escape cancels the press under way: its release makes no click or box, so the
            // selection stays as it was.
            if let egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                ..
            } = event
            {
                self.pressed_at = None;
                continue;
            }
            if let egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers,
                ..
            } = event
            {
                if *pressed {
                    self.pressed_at = inside(*pos).then_some(*pos);
                    self.pressed_with = *modifiers;
                } else {
                    gestures.extend(self.pressed_at.take().map(|from| (from, *pos)));
                }
            }
        }
        gestures
    }

    /// Forgets the press under way, when its release was taken by a double-click: a box would
    /// otherwise stretch from it to the pointer until the next press (#1003).
    pub(crate) fn drop_press(&mut self) {
        self.pressed_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(at: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn release(at: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    fn escape() -> egui::Event {
        egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: Some(egui::Key::Escape),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn a_press_and_release_make_a_gesture() {
        let (a, b) = (egui::pos2(1.0, 2.0), egui::pos2(30.0, 40.0));
        let mut g = LeftGestures::default();
        assert!(g.take(&[press(a)], |_| true).is_empty());
        assert_eq!(g.take(&[release(b)], |_| true), vec![(a, b)]);
    }

    #[test]
    fn escape_during_a_press_cancels_it() {
        let (a, b) = (egui::pos2(1.0, 2.0), egui::pos2(30.0, 40.0));
        let mut g = LeftGestures::default();
        g.take(&[press(a)], |_| true);
        assert!(g.take(&[escape()], |_| true).is_empty());
        assert!(g.take(&[release(b)], |_| true).is_empty());
    }
}

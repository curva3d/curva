//! Keys typed faster than Curva draws.
//!
//! While a large model redraws, several keys arrive in one frame: `Escape`, `B`, `o`, `x`, or an
//! answer, Enter and the next answer. The command line reads its box once a frame, so the letters
//! after an Enter ran with the answer before it, and those after an Escape were cleared with it.
//! What follows a key that ends an answer therefore waits for the next frame, in order.

use crate::Curva;
use crate::egui::{Context, Event, Key, RawInput};

/// Input held back for the next frame.
#[derive(Default)]
pub(crate) struct TypedAhead(Vec<Event>);

impl TypedAhead {
    /// Puts what waited before the new `events` and holds back what comes after the first key
    /// that ends an answer. Returns whether anything waits.
    fn sort(&mut self, events: &mut Vec<Event>) -> bool {
        if !self.0.is_empty() {
            events.splice(0..0, std::mem::take(&mut self.0));
        }
        let typed = |event: &Event| {
            matches!(
                event,
                Event::Text(_) | Event::Paste(_) | Event::Key { pressed: true, .. }
            )
        };
        let rest = events
            .iter()
            .position(ends_an_answer)
            .and_then(|end| Some(end + 1 + events[end + 1..].iter().position(typed)?));
        if let Some(rest) = rest {
            self.0 = events.split_off(rest);
        }
        !self.0.is_empty()
    }
}

/// Enter, Escape, or the space that answers as Enter does.
fn ends_an_answer(event: &Event) -> bool {
    match event {
        Event::Text(text) => text == " ",
        Event::Key {
            key, pressed: true, ..
        } => matches!(key, Key::Enter | Key::Escape),
        _ => false,
    }
}

impl Curva {
    /// This frame's input, before anything reads it: a window check's own, then the keys that
    /// wait their turn.
    pub(crate) fn sort_input(&mut self, ctx: &Context, input: &mut RawInput) {
        if let Some(checks) = self.startup.ui_checks.as_mut() {
            input.events.extend(checks.due_events());
        }
        if self.frames.typed_ahead.sort(&mut input.events) {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui::Modifiers;

    fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    fn text(words: &str) -> Event {
        Event::Text(words.to_owned())
    }

    /// The frames `events` are spread over when they all arrive in one.
    fn frames(events: Vec<Event>) -> Vec<Vec<Event>> {
        let mut ahead = TypedAhead::default();
        let mut now = events;
        let mut frames = Vec::new();
        while ahead.sort(&mut now) {
            frames.push(std::mem::take(&mut now));
        }
        frames.push(now);
        frames
    }

    #[test]
    fn what_follows_enter_or_escape_waits_for_the_next_frame() {
        let (enter, up) = (key(Key::Enter, true), key(Key::Enter, false));
        let escape = key(Key::Escape, true);
        let all = vec![
            escape.clone(),
            text("l"),
            text("i"),
            enter.clone(),
            up.clone(),
            text("0,0"),
            enter.clone(),
            enter.clone(),
        ];
        let expected = vec![
            vec![escape],
            vec![text("l"), text("i"), enter.clone(), up],
            vec![text("0,0"), enter.clone()],
            vec![enter],
        ];
        assert_eq!(frames(all), expected);
    }

    #[test]
    fn a_space_ends_an_answer_with_its_own_letter() {
        let space = [key(Key::Space, true), text(" ")];
        let all = [&[text("line")][..], &space, &[text("0,0")]].concat();
        let first = [&[text("line")][..], &space].concat();
        assert_eq!(frames(all), vec![first, vec![text("0,0")]]);
    }

    #[test]
    fn ordinary_typing_and_the_mouse_are_left_alone() {
        let all = vec![text("a"), Event::PointerGone, key(Key::Enter, true)];
        assert_eq!(frames(all.clone()), vec![all]);
    }
}

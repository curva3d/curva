//! Keeps a crash's message on the user's computer (release checklist, `docs/releasing.md`).
//!
//! A release build has no console, so a panic used to vanish. The panic message, where it
//! happened and a backtrace now go to `curva.log` in Curva's folder, next to the recovery files,
//! and nowhere else: nothing is sent over the network. The program then behaves as before, since
//! the previous hook still runs.

use std::backtrace::Backtrace;
use std::panic::PanicHookInfo;

/// Adds the crash log to the panic hook. Call once, first thing in `main`.
pub(crate) fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = panic_message(info);
        let place = info
            .location()
            .map_or_else(|| "an unknown place".to_owned(), ToString::to_string);
        crate::notices::append_to_log(&crash_text(&message, &place, &Backtrace::force_capture()));
        previous(info);
    }));
}

/// The text of a panic's message, whichever type the program panicked with.
fn panic_message(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "a panic with no message".to_owned()
    }
}

/// The lines written for one crash: what went wrong, where, and the stack at that moment.
fn crash_text(message: &str, place: &str, backtrace: &Backtrace) -> String {
    format!("Curva crashed at {place}: {message}\n{backtrace}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_written_with_its_message_place_and_stack() {
        let text = crash_text("a model went wrong", "main.rs:9:5", &Backtrace::disabled());
        assert_eq!(
            text,
            "Curva crashed at main.rs:9:5: a model went wrong\ndisabled backtrace"
        );
    }
}

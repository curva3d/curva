//! When Curva cannot draw on this computer (first-user pass, #1494). A graphics driver that is
//! too old, or software drawing that lacks a feature, stops the program before a window shows.
//! Curva then tries the other graphics interfaces, one after another, by starting itself again
//! with `WGPU_BACKEND` set to each in turn. If none draws, a plain message in a system dialog
//! says what to do and where the crash log is. Nothing is drawn by Curva itself for this, since
//! Curva's drawing is what failed.

use curva_commands::{Message, Translations};

/// The environment variable that lists the graphics interfaces already tried, comma separated.
const TRIED: &str = "CURVA_GRAPHICS_TRIED";

/// The graphics interfaces to try after the default fails, in order, for this system.
fn candidates() -> &'static [&'static str] {
    if cfg!(windows) {
        &["dx12", "vulkan", "gl"]
    } else if cfg!(target_os = "macos") {
        &["metal"]
    } else {
        &["vulkan", "gl"]
    }
}

/// Whether a failure's words say the graphics could not be used (rather than a bug elsewhere).
#[must_use]
pub fn is_graphics_failure(words: &str) -> bool {
    let words = words.to_lowercase();
    [
        "wgpu",
        "adapter",
        "surface",
        "device lost",
        "vulkan",
        "opengl",
    ]
    .iter()
    .any(|word| words.contains(word))
}

/// The next graphics interface to try, given those already tried, or `None` when none is left.
/// A user who chose one himself (`WGPU_BACKEND` without `TRIED`) gets no other choice.
#[must_use]
pub fn next_backend(tried: &[String], user_chose: bool) -> Option<&'static str> {
    if user_chose {
        return None;
    }
    candidates()
        .iter()
        .copied()
        .find(|candidate| !tried.iter().any(|t| t == candidate))
}

/// Set once a frame has been drawn: from then on a failure is not a start-up failure, so it is
/// reported as before and never starts another graphics interface.
static FRAME_DRAWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Says that a frame has been drawn (called after each frame's interface is built).
pub fn mark_frame_drawn() {
    FRAME_DRAWN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether a frame has been drawn yet.
#[must_use]
pub fn frame_drawn() -> bool {
    FRAME_DRAWN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Starts Curva again with the next graphics interface and returns its exit code, or `None` when
/// there is nothing left to try, or a frame has already been drawn (the caller then tells the user).
pub fn try_next(words: &str) -> Option<std::process::ExitStatus> {
    if FRAME_DRAWN.load(std::sync::atomic::Ordering::Relaxed) || !is_graphics_failure(words) {
        return None;
    }
    let tried: Vec<String> = std::env::var(TRIED)
        .unwrap_or_default()
        .split(',')
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    let current = std::env::var("WGPU_BACKEND").unwrap_or_else(|_| "default".to_owned());
    let mut tried_now = tried.clone();
    if !tried_now.contains(&current) {
        tried_now.push(current.clone());
    }
    let user_chose = std::env::var_os("WGPU_BACKEND").is_some() && tried.is_empty();
    let next = next_backend(&tried_now, user_chose)?;
    crate::notices::append_to_log(&format!(
        "Curva could not draw with {current}; trying {next} (tried so far: {})",
        tried_now.join(", ")
    ));
    let exe = std::env::current_exe().ok()?;
    let status = crate::quiet_command(exe)
        .args(std::env::args_os().skip(1))
        .env("WGPU_BACKEND", next)
        .env(TRIED, tried_now.join(","))
        .status()
        .ok()?;
    Some(status)
}

/// Tells the user, once, that Curva cannot draw here, and where the crash log is.
pub fn tell_user_it_cannot_draw() {
    let log = crate::recovery::app_folder()
        .map(|folder| folder.join("curva.log").display().to_string())
        .unwrap_or_else(|| "curva.log".to_owned());
    let text = Translations::english().render(&Message::with("startup.graphics_failed", vec![log]));
    // Also on the console and in the log, for a system with no dialog service to show it.
    eprintln!("{text}");
    crate::notices::append_to_log(&format!("Curva cannot draw on this computer: {text}"));
    rfd::MessageDialog::new()
        .set_title("Curva")
        .set_description(text)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graphics_words_are_recognised_and_other_failures_are_not() {
        assert!(is_graphics_failure("wgpu error: Validation Error"));
        assert!(is_graphics_failure("No suitable adapter found"));
        assert!(!is_graphics_failure("index out of bounds"));
    }

    #[test]
    fn the_next_interface_is_one_not_yet_tried_and_a_users_own_choice_is_kept() {
        let first = next_backend(&["default".to_owned()], false);
        assert!(first.is_some());
        let all: Vec<String> = candidates().iter().map(|c| (*c).to_owned()).collect();
        let mut tried = vec!["default".to_owned()];
        tried.extend(all);
        assert_eq!(next_backend(&tried, false), None);
        assert_eq!(next_backend(&[], true), None);
    }
}

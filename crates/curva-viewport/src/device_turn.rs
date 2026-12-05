//! One graphics device of Curva's own at a time (#899).
//!
//! Making and closing graphics devices on several threads at once now and then crashes the card's
//! driver, and the whole program with it: measured on an NVIDIA RTX 3060 (driver 32.0.15.9649,
//! Vulkan), where the crash is always at the same place in the driver. The window makes one device
//! and keeps it; pictures made without a window, and tests, each make one of their own.

use std::cell::Cell;
use std::sync::{Mutex, MutexGuard, PoisonError};

static TURN: Mutex<()> = Mutex::new(());

thread_local! {
    /// Whether this thread has the turn already, so that it can ask again within it.
    static HELD: Cell<bool> = const { Cell::new(false) };
}

/// The turn, given up when dropped. Take it before making a device and keep it until the device
/// is gone: first in a function, so it is dropped last.
#[must_use]
pub(crate) struct Turn {
    /// `None` within a turn this thread had already.
    held: Option<MutexGuard<'static, ()>>,
}

/// Waits for the turn to make graphics devices; at once where this thread has it already.
pub(crate) fn take() -> Turn {
    if HELD.get() {
        return Turn { held: None };
    }
    // A test that failed in its turn leaves nothing half done behind the lock.
    let held = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    HELD.set(true);
    Turn { held: Some(held) }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if self.held.is_some() {
            HELD.set(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Threads take turns, and a thread that has the turn can take it again without waiting.
    #[test]
    fn threads_take_turns_and_one_can_ask_again_in_its_own() {
        static INSIDE: AtomicUsize = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..20 {
                        let _turn = take();
                        assert_eq!(INSIDE.fetch_add(1, Ordering::SeqCst), 0);
                        drop(take());
                        std::thread::yield_now();
                        assert_eq!(INSIDE.fetch_sub(1, Ordering::SeqCst), 1);
                    }
                });
            }
        });
    }
}

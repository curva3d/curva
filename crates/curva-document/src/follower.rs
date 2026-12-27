use crate::Document;

/// What a change calls once it is made: the follower hook gets the ids of the objects the change
/// touched, and returns whether it changed any object, so the history is refreshed. It runs inside
/// the change's own undo step, and never on undo or redo.
pub type FollowerHook = fn(&mut Document, &[u64]) -> bool;

pub(crate) static FOLLOWER_HOOK: std::sync::OnceLock<FollowerHook> = std::sync::OnceLock::new();

/// Sets the follower hook; the first one set stays.
pub fn set_follower_hook(hook: FollowerHook) {
    let _ = FOLLOWER_HOOK.set(hook);
}

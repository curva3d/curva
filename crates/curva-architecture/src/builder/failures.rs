//! The notes on the walls and doors that could not be rebuilt, or whose corners could not be
//! joined: the log lines, and the groups that failed before.

use super::{FAILING, NOT_REBUILT};
use curva_document::log_file;

pub(super) fn report(failed: &[(Vec<u64>, String)]) {
    let now: Vec<u64> = failed
        .iter()
        .flat_map(|(ids, _)| ids.iter().copied())
        .collect();
    let before = FAILING.with(|failing| std::mem::replace(&mut *failing.borrow_mut(), now));
    if let Some(log) = new_failures_log(&before, failed) {
        log_file::say(NOT_REBUILT, Vec::new(), &log);
    }
}

/// The log line for the groups of `failed` that have an object not in `before`, or none when every
/// such group was failing already.
pub(super) fn new_failures_log(before: &[u64], failed: &[(Vec<u64>, String)]) -> Option<String> {
    let lines: Vec<String> = failed
        .iter()
        .filter(|(ids, _)| ids.iter().any(|id| !before.contains(id)))
        .map(|(ids, reason)| format!("objects {ids:?}: {reason}"))
        .collect();
    (!lines.is_empty()).then(|| {
        format!(
            "A wall or door could not be rebuilt and keeps its old copy; {}",
            lines.join("; ")
        )
    })
}

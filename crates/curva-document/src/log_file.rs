//! The log file, `curva.log`: lines a crate writes that the command bar leaves out, such as a type
//! code a DWG reader could not read. The app says once, when it starts, where those lines go; until
//! then a line goes nowhere, as in tests.

/// Where a line for the log file goes, set once when the app starts.
static SINK: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

/// Sets where [`log_line`] writes. Only the first call counts.
pub fn set_log(sink: fn(&str)) {
    let _ = SINK.set(sink);
}

/// Writes a line to the log file (`curva.log`), for detail the command bar leaves out.
pub fn log_line(line: &str) {
    if let Some(sink) = SINK.get() {
        sink(line);
    }
}

thread_local! {
    /// Notices for the command bar, as a catalogue key and its values, waiting to be taken.
    static SAID: std::cell::RefCell<Vec<(&'static str, Vec<String>)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The keys said and not yet settled: a key is said once until [`settle`] clears it.
    static ACTIVE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Says a thing to the user: `key` and `values` go to the command bar, where the app renders them
/// from its text catalogue, and `log` goes to `curva.log`. It is said once while it lasts: a later
/// call with the same key does nothing until [`settle`] clears it. The state is per thread, and
/// the document is rebuilt on the app's interface thread.
pub fn say(key: &'static str, values: Vec<String>, log: &str) {
    let first = ACTIVE.with(|active| {
        let mut active = active.borrow_mut();
        if active.iter().any(|k| k == key) {
            false
        } else {
            active.push(key.to_string());
            true
        }
    });
    if first {
        log_line(log);
        SAID.with(|said| said.borrow_mut().push((key, values)));
    }
}

/// Ends the saying of `key`, so that a later [`say`] of it shows again.
pub fn settle(key: &str) {
    ACTIVE.with(|active| active.borrow_mut().retain(|k| k != key));
}

/// The notices [`say`] queued since the last call, oldest first.
pub fn take_said() -> Vec<(&'static str, Vec<String>)> {
    SAID.with(|said| std::mem::take(&mut *said.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_said_key_is_queued_once_until_it_is_settled() {
        say("test.key", vec!["1".into()], "first");
        say("test.key", vec!["2".into()], "again");
        assert_eq!(take_said(), vec![("test.key", vec!["1".to_string()])]);
        settle("test.key");
        say("test.key", vec!["3".into()], "later");
        assert_eq!(take_said(), vec![("test.key", vec!["3".to_string()])]);
        settle("test.key");
    }
}

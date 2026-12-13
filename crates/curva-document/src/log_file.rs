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
    /// Notices for the command bar, as a catalogue key and its values, waiting to be taken. Per
    /// thread: the document is rebuilt on the app's interface thread, which takes them.
    static SAID: std::cell::RefCell<Vec<(&'static str, Vec<String>)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Says a thing to the user: `key` and `values` are queued for the command bar, where the app
/// renders them from its text catalogue, and `log` goes to `curva.log`. Whether to say it at all
/// is the caller's decision.
pub fn say(key: &'static str, values: Vec<String>, log: &str) {
    log_line(log);
    SAID.with(|said| said.borrow_mut().push((key, values)));
}

/// The notices [`say`] queued since the last call, oldest first.
pub fn take_said() -> Vec<(&'static str, Vec<String>)> {
    SAID.with(|said| std::mem::take(&mut *said.borrow_mut()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_said_key_is_queued_and_taken_once() {
        say("test.key", vec!["1".into()], "first");
        assert_eq!(take_said(), vec![("test.key", vec!["1".to_string()])]);
        assert!(take_said().is_empty());
    }
}

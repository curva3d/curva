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

/// Lines said to the user, waiting for the app to show them in the command bar.
static SAID: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Writes a line to the log file and queues it for the command bar, for a thing the user should
/// see, such as a group of walls that could not be built.
pub fn say(line: &str) {
    log_line(line);
    if let Ok(mut queue) = SAID.lock() {
        queue.push(line.to_string());
    }
}

/// The lines [`say`] queued since the last call, oldest first.
pub fn take_said() -> Vec<String> {
    SAID.lock()
        .map(|mut queue| std::mem::take(&mut *queue))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_said_line_is_queued_once_and_taken_once() {
        say("a wall could not be built");
        assert_eq!(take_said(), vec!["a wall could not be built".to_string()]);
        assert!(take_said().is_empty());
    }
}

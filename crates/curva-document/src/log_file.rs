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

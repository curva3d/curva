//! A log of how long each frame and each view takes to draw, for finding pauses such as the first
//! preview's (#699): off unless `CURVA_FRAME_LOG` is set. `1` writes to `curva-frame-log.txt` in
//! the system's temporary folder; any other value names the file. Each window frame starts a line
//! with the time since the last frame began, so a pause outside drawing (in a command, the kernel
//! or the interface) shows there; each view then gives the time in Bevy's update, how many
//! pipelines Bevy made in it, and the time for Curva's own lines.

use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

struct Log {
    file: std::fs::File,
    frame: Option<u64>,
    began: Instant,
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Whether the log is on, decided once from `CURVA_FRAME_LOG`.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let Some(path) = path() else {
            return false;
        };
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path);
        let Ok(mut file) = file else {
            return false;
        };
        let _ = writeln!(file, "Curva frame log, {:?}", std::time::SystemTime::now());
        if let Ok(mut log) = LOG.lock() {
            *log = Some(Log {
                file,
                frame: None,
                began: Instant::now(),
            });
        }
        true
    })
}

/// Where the log goes, if it is on.
fn path() -> Option<std::path::PathBuf> {
    path_for(&std::env::var("CURVA_FRAME_LOG").ok()?)
}

/// Where the log goes for `CURVA_FRAME_LOG` set to `value`, if anywhere.
fn path_for(value: &str) -> Option<std::path::PathBuf> {
    match value.trim() {
        "" | "0" => None,
        "1" => Some(std::env::temp_dir().join("curva-frame-log.txt")),
        named => Some(named.into()),
    }
}

/// Notes view `slot`, drawn in window frame `frame`: `bevy` spent in Bevy's update, in which it
/// made `pipelines` new pipelines, and `lines` on Curva's own lines.
pub(crate) fn note(frame: u64, slot: usize, (bevy, pipelines): (Duration, usize), lines: Duration) {
    let Ok(mut guard) = LOG.lock() else {
        return;
    };
    let Some(log) = guard.as_mut() else {
        return;
    };
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    if log.frame != Some(frame) {
        let now = Instant::now();
        let gap = now - log.began;
        log.began = now;
        log.frame = Some(frame);
        let _ = writeln!(log.file, "frame {frame}: {:.1} ms since the last", ms(gap));
    }
    let _ = writeln!(
        log.file,
        "  view {slot}: Bevy {:.1} ms ({pipelines} new pipelines), lines {:.1} ms",
        ms(bevy),
        ms(lines)
    );
}

#[cfg(test)]
mod tests {
    use super::path_for;

    #[test]
    fn the_setting_names_the_log_or_turns_it_off() {
        assert_eq!(path_for(""), None);
        assert_eq!(path_for("0"), None);
        assert_eq!(
            path_for("1"),
            Some(std::env::temp_dir().join("curva-frame-log.txt"))
        );
        assert_eq!(path_for(" E:/log.txt "), Some("E:/log.txt".into()));
    }
}

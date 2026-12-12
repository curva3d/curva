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

/// A gap between frames long enough to call out.
const LONG_GAP: Duration = Duration::from_secs(1);

/// `time` as a date and time in UTC, `2026-11-30 10:18:05 UTC`.
fn utc(time: std::time::SystemTime) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let (days, of_day) = (seconds / 86_400, seconds % 86_400);
    // Days to a civil date: Howard Hinnant's `civil_from_days`, for days after 1970.
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60
    )
}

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
        let _ = writeln!(
            file,
            "Curva frame log, started {}",
            utc(std::time::SystemTime::now())
        );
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
        // The window draws only when something changes, so a long gap is most often time left
        // untouched; the drawing cannot tell that from the app being stuck before it drew.
        let note = if gap > LONG_GAP {
            " (long gap: idle, or stuck before drawing)"
        } else {
            ""
        };
        let _ = writeln!(
            log.file,
            "frame {frame}: {:.1} ms since the last{note}",
            ms(gap)
        );
    }
    let _ = writeln!(
        log.file,
        "  view {slot}: Bevy {:.1} ms ({pipelines} new pipelines), lines {:.1} ms",
        ms(bevy),
        ms(lines)
    );
}

/// The line the frame log gets when Bevy stops drawing, with why (#1028), so a run's log shows
/// where its views stopped as well as `curva.log`.
pub(crate) fn failure_line(reason: &str) -> String {
    format!("Bevy stopped drawing: {reason}")
}

/// Notes in the frame log that Bevy stopped drawing, for `reason`, if the log is on.
pub(crate) fn failed(reason: &str) {
    if !on() {
        return;
    }
    let Ok(mut guard) = LOG.lock() else {
        return;
    };
    if let Some(log) = guard.as_mut() {
        let _ = writeln!(log.file, "{}", failure_line(reason));
    }
}

#[cfg(test)]
mod tests {
    use super::{path_for, utc};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn the_start_reads_as_a_date_and_time() {
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01 00:00:00 UTC");
        // 20,787 days after 1970 began, and 10:18:05.
        let at = UNIX_EPOCH + Duration::from_secs(20_787 * 86_400 + 10 * 3600 + 18 * 60 + 5);
        assert_eq!(utc(at), "2026-11-30 10:18:05 UTC");
        let leap = UNIX_EPOCH + Duration::from_secs(19_416 * 86_400 + 86_399);
        assert_eq!(utc(leap), "2023-02-28 23:59:59 UTC");
    }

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

#[cfg(test)]
mod failure_tests {
    #[test]
    fn a_failure_is_written_with_its_reason() {
        assert_eq!(
            super::failure_line("Validation: refused"),
            "Bevy stopped drawing: Validation: refused"
        );
    }
}

//! The files opened or saved last, newest first, for the card on an empty model (spec
//! `ui-frame.md`, step 11). The list is a file beside the settings and stays on the computer.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// How many files are kept.
const MOST: usize = 12;

/// A file, and when it was last opened or saved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    /// Where it is.
    pub path: PathBuf,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// The list, as it is saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RecentFiles(Vec<Recent>);

impl RecentFiles {
    /// The list saved in `file`, or an empty one.
    #[must_use]
    pub fn load(file: &Path) -> Self {
        std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Saves the list to `file`.
    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(file, text)
    }

    /// Puts `path` first, as opened at `at`; it stands in the list once.
    pub fn add(&mut self, path: &Path, at: i64) {
        self.remove(path);
        let path = path.to_path_buf();
        self.0.insert(0, Recent { path, at });
        self.0.truncate(MOST);
    }

    /// Takes `path` out, as when the file is no longer there.
    pub fn remove(&mut self, path: &Path) {
        self.0.retain(|recent| recent.path != path);
    }

    /// The files, newest first.
    #[must_use]
    pub fn files(&self) -> &[Recent] {
        &self.0
    }
}

/// Where the list is kept.
#[must_use]
pub fn file() -> Option<PathBuf> {
    Some(crate::recovery::app_folder()?.join("recent.json"))
}

/// How a day is said beside today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Day {
    /// The same day.
    Today,
    /// The day before.
    Yesterday,
    /// An earlier day: "18 Dec", with the year when it is another one.
    On(String),
}

/// The day of `at`, in seconds since 1970, where `now` is.
#[must_use]
pub fn day(at: i64, now: &jiff::Zoned) -> Day {
    let Ok(at) = jiff::Timestamp::from_second(at) else {
        return Day::On(String::new());
    };
    let date = at.to_zoned(now.time_zone().clone()).date();
    let today = now.date();
    if date == today {
        Day::Today
    } else if today.yesterday().is_ok_and(|yesterday| yesterday == date) {
        Day::Yesterday
    } else if date.year() == today.year() {
        Day::On(date.strftime("%-d %b").to_string())
    } else {
        Day::On(date.strftime("%-d %b %Y").to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_is_first_and_each_stands_there_once() {
        let mut recent = RecentFiles::default();
        for n in 0..20 {
            recent.add(Path::new(&format!("{n}.curva")), n);
        }
        assert_eq!(recent.files().len(), MOST);
        recent.add(Path::new("15.curva"), 30);
        assert_eq!(recent.files()[0].path, Path::new("15.curva"));
        assert_eq!(recent.files().len(), MOST);
        recent.remove(Path::new("15.curva"));
        assert_eq!(recent.files()[0].path, Path::new("19.curva"));
    }

    #[test]
    fn the_list_reads_back_and_a_broken_one_is_empty() {
        let folder = std::env::temp_dir().join(format!("curva-recent-{}", std::process::id()));
        let file = folder.join("recent.json");
        let mut recent = RecentFiles::default();
        recent.add(Path::new("house.curva"), 5);
        recent.save(&file).unwrap();
        assert_eq!(RecentFiles::load(&file), recent);
        std::fs::write(&file, "not a list").unwrap();
        assert_eq!(RecentFiles::load(&file), RecentFiles::default());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn days_are_said_as_people_do() {
        let zoned = |text: &str| text.parse::<jiff::Zoned>().unwrap();
        let now = zoned("2026-12-22T00:30:00+08:00[Asia/Singapore]");
        let at = |text: &str| day(zoned(text).timestamp().as_second(), &now);
        assert_eq!(at("2026-12-22T00:10:00+08:00[Asia/Singapore]"), Day::Today);
        assert_eq!(
            at("2026-12-21T23:50:00+08:00[Asia/Singapore]"),
            Day::Yesterday
        );
        let earlier = at("2026-12-18T09:00:00+08:00[Asia/Singapore]");
        assert_eq!(earlier, Day::On("18 Dec".to_owned()));
        let before = at("2025-03-02T09:00:00+08:00[Asia/Singapore]");
        assert_eq!(before, Day::On("2 Mar 2025".to_owned()));
    }
}

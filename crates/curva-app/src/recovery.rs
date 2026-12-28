//! Autosave and recovery, as in Rhino: every few minutes, and only if the model changed, a copy
//! goes to a recovery file in the user's app-data folder, never over the user's own file. A
//! normal close deletes it, so a recovery file found at start means Curva did not close
//! normally, and the user is offered it back.

use curva_document::{Document, State};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often a changed model is saved to the recovery file.
pub const INTERVAL: Duration = crate::ui_kit::RECOVERY_INTERVAL;
const EXTENSION: &str = "curva";
/// Beside each recovery file, the file the model was saved to, if any, so a restored model
/// saves back to it.
const SOURCE_EXTENSION: &str = "source";

/// The folder recovery files go in, inside [`app_folder`].
#[must_use]
pub fn folder() -> Option<PathBuf> {
    Some(app_folder()?.join("recovery"))
}

/// The folder `--ui-checks` keeps all of its per-user files in, so the owner's are never read.
static CHECKS_FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Sends everything Curva keeps per user (layout, settings, recovery, its log) to `folder`.
pub fn use_checks_folder(folder: PathBuf) {
    let _ = CHECKS_FOLDER.set(folder);
}

/// Curva's own folder in the user's app data, for what Curva keeps per user.
#[must_use]
pub fn app_folder() -> Option<PathBuf> {
    if let Some(folder) = CHECKS_FOLDER.get() {
        return Some(folder.clone());
    }
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::home_dir().map(|home| home.join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::home_dir().map(|home| home.join(".local").join("share")))
    };
    Some(base?.join("Curva"))
}

/// Keeps one running Curva's recovery file up to date.
pub struct Autosave {
    file: PathBuf,
    /// The model as last written, or as it started, so an unchanged model is not written.
    written: State,
    last: Instant,
}

impl Autosave {
    /// Autosave into `folder`, under a name of this process's own so that two Curvas running at
    /// once do not overwrite each other. `doc` is the model as it starts.
    #[must_use]
    pub fn new(folder: &Path, doc: &Document, now: Instant) -> Self {
        Self {
            file: folder.join(format!("autosave-{}.{EXTENSION}", std::process::id())),
            written: doc.state().clone(),
            last: now,
        }
    }

    /// Writes the recovery file if the interval has passed and the model changed since it was
    /// last written. Returns whether it wrote.
    pub fn tick(&mut self, doc: &Document, now: Instant) -> bool {
        if now.duration_since(self.last) < INTERVAL {
            return false;
        }
        self.last = now;
        if doc.state() == &self.written {
            return false;
        }
        self.write(doc)
    }

    /// How long until the next [`Self::tick`] may write, or `None` when nothing waits to be saved.
    /// The window draws only when something happens, so it has to be asked to come back by then.
    #[must_use]
    pub fn due_in(&self, doc: &Document, now: Instant) -> Option<Duration> {
        doc.unsaved_changes()
            .then(|| INTERVAL.saturating_sub(now.duration_since(self.last)))
    }

    /// Writes the recovery file now, whatever the interval, if the model differs from the last
    /// copy. Used when a recovered model replaces the one on screen, so it is safe before the old
    /// recovery file is deleted.
    pub fn write_now(&mut self, doc: &Document) -> bool {
        self.last = Instant::now();
        self.write(doc)
    }

    fn write(&mut self, doc: &Document) -> bool {
        if let Some(folder) = self.file.parent() {
            // A folder that cannot be made leaves the write below to fail, which is reported
            // as not written; autosave never stops the user working.
            let _ = std::fs::create_dir_all(folder);
        }
        if doc.write_copy(&self.file).is_err() {
            return false;
        }
        let source = self.file.with_extension(SOURCE_EXTENSION);
        let _ = match doc.path() {
            Some(path) => std::fs::write(&source, path.to_string_lossy().as_bytes()),
            None => std::fs::remove_file(&source),
        };
        self.written = doc.state().clone();
        true
    }

    /// Deletes the recovery file, on a normal close.
    pub fn finish(&self) {
        let _ = std::fs::remove_file(&self.file);
        let _ = std::fs::remove_file(self.file.with_extension(SOURCE_EXTENSION));
    }
}

/// A recovery file left by a Curva that did not close normally: the newest, if several.
#[must_use]
pub fn left_behind(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|path| Some((std::fs::metadata(&path).ok()?.modified().ok()?, path)))
        .max_by_key(|(modified, _)| *modified)
        .map(|(_, path)| path)
}

/// Opens a recovery file as the model it was made from, saving back to that model's own file.
/// The file is kept: the caller deletes it with [`discard`] only once the running Curva has
/// written the restored model to its own recovery file, so a crash in between loses nothing.
pub fn restore(file: &Path) -> Result<Document, String> {
    let mut doc = Document::open(file).map_err(|error| error.0)?;
    let source = file.with_extension(SOURCE_EXTENSION);
    let original = std::fs::read_to_string(&source).ok().map(PathBuf::from);
    doc.set_path(original);
    Ok(doc)
}

/// Deletes a recovery file the user chose not to restore.
pub fn discard(file: &Path) {
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_file(file.with_extension(SOURCE_EXTENSION));
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("curva-recovery-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// Five minutes, as the autosave has always been: 5 x 60 seconds.
    #[test]
    fn the_recovery_copy_is_taken_every_five_minutes() {
        assert_eq!(INTERVAL, Duration::from_secs(300));
    }

    #[test]
    fn writes_only_after_the_interval_and_only_when_changed() {
        let folder = scratch("tick");
        let mut doc = Document::default();
        let start = Instant::now();
        let mut autosave = Autosave::new(&folder, &doc, start);
        // Unchanged: nothing written even when the interval has passed.
        assert!(!autosave.tick(&doc, start + INTERVAL));
        assert!(left_behind(&folder).is_none());
        doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        // Changed, but too soon.
        assert!(!autosave.tick(&doc, start + INTERVAL + Duration::from_secs(1)));
        // Changed, and the interval has passed again.
        assert!(autosave.tick(&doc, start + INTERVAL * 2 + Duration::from_secs(1)));
        assert!(left_behind(&folder).is_some());
        autosave.finish();
        assert!(left_behind(&folder).is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_idle_window_is_asked_back_for_the_next_autosave_while_changes_wait() {
        let folder = scratch("due");
        let mut doc = Document::default();
        let start = Instant::now();
        let mut autosave = Autosave::new(&folder, &doc, start);
        assert_eq!(autosave.due_in(&doc, start), None, "nothing to save");
        doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let later = start + INTERVAL / 4;
        assert_eq!(autosave.due_in(&doc, later), Some(INTERVAL / 4 * 3));
        let due = later + autosave.due_in(&doc, later).unwrap();
        assert!(autosave.tick(&doc, due), "it writes when it was asked back");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn restoring_brings_the_same_objects_back_saving_to_the_original_file() {
        let folder = scratch("restore");
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        let original = folder.join("model.curva");
        std::fs::create_dir_all(&folder).unwrap();
        doc.save(&original).unwrap();
        doc.add(Curve::circle([0.0; 3], 2.0).unwrap());
        let start = Instant::now();
        let mut autosave = Autosave::new(&folder.join("recovery"), &Document::default(), start);
        assert!(autosave.tick(&doc, start + INTERVAL));
        let found = left_behind(&folder.join("recovery")).unwrap();
        let restored = restore(&found).unwrap();
        assert_eq!(restored.state().objects, doc.state().objects);
        assert_eq!(restored.path(), Some(original.as_path()));
        // Restoring keeps the recovery file until the caller has saved the model afresh.
        assert!(found.exists());
        discard(&found);
        assert!(left_behind(&folder.join("recovery")).is_none());
        let _ = std::fs::remove_dir_all(&folder);
    }

    const CHILD_STEPS: usize = 150;

    /// One deterministic edit per step: a line, a circle, or the removal of an earlier object.
    fn step(doc: &mut Document, k: usize, added: &mut Vec<u64>) {
        let x = k as f64;
        match k % 3 {
            0 => added.push(doc.add(Curve::line([x, 0.0, 0.0], [x, 1.0 + x % 7.0, 0.0]).unwrap())),
            1 => added.push(doc.add(Curve::circle([x, 0.0, 0.0], 1.0 + x % 5.0).unwrap())),
            _ => {
                if added.len() >= 2 {
                    let id = added.remove(added.len() - 2);
                    doc.remove(&[id]);
                }
            }
        }
    }

    /// The model after `steps` edits, starting from one line.
    fn model_after(steps: usize) -> Document {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let mut added = Vec::new();
        for k in 0..steps {
            step(&mut doc, k, &mut added);
        }
        doc
    }

    /// The session the killed child runs: it saves the original, then autosaves after each edit
    /// and reports each completed autosave on its output, until it is killed.
    fn child_session(folder: &Path) {
        let mut doc = model_after(0);
        doc.save(&folder.join("model.curva")).unwrap();
        let mut autosave = Autosave::new(&folder.join("recovery"), &doc, Instant::now());
        let mut added = Vec::new();
        for k in 0..CHILD_STEPS {
            step(&mut doc, k, &mut added);
            autosave.write_now(&doc);
            println!("saved {}", k + 1);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// A killed session comes back as exactly one of its complete autosaves, never a mix, and
    /// the original file is untouched. The parent starts this test again as the child (through
    /// the environment variable) and kills it at a seeded moment, 12 times.
    #[test]
    fn a_killed_session_recovers_to_a_complete_autosave() {
        if let Some(folder) = std::env::var_os("CURVA_RECOVERY_CHILD") {
            child_session(Path::new(&folder));
            return;
        }
        use std::io::{BufRead, BufReader};
        use std::process::{Command, Stdio};
        let exe = std::env::current_exe().unwrap();
        for trial in 0..12u64 {
            let folder = scratch(&format!("kill-{trial}"));
            std::fs::create_dir_all(&folder).unwrap();
            let mut rng = trial.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let mut next = |n: u64| {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                rng % n
            };
            let kill_after = 1 + next(CHILD_STEPS as u64 - 1) as usize;
            let delay = next(15);
            let mut child = Command::new(&exe)
                .args([
                    "--exact",
                    "recovery::tests::a_killed_session_recovers_to_a_complete_autosave",
                    "--nocapture",
                ])
                .env("CURVA_RECOVERY_CHILD", &folder)
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
            let original = folder.join("model.curva");
            let mut last = 0;
            let mut before = None;
            for line in lines.by_ref() {
                let line = line.unwrap();
                let Some(n) = line.strip_prefix("saved ") else {
                    continue;
                };
                last = n.parse::<usize>().unwrap();
                if before.is_none() {
                    before = Some(std::fs::read(&original).unwrap());
                }
                if last >= kill_after {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(delay));
            child.kill().unwrap();
            let _ = child.wait();
            drop(lines);

            let found = left_behind(&folder.join("recovery"))
                .unwrap_or_else(|| panic!("trial {trial}: no recovery file after the kill"));
            let restored = restore(&found).unwrap();
            let matched = (last..=CHILD_STEPS)
                .find(|&n| model_after(n).state().objects == restored.state().objects);
            assert!(
                matched.is_some(),
                "trial {trial}: recovered model matches no autosave from step {last} on"
            );
            assert_eq!(
                std::fs::read(&original).unwrap(),
                before.unwrap(),
                "trial {trial}: the original file changed"
            );
            let _ = std::fs::remove_dir_all(&folder);
        }
    }
}

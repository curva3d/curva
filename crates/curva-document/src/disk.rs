//! Whether the file on disk is still the one Curva last read or wrote. A file changed by another
//! window or program since then must not be overwritten without asking.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::SystemTime;

/// What Curva knows of a model file at the moment it read or wrote it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
    hash: u64,
}

/// How the file on disk compares with the stamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskState {
    /// The same file as the one Curva has (a touched date alone does not count).
    Same,
    /// Its contents differ from the file Curva has.
    Changed,
    /// It is gone, or cannot be read.
    Missing,
}

impl Stamp {
    /// The stamp of the file as it is now, or `None` if it cannot be read.
    #[must_use]
    pub fn of_file(path: &Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        let meta = std::fs::metadata(path).ok()?;
        Some(Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            hash: hash_of(&bytes),
        })
    }

    /// Compares the file at `path` with this stamp. Size and time first; the contents are read
    /// only when those differ, so an unchanged file is not read again on every save.
    #[must_use]
    pub fn compare(&self, path: &Path) -> DiskState {
        let Ok(meta) = std::fs::metadata(path) else {
            return DiskState::Missing;
        };
        if meta.len() == self.len && meta.modified().ok() == self.modified {
            return DiskState::Same;
        }
        match std::fs::read(path) {
            Ok(bytes) if hash_of(&bytes) == self.hash => DiskState::Same,
            Ok(_) => DiskState::Changed,
            Err(_) => DiskState::Missing,
        }
    }
}

fn hash_of(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

impl crate::Document {
    /// Whether the file this model was read from or saved to is still as Curva last left it.
    /// `None` for a model that has no file yet, or whose file was never read.
    #[must_use]
    pub fn disk_state(&self) -> Option<DiskState> {
        let (path, stamp) = (self.path()?, self.disk.as_ref()?);
        Some(stamp.compare(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("curva-disk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn an_unchanged_file_is_the_same_and_a_changed_one_is_not() {
        let folder = scratch("changed");
        let path = folder.join("model.curva");
        std::fs::write(&path, b"first").unwrap();
        let stamp = Stamp::of_file(&path).unwrap();
        assert_eq!(stamp.compare(&path), DiskState::Same);
        std::fs::write(&path, b"second, longer").unwrap();
        assert_eq!(stamp.compare(&path), DiskState::Changed);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_touched_file_with_the_same_contents_is_the_same() {
        let folder = scratch("touched");
        let path = folder.join("model.curva");
        std::fs::write(&path, b"same bytes").unwrap();
        let stamp = Stamp::of_file(&path).unwrap();
        // Rewrite the same bytes: the time moves on, the contents do not.
        std::fs::write(&path, b"same bytes").unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert_eq!(stamp.compare(&path), DiskState::Same);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_missing_file_is_missing() {
        let folder = scratch("missing");
        let path = folder.join("gone.curva");
        std::fs::write(&path, b"here").unwrap();
        let stamp = Stamp::of_file(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(stamp.compare(&path), DiskState::Missing);
        let _ = std::fs::remove_dir_all(&folder);
    }
}

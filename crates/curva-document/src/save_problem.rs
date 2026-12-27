//! Why a save failed, in words the user can act on: a full disk, a read-only folder, a file
//! another program has open, a network folder that has gone away.

use crate::FileError;

/// The message keys for a save that failed for a reason the user can act on: the text of the
/// `FileError` is one of these, and the command bar shows the matching message.
pub const SAVE_DISK_FULL: &str = "error.save_disk_full";
/// The folder does not let Curva write to it.
pub const SAVE_READ_ONLY: &str = "error.save_read_only";
/// Another program has the file open.
pub const SAVE_IN_USE: &str = "error.save_in_use";
/// The network folder the file is in has gone away.
pub const SAVE_NETWORK_LOST: &str = "error.save_network_lost";

/// The key of the message for a save that failed as `error` says, or `None` when the reason is
/// not one the user can act on (the error's own words are shown then).
#[must_use]
pub fn save_problem_key(error: &std::io::Error) -> Option<&'static str> {
    use std::io::ErrorKind;
    // Windows error codes: 39 and 112 are a full disk; 32 and 33 a file in use; 53, 64 and 67 a
    // network path that is gone. Other systems use these numbers for other things.
    #[cfg(windows)]
    match error.raw_os_error() {
        Some(39 | 112) => return Some(SAVE_DISK_FULL),
        Some(32 | 33) => return Some(SAVE_IN_USE),
        Some(53 | 64 | 67) => return Some(SAVE_NETWORK_LOST),
        _ => {}
    }
    match error.kind() {
        ErrorKind::StorageFull => Some(SAVE_DISK_FULL),
        ErrorKind::ReadOnlyFilesystem | ErrorKind::PermissionDenied => Some(SAVE_READ_ONLY),
        ErrorKind::NotConnected
        | ErrorKind::ConnectionAborted
        | ErrorKind::ConnectionReset
        | ErrorKind::TimedOut => Some(SAVE_NETWORK_LOST),
        _ => None,
    }
}

/// A save's failure as a `FileError`: the key of its message, or the error's own words.
pub(crate) fn save_failure(error: &std::io::Error) -> FileError {
    FileError(save_problem_key(error).map_or_else(|| error.to_string(), str::to_owned))
}

#[cfg(test)]
mod save_problem_tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_full_disk_read_only_folder_locked_file_or_lost_network_says_so() {
        assert_eq!(
            save_problem_key(&Error::from(ErrorKind::StorageFull)),
            Some(SAVE_DISK_FULL)
        );
        #[cfg(windows)]
        {
            assert_eq!(
                save_problem_key(&Error::from_raw_os_error(112)),
                Some(SAVE_DISK_FULL)
            );
            assert_eq!(
                save_problem_key(&Error::from_raw_os_error(32)),
                Some(SAVE_IN_USE)
            );
            assert_eq!(
                save_problem_key(&Error::from_raw_os_error(53)),
                Some(SAVE_NETWORK_LOST)
            );
        }
        assert_eq!(
            save_problem_key(&Error::from(ErrorKind::PermissionDenied)),
            Some(SAVE_READ_ONLY)
        );
        assert_eq!(
            save_problem_key(&Error::from(ErrorKind::ConnectionAborted)),
            Some(SAVE_NETWORK_LOST)
        );
    }

    #[test]
    fn any_other_failure_keeps_its_own_words() {
        assert_eq!(save_problem_key(&Error::from(ErrorKind::NotFound)), None);
        assert_eq!(
            save_failure(&Error::from(ErrorKind::NotFound)).0,
            Error::from(ErrorKind::NotFound).to_string()
        );
    }
}

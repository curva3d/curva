//! Writing the zip package that holds a model: the JSON written and flushed to the disk, so
//! a power cut after the rename cannot leave a file of zeros where the model was.

use crate::MODEL_ENTRY;
use std::io;
use std::path::Path;

/// Writes the zip package holding `json` to `path` and flushes it to the disk itself. Without the
/// flush a power cut after the rename can leave a file of zeros where the model was. The error
/// keeps its kind, so the caller can say what went wrong (a full disk, a folder that is locked).
pub(crate) fn write(path: &Path, json: &[u8]) -> io::Result<()> {
    let file = std::fs::File::create(path)?;
    let mut package = zip::ZipWriter::new(io::BufWriter::new(file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(1));
    package
        .start_file(MODEL_ENTRY, options)
        .map_err(zip_error)?;
    io::Write::write_all(&mut package, json)?;
    let mut written = package.finish().map_err(zip_error)?;
    io::Write::flush(&mut written)?;
    let file = written.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()
}

/// The input-output error inside a zip error, or the zip error's words for any other kind.
fn zip_error(error: zip::result::ZipError) -> io::Error {
    match error {
        zip::result::ZipError::Io(error) => error,
        other => io::Error::other(other.to_string()),
    }
}

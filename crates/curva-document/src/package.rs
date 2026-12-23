//! Writing the zip package that holds a model: the JSON written and flushed to the disk, so
//! a power cut after the rename cannot leave a file of zeros where the model was.

use crate::{FileError, MODEL_ENTRY};
use std::path::Path;

/// Writes the zip package holding `json` to `path` and flushes it to the disk itself. Without the
/// flush a power cut after the rename can leave a file of zeros where the model was.
pub(crate) fn write(path: &Path, json: &[u8]) -> Result<(), FileError> {
    let failed = |e: &dyn std::fmt::Display| FileError(e.to_string());
    let file = std::fs::File::create(path).map_err(|e| failed(&e))?;
    let mut package = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(1));
    package
        .start_file(MODEL_ENTRY, options)
        .map_err(|e| failed(&e))?;
    std::io::Write::write_all(&mut package, json).map_err(|e| failed(&e))?;
    let mut written = package.finish().map_err(|e| failed(&e))?;
    std::io::Write::flush(&mut written).map_err(|e| failed(&e))?;
    let file = written.into_inner().map_err(|e| failed(&e.error()))?;
    file.sync_all().map_err(|e| failed(&e))
}

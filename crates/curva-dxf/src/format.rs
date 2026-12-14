//! AutoCAD's `.dxf` and `.dwg` files on Curva's list of formats (spec
//! `docs/specs/file-formats.md` §3): opened as a new model, imported into the open one, and
//! exported whole or only the chosen objects. Moved unchanged from the file commands.

use curva_document::Document;
use curva_document::formats::{Done, Format as Listed};
use std::path::Path;

/// Which of the two files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// AutoCAD's text exchange file.
    Dxf,
    /// AutoCAD's own drawing file.
    Dwg,
}

impl Format {
    /// The format a file name's extension names, if either.
    #[must_use]
    pub fn of(path: &std::path::Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "dxf" => Some(Self::Dxf),
            "dwg" => Some(Self::Dwg),
            _ => None,
        }
    }
}

/// `.dxf` files, as the list holds them.
#[must_use]
pub fn dxf() -> Listed {
    Listed {
        open: Some(|path, shown, _| open(path, shown, Format::Dxf)),
        import: Some(|doc, path, shown| import(doc, path, shown, Format::Dxf)),
        export: Some(|doc, only, path, shown| export(doc, only, path, shown, Format::Dxf)),
        ..Listed::new("files.dxf", &["dxf"])
    }
}

/// `.dwg` files, as the list holds them.
#[must_use]
pub fn dwg() -> Listed {
    Listed {
        open: Some(|path, shown, _| open(path, shown, Format::Dwg)),
        import: Some(|doc, path, shown| import(doc, path, shown, Format::Dwg)),
        export: Some(|doc, only, path, shown| export(doc, only, path, shown, Format::Dwg)),
        ..Listed::new("files.dwg", &["dwg"])
    }
}

/// A `.dxf` or `.dwg` file as a new model, unsaved, named after the file, as `.3dm` files open.
fn open(path: &Path, shown: &str, format: Format) -> Result<(Document, Done), String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let drawing = read_file(&data, format, shown)?;
    let mut doc = Document::default();
    let report = crate::import(&drawing.cad, &mut doc);
    let beside = path.with_extension("curva");
    doc.set_path((!beside.exists()).then_some(beside));
    let done = finished(true, shown, report.summary(), drawing.lost.as_ref());
    Ok((doc, done))
}

fn import(doc: &mut Document, path: &Path, shown: &str, format: Format) -> Result<Done, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    let drawing = read_file(&data, format, shown)?;
    let report = crate::import(&drawing.cad, doc);
    Ok(finished(
        false,
        shown,
        report.summary(),
        drawing.lost.as_ref(),
    ))
}

/// Reads a DXF or DWG for `open` or `import`. Records a failsafe read left out go to the log with
/// their type codes. A DWG the reader refuses is given the key of its plain message, and the
/// reader's own words go to the log.
fn read_file(data: &[u8], format: Format, shown: &str) -> Result<crate::Drawing, String> {
    match crate::read_drawing(data, format) {
        Ok(drawing) => {
            if let Some(lost) = &drawing.lost {
                curva_document::log_file::log_line(&lost_line(shown, lost, true));
            }
            Ok(drawing)
        }
        Err(crate::ReadFailure::NothingRead(lost)) => {
            curva_document::log_file::log_line(&lost_line(shown, &lost, false));
            Err(crate::NOTHING_READ.to_owned())
        }
        Err(crate::ReadFailure::Refused { key, reader }) => {
            let line = format!("DWG {shown}: the reader refused it: {reader}");
            curva_document::log_file::log_line(&line);
            Err(key.to_owned())
        }
        Err(crate::ReadFailure::Other(error)) => Err(error),
    }
}

/// The model, or the objects in `only`, written to a `.dxf` or `.dwg` file, through a partial
/// file so a failed write never leaves half a drawing.
fn export(
    doc: &Document,
    only: Option<&[u64]>,
    path: &Path,
    shown: &str,
    format: Format,
) -> Result<Done, String> {
    let (bytes, report) = crate::export(doc, only, format)?;
    let partial = path.with_extension("partial");
    std::fs::write(&partial, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, path).map_err(|e| e.to_string())?;
    Ok(Done {
        key: "done.export_cad",
        args: vec![shown.to_owned(), report.summary()],
    })
}

/// What `open` or `import` reports: the summary, and when records were left out, a sentence
/// saying so, with the count. Nothing is left out, the plain message is kept.
fn finished(opened: bool, shown: &str, summary: String, lost: Option<&crate::LostRecords>) -> Done {
    match lost {
        None => Done {
            key: if opened {
                "done.open_3dm"
            } else {
                "done.import"
            },
            args: vec![shown.to_owned(), summary],
        },
        Some(lost) => Done {
            key: lost_key(opened, lost),
            args: vec![shown.to_owned(), summary, lost.count.to_string()],
        },
    }
}

/// The key of the sentence for records a read left out: which command, whether they are objects
/// (every one a drawn object) or items, and whether there is one or more than one.
fn lost_key(opened: bool, lost: &crate::LostRecords) -> &'static str {
    match (opened, lost.all_objects, lost.count == 1) {
        (true, true, true) => "done.open_dwg_lost_object_one",
        (true, true, false) => "done.open_dwg_lost_object_many",
        (true, false, true) => "done.open_dwg_lost_item_one",
        (true, false, false) => "done.open_dwg_lost_item_many",
        (false, true, true) => "done.import_dwg_lost_object_one",
        (false, true, false) => "done.import_dwg_lost_object_many",
        (false, false, true) => "done.import_dwg_lost_item_one",
        (false, false, false) => "done.import_dwg_lost_item_many",
    }
}

/// The log line for records a read left out: the file, how many, their type codes, and whether
/// the rest was read or nothing was. The command bar shows none of this.
fn lost_line(shown: &str, lost: &crate::LostRecords, rest_read: bool) -> String {
    let codes = if lost.codes.is_empty() {
        "none given".to_owned()
    } else {
        lost.codes.join(", ")
    };
    let outcome = if rest_read {
        "the rest read"
    } else {
        "nothing read"
    };
    format!(
        "DWG {shown}: {} record(s) left out, type code(s) {codes}; {outcome}",
        lost.count
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lost(count: usize, codes: &[&str], all_objects: bool) -> crate::LostRecords {
        crate::LostRecords {
            count,
            codes: codes.iter().map(|code| (*code).to_owned()).collect(),
            all_objects,
        }
    }

    #[test]
    fn a_read_that_leaves_records_out_names_objects_or_items_and_the_count() {
        assert_eq!(
            lost_key(true, &lost(1, &["-5"], true)),
            "done.open_dwg_lost_object_one"
        );
        assert_eq!(
            lost_key(true, &lost(3, &["-5", "12"], true)),
            "done.open_dwg_lost_object_many"
        );
        assert_eq!(
            lost_key(false, &lost(1, &[], true)),
            "done.import_dwg_lost_object_one"
        );
        assert_eq!(
            lost_key(true, &lost(1, &[], false)),
            "done.open_dwg_lost_item_one"
        );
        assert_eq!(
            lost_key(false, &lost(2, &[], false)),
            "done.import_dwg_lost_item_many"
        );
    }

    #[test]
    fn a_read_with_nothing_left_out_keeps_its_plain_message() {
        let done = finished(true, "a.dwg", "1 line".to_owned(), None);
        assert_eq!(done.key, "done.open_3dm");
        assert_eq!(done.args, ["a.dwg", "1 line"]);
    }

    #[test]
    fn the_log_gets_the_type_codes_the_command_bar_leaves_out() {
        assert_eq!(
            lost_line("a.dwg", &lost(3, &["-5", "12"], false), true),
            "DWG a.dwg: 3 record(s) left out, type code(s) -5, 12; the rest read"
        );
        assert_eq!(
            lost_line("b.dwg", &lost(1, &[], false), false),
            "DWG b.dwg: 1 record(s) left out, type code(s) none given; nothing read"
        );
    }
}

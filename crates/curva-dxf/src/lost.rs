//! What a failsafe DWG read leaves out: the records lost, and why a damaged drawing could not be
//! read at all.

use acadrust::ReadStats;
use acadrust::entities::EntityType;
use acadrust::io::dwg::dwg_stream_readers::object_reader::common::is_entity_type;

/// The key of the message for a DWG with nothing drawable left in it (`locales/en.txt`). A read
/// that finds nothing gives it as its error, which the file commands show as that message.
pub const NOTHING_READ: &str = "error.dwg_nothing_read";

/// The key of the message for a DWG whose version the reader does not know: it is not one Curva
/// can read (`locales/en.txt`). The reader's own words go to the log file, not the screen.
pub const NOT_A_DWG: &str = "error.dwg_not_dwg";

/// The key of the message for a DWG that is empty or cut off (`locales/en.txt`): the reader ran out
/// of bytes. The reader's own words go to the log file, not the screen.
pub const INCOMPLETE: &str = "error.dwg_incomplete";

/// The key of the message for a DWG the reader refused for another reason (`locales/en.txt`). The
/// reader's own words go to the log file, not the screen.
pub const UNREADABLE: &str = "error.dwg_unreadable";

/// The records a failsafe DWG read left out: how many, the type codes acadrust gave for them, and
/// whether every one is a drawn object rather than a style, a layer or another item.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LostRecords {
    /// How many records were left out.
    pub count: usize,
    /// The type codes acadrust gave, each once, in the order met.
    pub codes: Vec<String>,
    /// Whether every one is known to be a drawn object (an entity type acadrust names).
    pub all_objects: bool,
}

/// Why a file could not be read: nothing drawable is left in a DWG, or the reader refused a DWG.
/// A DXF that does not read gives `Other`, with the reader's words.
#[derive(Debug)]
pub enum ReadFailure {
    /// No drawable object in a damaged drawing can be read; these are the records lost.
    NothingRead(LostRecords),
    /// A DWG the reader refused, which the failsafe read could not get anything from: the key of
    /// the message to show, and the reader's own words for the log.
    Refused {
        /// One of `NOT_A_DWG`, `INCOMPLETE` and `UNREADABLE`.
        key: &'static str,
        /// The reader's own words, as acadrust gives them.
        reader: String,
    },
    /// Any other reason, as acadrust gives it.
    Other(String),
}

/// Whether a read diagnostic is for a record that was left out. acadrust counts these in
/// `skipped_source_records`; a record it kept, as an auxiliary object, has another code.
fn left_out(code: &str) -> bool {
    matches!(
        code,
        "record-catalog-failed" | "record-read-failed" | "record-decode-failed"
    )
}

/// The records a failsafe read left out: how many, their type codes where acadrust gives them, and
/// whether every one is a drawn object (an entity type), not a style, a layer or another item.
pub(crate) fn lost_records(stats: &ReadStats) -> LostRecords {
    let mut codes: Vec<String> = Vec::new();
    let mut objects = 0;
    for diagnostic in stats.diagnostics.iter().filter(|d| left_out(&d.code)) {
        let Some(code) = diagnostic.record_type.as_deref() else {
            continue;
        };
        if !codes.iter().any(|known| known == code) {
            codes.push(code.to_owned());
        }
        if code.parse::<i16>().is_ok_and(is_entity_type) {
            objects += 1;
        }
    }
    let count = stats.skipped_source_records;
    LostRecords {
        count,
        codes,
        all_objects: count > 0 && objects == count,
    }
}

/// What a DXF entity Curva does not bring across is called in the report, by its kind, in the
/// plural as the other kinds are, so a file's left-out objects read as what they are.
pub(crate) fn left_out_kind(entity: &EntityType) -> &'static str {
    match entity {
        EntityType::Solid3D(_) | EntityType::Body(_) => "solids",
        EntityType::Region(_) => "regions",
        EntityType::Surface(_) => "surfaces",
        EntityType::Mesh(_) => "meshes",
        EntityType::RasterImage(_) => "images",
        EntityType::Table(_) => "tables",
        EntityType::Ray(_) | EntityType::XLine(_) => "rays and construction lines",
        EntityType::Wipeout(_) => "wipeouts",
        EntityType::Tolerance(_) => "tolerances",
        _ => "other objects",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use acadrust::{ReadDiagnostic, ReadStage};

    /// A diagnostic for a record of the given type code, if acadrust gives one.
    fn diagnostic(code: &str, record_type: Option<&str>) -> ReadDiagnostic {
        let mut diagnostic = ReadDiagnostic::new(code, ReadStage::RecordStream, "a record");
        diagnostic.record_type = record_type.map(str::to_owned);
        diagnostic
    }

    #[test]
    fn records_a_failsafe_read_left_out_are_counted_with_their_codes() {
        let stats = ReadStats {
            skipped_source_records: 5,
            diagnostics: vec![
                diagnostic("record-decode-failed", Some("-5")),
                diagnostic("record-decode-failed", Some("-5")),
                diagnostic("record-read-failed", Some("12")),
                diagnostic("record-catalog-failed", None),
                diagnostic("auxiliary-object-preserved", Some("7")),
            ],
            ..ReadStats::default()
        };
        assert_eq!(
            lost_records(&stats),
            LostRecords {
                count: 5,
                codes: vec!["-5".to_owned(), "12".to_owned()],
                all_objects: false,
            }
        );
    }

    #[test]
    fn lost_records_that_are_all_drawn_objects_are_objects() {
        let stats = ReadStats {
            skipped_source_records: 2,
            diagnostics: vec![
                diagnostic("record-decode-failed", Some("-5")),
                diagnostic("record-read-failed", Some("12")),
            ],
            ..ReadStats::default()
        };
        assert!(lost_records(&stats).all_objects);
    }

    #[test]
    fn a_lost_layer_is_an_item_not_an_object() {
        let stats = ReadStats {
            skipped_source_records: 1,
            diagnostics: vec![diagnostic("record-read-failed", Some("51"))],
            ..ReadStats::default()
        };
        assert!(!lost_records(&stats).all_objects);
    }
}

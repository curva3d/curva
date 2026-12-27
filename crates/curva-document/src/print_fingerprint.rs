//! The fingerprint of a sheet's printed page, so that Changed only can tell whether a sheet has
//! changed since it was last printed. A print makes each page as it prints it, fingerprints the
//! page, and records the fingerprint in the sheet once the PDF is written; the file keeps it.
//!
//! The fingerprint is a hash, FNV-1a over 64 bits, of the page's size and its marks in the order
//! the page draws them. Each mark is written with its full values, so any change to what prints
//! (a line, a fill, a word, a hatch, the page size) changes it. No clock is read and no hash seed
//! is used, so the same page gives the same fingerprint on any run.

use crate::Document;
use crate::drawing::Page;
use std::fmt::Write;

impl Document {
    /// Whether the sheet's page differs from the one its last print recorded: it does when the
    /// sheet was never printed, or when `fingerprint` is not the one recorded. `false` when there
    /// is no such sheet.
    #[must_use]
    pub fn print_fingerprint_differs(&self, layout: u64, fingerprint: u64) -> bool {
        self.layout(layout)
            .is_some_and(|sheet| sheet.print_fingerprint != Some(fingerprint))
    }

    /// Records a sheet's page fingerprint as its print wrote it. Returns whether the sheet exists.
    /// This is not an undo step: undo restores the fingerprint that was saved with the content it
    /// goes back to.
    pub fn record_print_fingerprint(&mut self, layout: u64, fingerprint: u64) -> bool {
        let Some(sheet) = self.state.layouts.iter_mut().find(|l| l.id == layout) else {
            return false;
        };
        sheet.print_fingerprint = Some(fingerprint);
        true
    }
}

/// The fingerprint of a page: its size, then each mark on a line of its own in drawing order,
/// hashed. The page's name is left out, since a sheet's name shows on the page only where a title
/// block shows it.
#[must_use]
pub fn page_fingerprint(page: &Page) -> u64 {
    let mut text = format!("{:?}\n", page.size);
    for mark in &page.marks {
        let _ = writeln!(text, "{mark:?}");
    }
    fnv1a(text.as_bytes())
}

/// FNV-1a, 64 bits: the same hash for the same bytes on every build, unlike the standard library's
/// hashers, whose seeds and algorithms may change between Rust releases.
pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests {
    use super::page_fingerprint;
    use crate::Document;
    use crate::drawing::{Mark, Page};
    use crate::layouts::{Layout, paper_size};

    fn page(width: f64, end: f64) -> Page {
        Page {
            name: "Plan".to_owned(),
            size: [width, 297.0],
            marks: vec![Mark::Line {
                points: vec![[0.0, 0.0], [end, 10.0]],
                closed: false,
                colour: [0.0; 3],
                width: 0.25,
                dashes: Vec::new(),
                source: None,
                arc: None,
            }],
        }
    }

    #[test]
    fn the_same_page_has_the_same_fingerprint_and_a_changed_one_does_not() {
        assert_eq!(
            page_fingerprint(&page(420.0, 5.0)),
            page_fingerprint(&page(420.0, 5.0))
        );
        assert_ne!(
            page_fingerprint(&page(420.0, 5.0)),
            page_fingerprint(&page(420.0, 6.0)),
            "a line moved"
        );
        assert_ne!(
            page_fingerprint(&page(420.0, 5.0)),
            page_fingerprint(&page(841.0, 5.0)),
            "the page size"
        );
    }

    #[test]
    fn the_name_of_the_page_is_not_in_its_fingerprint() {
        let mut renamed = page(420.0, 5.0);
        renamed.name = "Renamed".to_owned();
        assert_eq!(
            page_fingerprint(&page(420.0, 5.0)),
            page_fingerprint(&renamed)
        );
    }

    #[test]
    fn a_sheet_is_changed_until_its_fingerprint_is_recorded() {
        let mut doc = Document::default();
        let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        assert!(doc.print_fingerprint_differs(plan, 7), "never printed");
        assert!(doc.record_print_fingerprint(plan, 7));
        assert!(!doc.print_fingerprint_differs(plan, 7), "printed as it is");
        assert!(doc.print_fingerprint_differs(plan, 8), "a different page");
        assert!(!doc.print_fingerprint_differs(9999, 7), "no such sheet");
        assert!(!doc.record_print_fingerprint(9999, 7));
    }

    #[test]
    fn a_fingerprint_saved_in_the_file_loads_and_an_older_sheet_has_none() {
        let mut doc = Document::default();
        let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        let mut sheet: Layout = doc.layout(plan).unwrap().clone();
        let older = serde_json::to_string(&sheet).unwrap();
        assert!(
            !older.contains("print_fingerprint"),
            "no fingerprint is written for a sheet never printed"
        );
        let loaded: Layout = serde_json::from_str(&older).unwrap();
        assert_eq!(loaded.print_fingerprint, None);
        sheet.print_fingerprint = Some(u64::MAX);
        let saved = serde_json::to_string(&sheet).unwrap();
        let loaded: Layout = serde_json::from_str(&saved).unwrap();
        assert_eq!(loaded.print_fingerprint, Some(u64::MAX));
    }
}

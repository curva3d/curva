//! Which sheets have changed since they were last printed. Each sheet keeps a content stamp taken at
//! each print, and a sheet is changed when its stamp now is not the one its last print recorded.
//!
//! The stamp is a hash, FNV-1a over 64 bits, of the whole printable state: the model's objects,
//! layers, units, document user text, notes, linetypes, annotation styles and scale, blocks, hatch
//! patterns, clipping planes, levels, section lines, and every sheet with its settings, details,
//! user text and revisions. Any of these can change what a sheet prints, including what another
//! sheet shows: the sheet index lists every sheet's number, name, title, scales and last revision,
//! and a detail shows the model. The print stamps themselves are left out (every sheet's
//! `printed_stamp` is cleared first), so marking a sheet printed changes no stamp. The sheet's
//! id is hashed too, so the stamp names the sheet it was taken for.
//! The state is written as JSON in the model's order, so the same content gives the same stamp on
//! any run; no clock is read. A sheet that was never printed is changed.
//!
//! The cost is that any edit changes every sheet's stamp, so a sheet is then reprinted even when
//! only another sheet or the model changed. That is the safe side: a stale print is never kept.

use crate::Document;

impl Document {
    /// The stamp of a sheet as it is now, or `None` when there is no such sheet. Every sheet's
    /// print stamp is left out, so printing a sheet does not change any stamp.
    #[must_use]
    pub fn sheet_stamp(&self, layout: u64) -> Option<u64> {
        self.layout(layout)?;
        let mut printable = self.state().clone();
        for sheet in &mut printable.layouts {
            sheet.printed_stamp = None;
        }
        let mut text = String::new();
        push_json(&mut text, &layout);
        push_json(&mut text, &printable);
        Some(fnv1a(text.as_bytes()))
    }

    /// Records the sheet's stamp as its print's, so it is unchanged until something on it changes.
    /// Returns whether the sheet exists.
    pub fn mark_sheet_printed(&mut self, layout: u64) -> bool {
        let Some(stamp) = self.sheet_stamp(layout) else {
            return false;
        };
        match self.state.layouts.iter_mut().find(|l| l.id == layout) {
            Some(sheet) => {
                sheet.printed_stamp = Some(stamp);
                true
            }
            None => false,
        }
    }

    /// Keeps each sheet's print mark from `now`, the state an undo or redo steps back from. Printing is not part of
    /// undo: a print is not taken back, so the sheet keeps the stamp its last print recorded even when the change
    /// before it is undone. The stamp then says whether what is on the sheet is what was printed.
    pub(crate) fn keep_print_marks(&mut self, now: &crate::State) {
        for sheet in &mut self.state.layouts {
            sheet.printed_stamp = now
                .layouts
                .iter()
                .find(|l| l.id == sheet.id)
                .and_then(|l| l.printed_stamp);
        }
    }

    /// Whether the sheet has changed since it was last printed: it never was, or its stamp is not
    /// the one its last print recorded. `false` when there is no such sheet.
    #[must_use]
    pub fn sheet_changed_since_print(&self, layout: u64) -> bool {
        match (self.sheet_stamp(layout), self.layout(layout)) {
            (Some(stamp), Some(sheet)) => sheet.printed_stamp != Some(stamp),
            _ => false,
        }
    }
}

/// Appends `value` as JSON and a line break. Nothing here fails to serialize, so a failure adds nothing.
fn push_json<T: serde::Serialize + ?Sized>(text: &mut String, value: &T) {
    if let Ok(json) = serde_json::to_string(value) {
        text.push_str(&json);
        text.push('\n');
    }
}

/// FNV-1a, 64 bits: the same hash for the same bytes on every build, unlike the standard library's
/// hashers, whose seeds and algorithms may change between Rust releases.
fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
    })
}

#[cfg(test)]
mod tests {
    use crate::Document;
    use crate::layouts::{Layout, paper_size};

    fn one_sheet() -> (Document, u64) {
        let mut doc = Document::default();
        let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        (doc, plan)
    }

    #[test]
    fn an_unchanged_sheet_keeps_its_stamp() {
        let (doc, plan) = one_sheet();
        assert_eq!(doc.sheet_stamp(plan), doc.sheet_stamp(plan));
        assert!(doc.sheet_stamp(plan).is_some());
        assert!(doc.sheet_stamp(9999).is_none());
    }

    #[test]
    fn a_sheet_is_changed_until_it_is_printed_and_again_after_an_edit() {
        let (mut doc, plan) = one_sheet();
        assert!(doc.sheet_changed_since_print(plan), "never printed");
        assert!(doc.mark_sheet_printed(plan));
        assert!(
            !doc.sheet_changed_since_print(plan),
            "printed and unchanged"
        );
        let stamp = doc.sheet_stamp(plan);
        assert!(doc.set_layout_text(plan, "Drawn", "AN"));
        assert_ne!(doc.sheet_stamp(plan), stamp, "the edit changes the stamp");
        assert!(
            doc.sheet_changed_since_print(plan),
            "changed since the print"
        );
    }

    #[test]
    fn printing_another_sheet_leaves_this_one_unchanged() {
        let (mut doc, plan) = one_sheet();
        let section = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
        doc.mark_sheet_printed(plan);
        assert!(!doc.sheet_changed_since_print(plan));
        assert!(doc.sheet_changed_since_print(section));
    }

    #[test]
    fn the_stamp_survives_a_round_trip_through_a_file() {
        let (mut doc, plan) = one_sheet();
        doc.mark_sheet_printed(plan);
        let stamp = doc.sheet_stamp(plan);
        let json = serde_json::to_string(doc.layout(plan).unwrap()).unwrap();
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.printed_stamp, stamp, "the printed stamp is kept");
        assert_eq!(
            serde_json::to_string(&back).unwrap(),
            json,
            "the sheet reads back as it was written"
        );
    }

    #[test]
    fn a_sheet_never_printed_writes_no_stamp() {
        let (doc, plan) = one_sheet();
        let json = serde_json::to_string(doc.layout(plan).unwrap()).unwrap();
        assert!(
            !json.contains("printed_stamp"),
            "old files and new ones alike"
        );
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back.printed_stamp, None);
    }

    #[test]
    fn another_sheets_number_changes_this_sheets_stamp() {
        let (mut doc, plan) = one_sheet();
        let section = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
        let before = doc.sheet_stamp(plan);
        assert!(doc.set_layout_text(section, crate::layout_folders::NUMBER, "A-102"));
        assert_ne!(
            doc.sheet_stamp(plan),
            before,
            "the sheet index on the cover lists every sheet's number"
        );
    }

    #[test]
    fn a_document_text_changes_every_sheets_stamp() {
        let (mut doc, plan) = one_sheet();
        let section = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
        let plan_before = doc.sheet_stamp(plan);
        let section_before = doc.sheet_stamp(section);
        doc.set_document_text("Project", "Harbour House");
        assert_ne!(
            doc.sheet_stamp(plan),
            plan_before,
            "the Project name prints"
        );
        assert_ne!(
            doc.sheet_stamp(section),
            section_before,
            "the Project name prints on every sheet"
        );
    }

    #[test]
    fn marking_sheets_printed_changes_no_stamp() {
        let (mut doc, plan) = one_sheet();
        let section = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
        let before = [doc.sheet_stamp(plan), doc.sheet_stamp(section)];
        assert!(doc.mark_sheet_printed(plan));
        assert!(doc.mark_sheet_printed(section));
        assert_eq!(
            [doc.sheet_stamp(plan), doc.sheet_stamp(section)],
            before,
            "a print mark is left out of every stamp"
        );
    }

    #[test]
    fn an_unchanged_sheet_keeps_its_stamp_when_nothing_is_edited() {
        let (mut doc, plan) = one_sheet();
        let section = doc.add_layout("Section".to_owned(), paper_size("A3").unwrap(), true);
        let before = [doc.sheet_stamp(plan), doc.sheet_stamp(section)];
        doc.set_document_text("Project", "");
        assert_eq!(
            [doc.sheet_stamp(plan), doc.sheet_stamp(section)],
            before,
            "removing a key that is not there changes nothing"
        );
        assert!(doc.sheet_stamp(plan).is_some());
    }
}

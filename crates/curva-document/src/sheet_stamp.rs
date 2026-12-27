//! Which sheets have changed since they were last printed. Each print records a stamp for every
//! sheet it prints, and a sheet is changed when its stamp now is not the one its last print
//! recorded, or it has never been printed.
//!
//! The stamp is a hash, FNV-1a over 64 bits, of the saved state ([`crate::State`]) and the sheet's
//! id. The whole state is hashed, because any part of the model can change what a sheet prints,
//! including the sheet index, which lists every sheet. The state is written as JSON in the model's
//! order, so the same content gives the same stamp on any run; no clock is read.
//!
//! The marks are not saved and not part of undo (as the other print-side notes are not). Undo
//! needs no care: a sheet compares its stamp now with the mark, so stepping back to the printed
//! content makes it unchanged again.

use crate::Document;

impl Document {
    /// The stamp of a sheet as it is now, or `None` when there is no such sheet.
    #[must_use]
    pub fn sheet_stamp(&self, layout: u64) -> Option<u64> {
        self.layout(layout)?;
        let mut text = String::new();
        push_json(&mut text, &layout);
        push_json(&mut text, self.state());
        Some(fnv1a(text.as_bytes()))
    }

    /// Records the sheet's stamp as its print's, so it is unchanged until something changes.
    /// Returns whether the sheet exists.
    pub fn mark_sheet_printed(&mut self, layout: u64) -> bool {
        let Some(stamp) = self.sheet_stamp(layout) else {
            return false;
        };
        self.print_marks.insert(layout, stamp);
        true
    }

    /// Whether the sheet has changed since it was last printed: it never was, or its stamp is not
    /// the one its last print recorded. `false` when there is no such sheet.
    #[must_use]
    pub fn sheet_changed_since_print(&self, layout: u64) -> bool {
        match self.sheet_stamp(layout) {
            Some(stamp) => self.print_marks.get(&layout) != Some(&stamp),
            None => false,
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
    use crate::layouts::paper_size;

    fn one_sheet() -> (Document, u64) {
        let mut doc = Document::default();
        let plan = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        (doc, plan)
    }

    #[test]
    fn a_sheet_has_a_stamp_only_while_it_exists() {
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
        assert!(doc.mark_sheet_printed(plan));
        assert!(!doc.sheet_changed_since_print(plan));
        assert!(doc.sheet_changed_since_print(section));
    }

    #[test]
    fn an_unknown_sheet_is_never_changed_and_cannot_be_marked() {
        let (mut doc, _) = one_sheet();
        assert!(!doc.sheet_changed_since_print(9999));
        assert!(!doc.mark_sheet_printed(9999));
    }
}

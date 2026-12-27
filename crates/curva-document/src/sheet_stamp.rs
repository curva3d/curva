//! Which sheets have changed since they were last printed. Each sheet keeps a content stamp taken at
//! each print, and a sheet is changed when its stamp now is not the one its last print recorded.
//!
//! The stamp is a hash, FNV-1a over 64 bits, of the sheet's own settings and text (its name, size,
//! details, user text and revisions), of the objects drawn on it, of the model's objects when the
//! sheet shows the model through a detail, and of the layers, which decide colour and width on
//! paper. Each part is written as JSON in the model's order, so the same content gives the same
//! stamp on any run; no clock is read. A sheet that was never printed is changed.

use crate::Document;

impl Document {
    /// The stamp of a sheet as it is now, or `None` when there is no such sheet. The stamp the
    /// sheet itself holds is left out, so printing it does not change it.
    #[must_use]
    pub fn sheet_stamp(&self, layout: u64) -> Option<u64> {
        let sheet = self.layout(layout)?;
        let mut own = sheet.clone();
        own.printed_stamp = None;
        let shows_model = !sheet.details.is_empty();
        let state = self.state();
        let mut text = String::new();
        push_json(&mut text, &own);
        push_json(&mut text, &state.layers);
        for object in &state.objects {
            let on_sheet = object.space == Some(layout);
            if on_sheet || (shows_model && object.space.is_none()) {
                push_json(&mut text, &**object);
            }
        }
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
}

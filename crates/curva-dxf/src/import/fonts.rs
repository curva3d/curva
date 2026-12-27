//! The fonts of text styles, and the references to other files in a DXF's blocks: what Curva
//! keeps of them when importing (see `import.rs`).

use super::Reader;

impl Reader<'_> {
    /// The installed font a text style names: its TrueType font, or its `.ttf` or `.otf` file by
    /// name (`arial.ttf` is Arial). `None` for a shape font or no font.
    pub(super) fn font_of(&self, style: &str) -> Option<String> {
        let style = self.cad.text_styles.get(style)?;
        let named = style.true_type_font.trim();
        if !named.is_empty() {
            return Some(named.to_owned());
        }
        let file = style.font_file.trim();
        let lower = file.to_ascii_lowercase();
        (lower.ends_with(".ttf") || lower.ends_with(".otf"))
            .then(|| file[..file.len() - 4].to_owned())
    }

    /// Whether a text style names a font that Curva cannot keep (a shape font, say).
    pub(super) fn has_font(&self, style: &str) -> bool {
        self.cad
            .text_styles
            .get(style)
            .is_some_and(|s| !s.font_file.trim().is_empty())
    }

    /// Whether a block is a reference to another file (an external or x-reference).
    pub(super) fn is_external_reference(&self, name: &str) -> bool {
        self.cad.block_records.iter().any(|r| {
            r.name == name && (r.flags.is_xref || r.flags.is_xref_overlay || r.flags.is_external)
        })
    }
}

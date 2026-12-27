//! Every file format Curva reads and writes, gathered into one list (spec
//! `docs/specs/file-formats.md` §3). The interface and the agent server hand this list to the
//! model they work on; the file commands then ask the model's list and name no format themselves.

use curva_document::Document;
use curva_document::formats::{self, Formats};
use std::sync::Arc;

/// The DWG versions a `.dwg` can be written as, and the key the chosen one is remembered under.
pub use curva_dxf::DwgVersion;
pub use curva_dxf::format::DWG_VERSION_KEY;

/// The sheet data the DXF and DWG writers take, for a layout exported as sheets.
pub mod sheet {
    pub use curva_dxf::sheet::*;
}

/// Writes the sheets to `path`, as DWG when the extension says so and as DXF otherwise. A DWG is
/// written as `version`, the one the Export command remembered.
///
/// # Errors
/// When the writer or the file fails.
pub fn write_sheets(
    sheets: &[sheet::Sheet],
    path: &std::path::Path,
    version: curva_dxf::DwgVersion,
) -> Result<(), String> {
    let dwg = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dwg"));
    let bytes = if dwg {
        sheet::write_dwg(sheets, version)?
    } else {
        sheet::write_dxf(sheets)?
    };
    std::fs::write(path, bytes).map_err(|error| error.to_string())
}

/// The full list, in the order file dialogs show it: Curva's own files first.
#[must_use]
pub fn all() -> Arc<Formats> {
    let mut list = Formats::none();
    list.add(formats::Format {
        import: Some(curva_3dm::format::import_curva),
        ..formats::curva()
    });
    list.add(curva_3dm::format::format());
    list.add(curva_dxf::format::dxf());
    list.add(curva_dxf::format::dwg());
    list.add(curva_skp::format::format());
    list.add(curva_step::format());
    list.add(curva_architecture::ifc_format::ifc());
    list.add(curva_meshfiles::format::stl());
    list.add(curva_meshfiles::format::obj());
    list.add(curva_meshfiles::format::ply());
    list.add(curva_pdf::format::pdf());
    list.add(curva_pdf::format::svg());
    Arc::new(list)
}

/// An empty model that knows every format, as Curva starts with.
#[must_use]
pub fn new_document() -> Document {
    let mut doc = Document::default();
    doc.set_formats(all());
    // Free modelling remembers how it was made by default (approved 22 December).
    doc.set_recording_history(true);
    // A new model holds a "Plan" style with the plan defaults; a model opened from a file gets none.
    let plan = curva_document::style::ViewStyle::new_style(PLAN_STYLE);
    doc.save_style(plan)
        .expect("the plan style's name is usable");
    doc
}

/// The style a new model starts with for its plans.
pub const PLAN_STYLE: &str = "Plan";

#[cfg(test)]
mod plan_style_tests {
    use super::*;

    #[test]
    fn a_new_model_holds_a_plan_style_with_the_plan_defaults() {
        let doc = new_document();
        let style = doc
            .style_named(PLAN_STYLE)
            .expect("a new model holds the plan style");
        assert!((style.drawings.cut.width - 0.35).abs() < 1e-6);
        assert!(matches!(
            style.drawings.cut.fill,
            curva_document::style::CutFill::Solid
        ));
    }

    #[test]
    fn a_model_read_from_a_file_gets_no_plan_style_added() {
        let text = curva_document::style::ViewStyle::shaded().to_text();
        let read = curva_document::style::ViewStyle::from_text(&text).style;
        // Opening a file does not call new_document: its styles are only those it holds.
        let doc = Document::default();
        assert!(doc.style_named(PLAN_STYLE).is_none());
        assert!((read.drawings.cut.width - 0.5).abs() < 1e-6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curva_files_come_first_then_rhino() {
        let names: Vec<_> = all().all().iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            [
                "files.curva",
                "files.rhino",
                "files.dxf",
                "files.dwg",
                "files.skp",
                "files.step",
                "files.ifc",
                "files.stl",
                "files.obj",
                "files.ply",
                "files.pdf",
                "files.svg",
            ]
        );
    }
}

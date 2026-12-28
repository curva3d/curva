//! `curva --sheets-png <folder> --open <model>`: writes each sheet of a saved model to `<folder>` as
//! a PNG at 300 dpi, with no window (#1372). The pages are the ones `Print` makes, through the same
//! drawing code.

use std::path::Path;

/// The picture's resolution, in dots per inch.
const DPI: f64 = 300.0;

/// Writes every sheet of the model at `model` to `folder`, named after the sheet; returns the file
/// names in the model's sheet order.
pub(crate) fn sheets_png(model: &Path, folder: &Path) -> Result<Vec<String>, String> {
    let doc = curva_document::Document::open(model).map_err(|error| error.to_string())?;
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let fields = curva_document::fields::FieldContext::now(doc.path()).with_sheets(&doc);
    let mut written = Vec::new();
    for sheet in doc.layouts() {
        let drawing = curva_viewport::print::layout_drawing(
            &doc,
            sheet.id,
            &fields,
            curva_viewport::print::PrintColour::Display,
        )
        .ok_or_else(|| format!("the sheet {} has no page", sheet.name))?;
        let bytes = curva_viewport::print::page_png(&drawing.page, DPI)?;
        let name = format!("{}.png", file_name(&sheet.name));
        std::fs::write(folder.join(&name), &bytes).map_err(|error| error.to_string())?;
        written.push(name);
    }
    Ok(written)
}

/// A sheet's name with anything a file name cannot hold replaced by an underscore.
fn file_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::Document;
    use curva_document::layouts::paper_size;

    #[test]
    fn every_sheet_of_a_model_writes_a_png() {
        let dir = std::env::temp_dir().join(format!("curva-sheets-png-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let model = dir.join("model.curva");
        let mut doc = Document::default();
        doc.add_layout("Plan 1:50".to_owned(), paper_size("A4").expect("A4"), true);
        doc.add_layout("Section/A".to_owned(), paper_size("A3").expect("A3"), false);
        doc.save(&model).expect("saves");
        let out = dir.join("sheets");
        let names = sheets_png(&model, &out).expect("exports");
        assert_eq!(names, ["Plan 1_50.png", "Section_A.png"]);
        for name in &names {
            let bytes = std::fs::read(out.join(name)).expect("written");
            assert!(bytes.starts_with(b"\x89PNG"), "{name} is a PNG");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

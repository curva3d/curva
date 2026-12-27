//! File templates: a model's set-up (units, layers, levels, styles, views, sheets) kept as the start of
//! new files. A template is written in the same format as a model. Without its objects, a template keeps
//! its sheets but not the details on them, since a detail frames an object.

use crate::file_error::FileError;
use crate::layouts::paper_size;
use crate::{Document, Unit};
use std::path::Path;

/// The name of the template that comes with Curva for millimetre models.
pub const ARCHITECTURE_MILLIMETRES: &str = "Architecture, millimeters";
/// The name of the template that comes with Curva for metre models.
pub const ARCHITECTURE_METRES: &str = "Architecture, meters";

/// The copy of `doc` a template keeps: all of it when `with_objects`, else without objects and without
/// the details on its sheets.
#[must_use]
pub fn template_copy(doc: &Document, with_objects: bool) -> Document {
    // `Document` is not `Clone`: the parts a file keeps are copied, and the undo history is left out.
    let mut copy = Document::default();
    copy.state = doc.state.clone();
    copy.views = doc.views.clone();
    copy.cplanes = doc.cplanes.clone();
    copy.styles = doc.styles.clone();
    if !with_objects {
        // Each detail keeps its view, scale and look; its frame becomes a new rectangle of the same
        // corners on the same sheet, since the frame object itself is one of the objects left out.
        let mut frames = Vec::new();
        for layout in &copy.state.layouts {
            for (index, detail) in layout.details.iter().enumerate() {
                let curve = copy
                    .state
                    .object(detail.frame)
                    .and_then(|o| o.curve().cloned());
                frames.push((layout.id, index, curve));
            }
        }
        copy.state.objects.clear();
        for (sheet, index, curve) in frames {
            let Some(curve) = curve else { continue };
            copy.set_space(Some(sheet));
            let frame = copy.add(curve);
            copy.set_space(None);
            if let Some(detail) = copy
                .state
                .layouts
                .iter_mut()
                .find(|l| l.id == sheet)
                .and_then(|l| l.details.get_mut(index))
            {
                detail.frame = frame;
            }
        }
    }
    copy
}

/// Writes `doc` as a template file at `path`, with or without its objects. The model's own location is not
/// changed, and a damaged or missing folder fails with the reason.
///
/// # Errors
///
/// When the file cannot be written.
pub fn save_template(doc: &Document, path: &Path, with_objects: bool) -> Result<(), FileError> {
    template_copy(doc, with_objects).write_copy(path)
}

/// Opens the template at `path` as a new, unsaved model: it has no location and is not marked changed.
///
/// # Errors
///
/// When the file is missing, damaged, or not a model.
pub fn open_template(path: &Path) -> Result<Document, FileError> {
    let mut doc = Document::open(path)?;
    doc.set_path(None);
    doc.mark_saved();
    Ok(doc)
}

/// The templates that come with Curva, by name, with "Empty" (a new model) first.
#[must_use]
pub fn built_in_names() -> [&'static str; 3] {
    ["Empty", ARCHITECTURE_MILLIMETRES, ARCHITECTURE_METRES]
}

/// A built-in template by name, or None for "Empty" and any other name.
#[must_use]
pub fn built_in(name: &str) -> Option<Document> {
    match name {
        ARCHITECTURE_MILLIMETRES => Some(architecture(Unit::Millimetres)),
        ARCHITECTURE_METRES => Some(architecture(Unit::Metres)),
        _ => None,
    }
}

/// The architecture set-up in `unit`: the usual layers, a ground floor and an A3 and an A1 sheet.
fn architecture(unit: Unit) -> Document {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    for layer in [
        "Walls",
        "Doors",
        "Windows",
        "Furniture",
        "Dimensions",
        "Text",
    ] {
        doc.add_layer(layer.to_owned());
    }
    doc.add_level("Ground floor", 0.0);
    for sheet in ["A3", "A1"] {
        if let Some(paper) = paper_size(sheet) {
            doc.add_layout(sheet.to_owned(), paper, true);
        }
    }
    doc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts::paper_size;
    use curva_kernel::Curve;

    fn model_with_a_sheet_and_a_detail() -> Document {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        doc.add(Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap());
        doc.add_layer("Walls".to_owned());
        doc.add_level("Level 1", 3000.0);
        doc.set_space(None);
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        doc
    }

    #[test]
    fn a_template_without_objects_keeps_its_sheets_layers_and_levels_but_not_its_objects() {
        let doc = model_with_a_sheet_and_a_detail();
        let copy = template_copy(&doc, false);
        assert!(
            copy.state().objects.iter().all(|o| o.space.is_some()),
            "only the frames of details remain"
        );
        assert_eq!(copy.state().layouts.len(), doc.state().layouts.len());
        let details: usize = copy.state().layouts.iter().map(|l| l.details.len()).sum();
        assert_eq!(details, 0, "the test model has no details");
        assert_eq!(copy.state().layers.len(), doc.state().layers.len());
        assert_eq!(
            copy.state().levels.highest_first().len(),
            doc.state().levels.highest_first().len()
        );
    }

    #[test]
    fn a_detail_keeps_its_view_and_its_frame_without_the_objects() {
        use crate::layouts::Detail;
        let mut doc = Document::default();
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [20.0, 20.0, 0.0],
                    [220.0, 20.0, 0.0],
                    [220.0, 120.0, 0.0],
                    [20.0, 120.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [1.0, 2.0, 3.0],
                distance: 40.0,
                scale: Some(0.02),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        doc.set_space(None);
        doc.add(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap());
        let copy = template_copy(&doc, false);
        assert_eq!(copy.state().objects.len(), 1, "only the frame remains");
        let detail = &copy.state().layouts[0].details[0];
        assert_eq!(detail.scale, Some(0.02));
        assert_eq!(detail.target, [1.0, 2.0, 3.0]);
        let kept = copy
            .state()
            .object(detail.frame)
            .expect("the frame is there");
        assert_eq!(kept.space, Some(copy.state().layouts[0].id));
        let points = kept.curve().unwrap().sample().unwrap();
        assert!(
            points
                .iter()
                .any(|p| (p[0] - 220.0).abs() < 1e-9 && (p[1] - 120.0).abs() < 1e-9)
        );
    }

    #[test]
    fn a_template_with_objects_keeps_them() {
        let doc = model_with_a_sheet_and_a_detail();
        let copy = template_copy(&doc, true);
        assert_eq!(copy.state().objects.len(), doc.state().objects.len());
    }

    #[test]
    fn the_built_in_templates_are_named_and_set_up_in_their_units() {
        assert_eq!(built_in_names()[0], "Empty");
        assert!(built_in("Empty").is_none());
        let mm = built_in(ARCHITECTURE_MILLIMETRES).unwrap();
        assert_eq!(mm.state().unit, Unit::Millimetres);
        let m = built_in(ARCHITECTURE_METRES).unwrap();
        assert_eq!(m.state().unit, Unit::Metres);
        assert!(mm.state().layers.len() >= 6);
        assert_eq!(mm.state().layouts.len(), 2);
        assert_eq!(mm.state().levels.highest_first().len(), 1);
        assert!(mm.state().objects.is_empty());
    }

    #[test]
    fn a_template_opens_as_a_new_unsaved_model_and_a_missing_one_fails() {
        let dir = std::env::temp_dir().join(format!("curva-template-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("office.curva");
        let doc = model_with_a_sheet_and_a_detail();
        save_template(&doc, &path, false).unwrap();
        let opened = open_template(&path).unwrap();
        assert!(opened.path().is_none(), "a template has no location");
        assert!(!opened.unsaved_changes(), "and is not marked changed");
        assert!(open_template(&dir.join("missing.curva")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

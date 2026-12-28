//! File templates: a model's set-up (units, layers, levels, styles, views, sheets) kept as the start
//! of new files; `New` offers them. A file template is a `.curva` file in Curva's own folder and is
//! called by its file's name. Without its objects it still keeps its sheets with what is drawn on
//! them, title block and details, so only the model is left out. (Set-ups for sheets, which the
//! Layouts panel offers, are sheet templates and something else.)

use crate::file_error::FileError;
use crate::layouts::paper_size;
use crate::{Document, Unit};
use std::path::{Path, PathBuf};
use std::sync::RwLock;

/// The name of the start with nothing in it.
pub const EMPTY: &str = "Empty";
/// The name of the template that comes with Curva for millimetre models.
pub const ARCHITECTURE_MILLIMETRES: &str = "Architecture, millimeters";
/// The name of the template that comes with Curva for metre models.
pub const ARCHITECTURE_METRES: &str = "Architecture, meters";
/// The names that come with Curva, in the order `New` lists them.
pub const BUILT_IN: [&str; 3] = [EMPTY, ARCHITECTURE_MILLIMETRES, ARCHITECTURE_METRES];

/// The layers of the built-in architecture templates.
const LAYERS: [&str; 7] = [
    "Walls",
    "Slabs",
    "Doors",
    "Windows",
    "Furniture",
    "Dimensions",
    "Text",
];

/// Where people's own file templates are; none until the window says ([`use_folder`]).
static FOLDER: RwLock<Option<PathBuf>> = RwLock::new(None);

/// Keeps people's own file templates in `folder`, which need not exist yet: saving makes it.
pub fn use_folder(folder: PathBuf) {
    if let Ok(mut held) = FOLDER.write() {
        *held = Some(folder);
    }
}

/// The folder of people's own file templates, if Curva keeps one here.
#[must_use]
pub fn folder() -> Option<PathBuf> {
    FOLDER.read().ok()?.clone()
}

/// Whether `name` is one that comes with Curva, in any case.
#[must_use]
pub fn is_built_in(name: &str) -> bool {
    BUILT_IN
        .iter()
        .any(|held| held.eq_ignore_ascii_case(name.trim()))
}

/// The names of the file templates in `folder`, in order; none when it is missing.
#[must_use]
pub fn names_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            let ending = path.extension();
            ending.is_some_and(|ending| ending.eq_ignore_ascii_case("curva"))
        })
        .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
        .collect();
    names.sort_by_key(|name| (name.to_lowercase(), name.clone()));
    names
}

/// The file of the file template called `name`: in `folder`, or where `name` says when it is a
/// location itself, as scripts give it.
#[must_use]
pub fn file_of(name: &str, folder: Option<&Path>) -> Option<PathBuf> {
    let given = Path::new(name.trim());
    if given.is_absolute() {
        return Some(given.with_extension("curva"));
    }
    let stem = crate::style::file_stem(name);
    Some(folder?.join(format!("{stem}.curva")))
}

/// The copy of `doc` a template keeps: all of it when `with_objects`, else without the model's
/// objects, though with what is drawn on its sheets.
#[must_use]
pub fn template_copy(doc: &Document, with_objects: bool) -> Document {
    // `Document` is not `Clone`: the parts a file keeps are copied, the undo history is not.
    let mut copy = Document {
        state: doc.state.clone(),
        views: doc.views.clone(),
        cplanes: doc.cplanes.clone(),
        styles: doc.styles.clone(),
        ..Document::default()
    };
    if !with_objects {
        let objects = copy.state.objects.iter();
        let model: Vec<u64> = objects
            .filter(|o| o.space.is_none())
            .map(|o| o.id)
            .collect();
        copy.remove(&model);
    }
    copy
}

/// Writes `doc` as a template file at `path`, with or without its objects, making the folder if it is
/// not there. The model's own location is not changed.
///
/// # Errors
///
/// When the file cannot be written.
pub fn save_template(doc: &Document, path: &Path, with_objects: bool) -> Result<(), FileError> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| FileError(e.to_string()))?;
    }
    template_copy(doc, with_objects).write_copy(path)
}

/// The file template called `name`, one of Curva's or one in `folder`, as a new model; `None` for
/// "Empty".
///
/// # Errors
///
/// When it is one's own and its file is missing or damaged.
pub fn start(name: &str, folder: Option<&Path>) -> Result<Option<Document>, FileError> {
    if is_built_in(name) {
        return Ok(built_in(name));
    }
    let missing = || FileError("there is no folder of file templates".to_owned());
    open_template(&file_of(name, folder).ok_or_else(missing)?).map(Some)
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

/// A built-in template by name, or None for "Empty" and any other name.
#[must_use]
pub fn built_in(name: &str) -> Option<Document> {
    let is = |held: &str| held.eq_ignore_ascii_case(name.trim());
    if is(ARCHITECTURE_MILLIMETRES) {
        Some(architecture(Unit::Millimetres))
    } else if is(ARCHITECTURE_METRES) {
        Some(architecture(Unit::Metres))
    } else {
        None
    }
}

/// The architecture set-up in `unit`: the usual layers, a ground floor and an A3 and an A1 sheet.
fn architecture(unit: Unit) -> Document {
    let mut doc = Document::default();
    doc.set_unit(unit, false);
    for layer in LAYERS {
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
        let spaces: Vec<_> = copy.state().objects.iter().map(|o| o.space).collect();
        let sheet = copy.state().layouts[0].id;
        assert_eq!(spaces, [Some(sheet)], "only what is drawn on the sheet");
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
        let layer = doc.add_layer("Frames".to_owned());
        let held = std::sync::Arc::make_mut(doc.state.object_mut(frame).unwrap());
        held.layer = layer;
        held.colour = Some([1.0, 0.0, 0.0]);
        let drawn = doc.state().object(frame).cloned();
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
                view: None,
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
        assert_eq!(
            Some(kept),
            drawn.as_ref(),
            "its layer, colour and weight too"
        );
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
        assert_eq!(BUILT_IN[0], "Empty");
        assert!(is_built_in("empty") && !is_built_in("Office"));
        assert!(built_in("Empty").is_none());
        let mm = built_in(ARCHITECTURE_MILLIMETRES).unwrap();
        assert_eq!(mm.state().unit, Unit::Millimetres);
        let m = built_in(ARCHITECTURE_METRES).unwrap();
        assert_eq!(m.state().unit, Unit::Metres);
        assert!(LAYERS.iter().all(|l| mm.state().layer_named(l).is_some()));
        assert_eq!(mm.state().layouts.len(), 2);
        assert_eq!(mm.state().levels.highest_first().len(), 1);
        assert!(mm.state().objects.is_empty());
    }

    #[test]
    fn a_template_opens_as_a_new_unsaved_model_and_a_missing_one_fails() {
        let dir = std::env::temp_dir().join(format!("curva-template-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The folder need not be there.
        let folder = dir.join("file-templates");
        let path = file_of("Office: A3", Some(&folder)).unwrap();
        let doc = model_with_a_sheet_and_a_detail();
        save_template(&doc, &path, false).unwrap();
        let opened = open_template(&path).unwrap();
        assert!(opened.path().is_none(), "a template has no location");
        assert!(!opened.unsaved_changes(), "and is not marked changed");
        assert_eq!(names_in(&folder), ["Office_ A3"]);
        assert!(start("Office_ A3", Some(&folder)).unwrap().is_some());
        assert!(start("Empty", Some(&folder)).unwrap().is_none());
        assert!(start("Missing", Some(&folder)).is_err());
        std::fs::write(folder.join("Damaged.curva"), "no model").unwrap();
        assert!(start("Damaged", Some(&folder)).is_err());
        assert!(start("Office", None).is_err(), "no folder here");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

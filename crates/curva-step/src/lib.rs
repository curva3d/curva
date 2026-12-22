//! STEP files (`.stp`, `.step`) on Curva's list of formats (spec `docs/specs/file-formats.md`
//! §3), moved unchanged from the file commands. `Export` and `ExportSelected` write surfaces,
//! polysurfaces and solids exact, through the kernel's STEP writer (spec
//! `docs/specs/export-formats.md`, step 1). Curves, block copies, annotation, meshes and SubDs are
//! left out and counted (meshes as faceted solids come later, spec §8 step 6).

use curva_document::formats::{Done, Format};
use curva_document::{Document, Shape};
use curva_kernel::step::{StepPart, StepSchema, write_step};
use std::collections::BTreeMap;
use std::path::Path;

/// STEP files, as the list holds them: written only, in the default schema.
#[must_use]
pub fn format() -> Format {
    Format {
        export: Some(export),
        ..Format::new("files.step", &["stp", "step"])
    }
}

fn export(doc: &Document, only: Option<&[u64]>, path: &Path, shown: &str) -> Result<Done, String> {
    let summary = write_step_file(doc, only, path, StepSchema::default())?;
    Ok(Done {
        key: "done.export_cad",
        args: vec![shown.to_owned(), summary],
    })
}

/// Whether a path names a STEP file.
pub fn is_step(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("stp") || e.eq_ignore_ascii_case("step"))
}

/// The model's surfaces and solids, or those among the objects in `only`, written to a STEP file
/// in `schema`, through a partial file renamed into place. Returns a summary for the command line:
/// how many were written and how many left out.
///
/// # Errors
/// When nothing could be written, or the file cannot be saved.
pub fn write_step_file(
    doc: &Document,
    only: Option<&[u64]>,
    path: &Path,
    schema: StepSchema,
) -> Result<String, String> {
    let mut parts = Vec::new();
    let mut other: BTreeMap<&'static str, usize> = BTreeMap::new();
    for object in &doc.state().objects {
        if only.is_some_and(|ids| !ids.contains(&object.id))
            || (only.is_none() && (object.space.is_some() || object.hidden))
        {
            continue;
        }
        match &object.shape {
            Shape::Body(body) => parts.push(StepPart {
                body,
                name: (!object.name.is_empty()).then_some(object.name.as_str()),
            }),
            Shape::Curve(_) => count(&mut other, "curves"),
            Shape::Instance(_) | Shape::Opo(_) => count(&mut other, "blocks and OPO objects"),
            Shape::Annotation(_) => count(&mut other, "annotation"),
            Shape::Mesh(_) => count(&mut other, "meshes"),
            Shape::SubD(_) => count(&mut other, "SubDs"),
        }
    }
    if parts.is_empty() {
        return Err("there are no surfaces or solids to write".to_owned());
    }
    let name = path.file_name().and_then(|n| n.to_str());
    let file = write_step(&parts, schema, doc.state().unit.millimetres(), name)
        .map_err(|e| e.to_string())?;
    let partial = path.with_extension("partial");
    std::fs::write(&partial, file.text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, path).map_err(|e| e.to_string())?;
    let refused = file.left_out.len();
    let mut left_out: Vec<String> = other
        .iter()
        .map(|(kind, n)| format!("{n} {kind}"))
        .collect();
    if refused > 0 {
        left_out.push(format!("{refused} surfaces and solids the kernel refused"));
    }
    Ok(if left_out.is_empty() {
        format!("{} surfaces and solids", file.written)
    } else {
        // Say what was left out, so a file without it is never taken for a complete one (#1153).
        format!(
            "{} surfaces and solids; left out: {}",
            file.written,
            left_out.join(", ")
        )
    })
}

/// Counts one more object of `kind` left out of the file.
fn count(other: &mut BTreeMap<&'static str, usize>, kind: &'static str) {
    *other.entry(kind).or_default() += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Body;

    #[test]
    fn step_files_are_known_by_their_extension() {
        assert!(is_step(Path::new("part.STP")));
        assert!(is_step(Path::new("part.step")));
        assert!(!is_step(Path::new("part.stl")));
    }

    #[test]
    fn a_model_and_a_selection_are_written() {
        let mut doc = Document::default();
        let a = doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        doc.add_body(Body::sphere([30.0, 0.0, 0.0], 5.0).unwrap());
        let dir = std::env::temp_dir().join(format!("curva-step-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let all = dir.join("all.stp");
        let summary = write_step_file(&doc, None, &all, StepSchema::Ap214).unwrap();
        assert_eq!(summary, "2 surfaces and solids");
        let text = std::fs::read_to_string(&all).unwrap();
        assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 2);
        let one = dir.join("one.step");
        write_step_file(&doc, Some(&[a]), &one, StepSchema::Ap214).unwrap();
        let text = std::fs::read_to_string(&one).unwrap();
        assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn objects_a_step_file_cannot_hold_are_named_in_the_summary() {
        use curva_kernel::Curve;
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        let line = Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap();
        doc.add_on(line.clone(), None);
        doc.add_on(line, None);
        let dir = std::env::temp_dir().join(format!("curva-step-named-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("named.stp");
        let summary = write_step_file(&doc, None, &path, StepSchema::Ap214).unwrap();
        assert_eq!(summary, "1 surfaces and solids; left out: 2 curves");
        std::fs::remove_dir_all(&dir).ok();
    }
}

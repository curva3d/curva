//! STEP files (`.stp`, `.step`) on Curva's list of formats (spec `docs/specs/file-formats.md`
//! §3), moved unchanged from the file commands. `Export` and `ExportSelected` write surfaces,
//! polysurfaces and solids exact, through the kernel's STEP writer (spec
//! `docs/specs/export-formats.md`, step 1). Curves, block copies, annotation, meshes and SubDs are
//! left out and counted (meshes as faceted solids come later, spec §8 step 6).

use curva_document::formats::{Done, Format};
use curva_document::{Document, Shape};
use curva_kernel::Similarity;
use curva_kernel::step::{StepPart, StepSchema, write_step};
use std::collections::BTreeMap;
use std::path::Path;

/// STEP files, as the list holds them: written only, in the default schema.
#[must_use]
pub fn format() -> Format {
    Format {
        import: Some(import),
        export: Some(export),
        ..Format::new("files.step", &["stp", "step"])
    }
}

/// Reads the solids of a STEP file into the open model, scaled from the file's millimetres to the
/// model's units, each with the name the file gives it. Solids that cannot be read are named with
/// their reasons in the message, and the rest still come in.
fn import(doc: &mut Document, path: &Path, shown: &str) -> Result<Done, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
    let read = curva_kernel::step_import::read_step(&bytes).map_err(|e| e.0)?;
    if read.solids.is_empty() && read.skipped.is_empty() {
        return Err(format!("{shown}: the file holds no solids"));
    }
    let model_mm = doc.state().unit.millimetres();
    let to_model = Similarity::scaling([0.0; 3], 1.0 / model_mm);
    let mut ids = Vec::with_capacity(read.solids.len());
    for solid in read.solids {
        let body = if model_mm == 1.0 {
            solid.body
        } else {
            solid.body.mapped(&to_model)
        };
        let id = doc.add_body(body);
        if let Some(name) = solid.name {
            doc.rename(&[id], &name);
        }
        ids.push(id);
    }
    let summary = if read.skipped.is_empty() {
        format!("{} solids", ids.len())
    } else {
        let left: Vec<String> = read
            .skipped
            .iter()
            .map(|s| format!("#{} ({})", s.item, s.reason))
            .collect();
        format!(
            "{} solids; left out {} with reasons: {}",
            ids.len(),
            left.len(),
            left.join("; ")
        )
    };
    Ok(Done {
        key: "done.import_cad",
        args: vec![shown.to_owned(), summary],
    })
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
    // The built solids of walls, doors and block instances, owned here so the parts can borrow them.
    let mut built: Vec<(curva_kernel::Body, Option<String>)> = Vec::new();
    let mut parts = Vec::new();
    let mut other: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut layers_kept = false;
    for object in &doc.state().objects {
        if only.is_some_and(|ids| !ids.contains(&object.id))
            || (only.is_none() && (object.space.is_some() || object.hidden))
        {
            continue;
        }
        match &object.shape {
            Shape::Body(_) => {}
            Shape::Curve(_) => count(&mut other, "curves"),
            Shape::Instance(_) | Shape::Opo(_) => {
                let instance = match &object.shape {
                    Shape::Instance(instance) => Some(*instance),
                    _ => doc.opo_object(object.id).and_then(|o| o.instance()),
                };
                let name = (!object.name.is_empty()).then(|| object.name.clone());
                let mut found = 0;
                for (shape, _) in instance.iter().flat_map(|i| doc.instance_shapes(i)) {
                    if let Some(body) = shape.body() {
                        built.push((body.clone(), name.clone()));
                        found += 1;
                    }
                }
                if found == 0 {
                    count(&mut other, "blocks and OPO objects without solids");
                }
            }
            Shape::Annotation(_) => count(&mut other, "annotation"),
            Shape::Mesh(_) => count(&mut other, "meshes"),
            Shape::SubD(_) => count(&mut other, "SubDs"),
        }
    }
    for object in &doc.state().objects {
        if only.is_some_and(|ids| !ids.contains(&object.id))
            || (only.is_none() && (object.space.is_some() || object.hidden))
        {
            continue;
        }
        if let Shape::Body(body) = &object.shape {
            layers_kept |= doc.state().layer_path(object.layer) != "Default";
            parts.push(StepPart {
                body,
                name: (!object.name.is_empty()).then_some(object.name.as_str()),
            });
        }
    }
    for (body, name) in &built {
        parts.push(StepPart {
            body,
            name: name.as_deref(),
        });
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
    // A STEP file written here has no layers, so a model's layers say so in the summary (#1153).
    if layers_kept {
        left_out.push("layers (not written to STEP)".to_owned());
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
    use curva_document::Unit;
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
    fn layers_a_step_file_cannot_hold_are_named_in_the_summary() {
        let mut doc = Document::default();
        let walls = doc.add_layer("Walls".to_owned());
        let body = doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        doc.move_to_layer(&[body], walls);
        let dir = std::env::temp_dir().join(format!("curva-step-layers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("layers.stp");
        let summary = write_step_file(&doc, None, &path, StepSchema::Ap214).unwrap();
        assert_eq!(
            summary,
            "1 surfaces and solids; left out: layers (not written to STEP)"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_block_instance_is_written_as_its_solids_not_left_out() {
        let mut doc = Document::default();
        let id = doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        let (definition, _) = doc.define_block("Seat".to_owned(), [0.0; 3], &[id]);
        doc.insert_block(
            definition,
            curva_document::blocks::moved_by([50.0, 0.0, 0.0]),
        );
        let dir = std::env::temp_dir().join(format!("curva-step-block-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("block.stp");
        let summary = write_step_file(&doc, None, &path, StepSchema::Ap214).unwrap();
        assert!(!summary.contains("left out"), "{summary}");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.matches("MANIFOLD_SOLID_BREP(").count() >= 1,
            "{summary}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_model_on_the_default_layer_says_nothing_about_layers() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        let dir = std::env::temp_dir().join(format!("curva-step-default-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("default.stp");
        let summary = write_step_file(&doc, None, &path, StepSchema::Ap214).unwrap();
        assert_eq!(summary, "1 surfaces and solids");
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

    /// A file written by Curva (in millimetres) and read back by the Import command's reader.
    fn written_file(name: &str, doc: &Document) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("curva-step-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        write_step_file(doc, None, &path, StepSchema::default()).unwrap();
        path
    }

    #[test]
    fn a_step_file_comes_in_as_solids_with_their_names() {
        let mut written = Document::default();
        written.add_body(Body::cuboid([0.0; 3], [10.0; 3]).unwrap());
        let a = written.add_body(Body::sphere([30.0, 0.0, 0.0], 5.0).unwrap());
        written.rename(&[a], "Ball");
        let path = written_file("parts.stp", &written);
        let mut doc = Document::default();
        let done = import(&mut doc, &path, "parts.stp").unwrap();
        assert_eq!(done.key, "done.import_cad");
        assert_eq!(done.args[1], "2 solids");
        assert_eq!(doc.state().objects.len(), 2);
        assert!(doc.state().objects.iter().any(|o| o.name == "Ball"));
        let volume: f64 = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| match &o.shape {
                Shape::Body(b) => b.volume().ok(),
                _ => None,
            })
            .sum();
        let expected = 1000.0 + 4.0 / 3.0 * std::f64::consts::PI * 125.0;
        assert!(
            (volume - expected).abs() / expected < 1e-3,
            "{volume} vs {expected}"
        );
    }

    #[test]
    fn a_file_is_scaled_to_a_model_in_metres() {
        let mut written = Document::default();
        written.add_body(Body::cuboid([0.0; 3], [2000.0; 3]).unwrap());
        let path = written_file("two_metres.stp", &written);
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        import(&mut doc, &path, "two_metres.stp").unwrap();
        let volume = match &doc.state().objects[0].shape {
            Shape::Body(b) => b.volume().unwrap(),
            _ => panic!("a body"),
        };
        assert!(
            (volume - 8.0).abs() < 1e-6,
            "2 m cube is 8 m^3, got {volume}"
        );
    }

    /// Writes a cube of `side` units into a file, then declares the file's length unit as
    /// `declared`: `"mm"`, `"m"` or `"in"`. The numbers stay as they were written.
    fn cube_file_in(name: &str, side: f64, declared: &str) -> std::path::PathBuf {
        let mut written = Document::default();
        written.add_body(Body::cuboid([0.0; 3], [side; 3]).unwrap());
        let path = written_file(name, &written);
        let text = std::fs::read_to_string(&path).unwrap();
        let mm = "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.))";
        let swapped = match declared {
            "mm" => text.clone(),
            "m" => text.replace(mm, "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.))"),
            "in" => text.replace(
                mm,
                "(CONVERSION_BASED_UNIT('INCH',#99902) LENGTH_UNIT() NAMED_UNIT(*))",
            ),
            other => panic!("no such unit {other}"),
        };
        assert!(
            declared == "mm" || swapped != text,
            "the writer's unit line is not as expected"
        );
        let swapped = if declared == "in" {
            // The unit's measure goes in the data section, the last section that ends.
            let end = swapped.rfind("ENDSEC;").unwrap();
            format!(
                "{}#99902=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#99903);\n\
                 #99903=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));\n{}",
                &swapped[..end],
                &swapped[end..]
            )
        } else {
            swapped
        };
        std::fs::write(&path, swapped).unwrap();
        path
    }

    /// The volume of the one body in `doc`, in cubic model units.
    fn only_volume(doc: &Document) -> f64 {
        match &doc.state().objects[0].shape {
            Shape::Body(b) => b.volume().unwrap(),
            _ => panic!("a body"),
        }
    }

    #[test]
    fn a_file_in_metres_or_inches_comes_in_at_its_own_size_in_a_mm_model() {
        // A 2 unit cube: 2 m is 2000 mm, 2 in is 50.8 mm.
        let path = cube_file_in("two_metres_in_mm.stp", 2.0, "m");
        let mut doc = Document::default();
        import(&mut doc, &path, "two_metres_in_mm.stp").unwrap();
        let v = only_volume(&doc);
        assert!((v - 8.0e9).abs() / 8.0e9 < 1e-6, "2 m cube in mm: {v}");

        let path = cube_file_in("two_inches_in_mm.stp", 2.0, "in");
        let mut doc = Document::default();
        import(&mut doc, &path, "two_inches_in_mm.stp").unwrap();
        let v = only_volume(&doc);
        let expected = 50.8_f64.powi(3);
        assert!(
            (v - expected).abs() / expected < 1e-6,
            "2 in cube in mm: {v}"
        );
    }

    #[test]
    fn a_file_in_metres_or_inches_comes_in_at_its_own_size_in_a_metre_model() {
        let path = cube_file_in("two_inches_in_m.stp", 2.0, "in");
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        import(&mut doc, &path, "two_inches_in_m.stp").unwrap();
        let v = only_volume(&doc);
        let expected = 0.0508_f64.powi(3);
        assert!(
            (v - expected).abs() / expected < 1e-6,
            "2 in cube in m: {v}"
        );

        let path = cube_file_in("two_metres_in_m.stp", 2.0, "m");
        let mut doc = Document::default();
        doc.set_unit(Unit::Metres, false);
        import(&mut doc, &path, "two_metres_in_m.stp").unwrap();
        let v = only_volume(&doc);
        assert!((v - 8.0).abs() < 1e-6, "2 m cube in m: {v}");
    }

    #[test]
    fn a_file_that_is_not_step_is_an_error_that_names_it() {
        let dir = std::env::temp_dir().join(format!("curva-step-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("junk.stp");
        std::fs::write(&path, b"not a step file at all").unwrap();
        let err = import(&mut Document::default(), &path, "junk.stp").unwrap_err();
        assert!(err.contains("Not a readable STEP file"), "{err}");
    }
}

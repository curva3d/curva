//! Rhino `.3dm` files at the command line (spec `docs/specs/3dm-files.md` §3), AutoCAD's `.dxf`
//! and `.dwg` (spec `drawing-output.md` §3), and SketchUp's `.skp` (read only): `Import`,
//! `Export`, `ExportSelected`, and the `.3dm`, `.dxf`, `.dwg` and `.skp` side of `Open` and
//! `SaveAs`.

use crate::commands::{ask_objects, unexpected};
use crate::{
    Answer, Command, Finish, Kind, Message, PrintJob, PrintTo, Request, Step, ViewRequest, Working,
};
use curva_document::Document;
use curva_document::progress::Job;
use std::path::{Path, PathBuf};

/// The model's file name without its extension, for a save dialog's name field.
pub fn model_name(doc: &Document) -> Option<String> {
    doc.path()
        .and_then(Path::file_stem)
        .map(|stem| stem.to_string_lossy().into_owned())
}

/// A path as typed, without the quotes a pasted one may have.
fn typed(text: &str) -> PathBuf {
    PathBuf::from(text.trim().trim_matches('"'))
}

fn failed(error: impl std::fmt::Display) -> Step {
    Step::Failed(Message::with("error.file", vec![error.to_string()]))
}

/// What a format on the model's list reports, for the command bar.
fn done(result: Result<curva_document::formats::Done, String>) -> Step {
    match result {
        Ok(done) => Step::Done(Some(Message::with(done.key, done.args))),
        // A refusal the exporter keys by its message key, shown from the text file.
        Err(error) if error == NO_MESHES => Step::Failed(Message::new(NO_MESHES)),
        Err(error) if error == STEP_NONE => Step::Failed(Message::new(STEP_NONE)),
        Err(error) => Step::Failed(super::open::file_failed(error)),
    }
}

/// The message key a mesh export refuses with when there is nothing to mesh.
pub const NO_MESHES: &str = "error.mesh_none";

/// The message key a STEP export is refused with when there is no surface or solid to write.
const STEP_NONE: &str = "error.step_none";

/// `Import`: a `.3dm`, `.curva`, `.dxf` or `.dwg` file's contents added to the model, its layers
/// merged by name.
#[derive(Default)]
pub struct Import {
    /// A file to read once its format's options are given (issue #432).
    waiting: Option<String>,
}

impl Command for Import {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => Step::Ask(Request::file_to_open(
                "prompt.import.path",
                doc.formats().importing(),
            )),
            Some(Answer::Path(text)) => {
                if let Some(ask) = super::open::options_asked(doc, &text) {
                    self.waiting = Some(text);
                    return ask;
                }
                Self::read(doc, &text)
            }
            Some(Answer::Empty) => match self.waiting.take() {
                Some(text) => Self::read(doc, &text),
                None => unexpected(),
            },
            Some(_) => unexpected(),
        }
    }
}

impl Import {
    /// The file typed, read into the model by its format, or as Curva's own file.
    fn read(doc: &mut Document, text: &str) -> Step {
        let path = typed(text);
        // Anything else is read as Curva's own file, the first on the list.
        let import = doc
            .formats()
            .of(&path)
            .and_then(|f| f.import)
            .or_else(|| doc.formats().all().first().and_then(|f| f.import));
        let Some(import) = import else {
            return failed("not a kind of file Curva can import");
        };
        // Read into a copy of the model on its own thread, so the interface keeps answering and
        // shows how far along it is (#480); the copy's model and views then become the model's.
        let mut copy = doc.settings_copy();
        copy.restore(doc.state().clone());
        let name = path
            .file_name()
            .map_or_else(|| text.to_owned(), |n| n.to_string_lossy().into_owned());
        let job = Job::start("job.import", vec![name]);
        Step::Working(Working::spawn(job, move || {
            let result = import(&mut copy, &path, &path.display().to_string());
            let finish: Finish = Box::new(move |doc: &mut Document| {
                if result.is_ok() {
                    let mut copy = copy;
                    doc.restore(copy.state().clone());
                    // Solids read quickly are healed in the model they came into (#476).
                    doc.queue_repairs(copy.take_repairs());
                    for view in copy.views() {
                        if doc.saved_view(&view.name).is_none() {
                            doc.save_view(view.clone());
                        }
                    }
                    for plane in copy.cplanes() {
                        if doc.saved_cplane(&plane.name).is_none() {
                            doc.save_cplane(plane.clone());
                        }
                    }
                }
                done(result)
            });
            finish
        }))
    }
}

/// `Export` and `ExportSelected`: the model, or the chosen objects, written as `.3dm`, `.dxf` or
/// `.dwg`.
#[derive(Default)]
pub struct Export {
    selected: bool,
    chosen: Option<Vec<u64>>,
    /// A file to write once the mesh settings are given, for a format that meshes (#387).
    meshing: Option<PathBuf>,
    /// A DXF or DWG file of an open layout, waiting for how the layout is drawn.
    drawn: Option<PathBuf>,
    /// A `.dwg` file waiting for its version (the Version option, as AutoCAD's years), and whether
    /// its layout is drawn as on its sheet.
    versioning: Option<(PathBuf, bool)>,
}

/// The `.dwg` versions the Version option offers, by year, oldest first: the same order as
/// `curva_dxf::DwgVersion::ALL`, whose place is the number the document remembers.
const DWG_YEARS: [&str; 6] = ["2000", "2004", "2007", "2010", "2013", "2018"];

/// The key the chosen `.dwg` version is remembered under for the session.
const DWG_VERSION_KEY: &str = curva_document::formats::DWG_VERSION_KEY;

/// How a DXF or DWG file of an open layout draws it: as drawn on its sheet (the default, Enter), or
/// live from the model in viewports, as the export has always written it.
const DRAWN_MODES: [&str; 2] = ["As drawn", "Live model views"];

/// The key the chosen drawing mode is remembered under for the session.
const DRAWN_KEY: &str = curva_document::formats::DRAWN_KEY;

/// `ExportSelected`.
#[derive(Default)]
pub struct ExportSelected(Export);

impl Command for ExportSelected {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        self.0.selected = true;
        self.0.step(doc, answer)
    }
}

impl Export {
    /// The model, or the chosen objects, written to the file typed.
    fn write(&mut self, doc: &mut Document, text: &str) -> Step {
        let mut path = typed(text);
        // No extension: the first kind `Export` offers, as its dialog does.
        if path.extension().is_none()
            && let Some((_, extensions)) = doc.formats().exporting().first()
        {
            path.set_extension(extensions[0]);
        }
        // A DXF or DWG of an open layout asks first how the layout is drawn. A model with no layout
        // open, and a selection, export as they always have.
        if !self.selected && doc.space().is_some() && is_sheet_file(&path) {
            self.drawn = Some(path);
            let mut ask = Request::new("prompt.export.drawn", Kind::Choice);
            ask.allow_empty = true;
            ask.options = DRAWN_MODES.to_vec();
            return Step::Ask(ask);
        }
        self.then_version(doc, path, false)
    }

    /// The version question for a `.dwg`, then the rest, with how the layout is drawn.
    fn then_version(&mut self, doc: &mut Document, path: PathBuf, as_drawn: bool) -> Step {
        // A `.dwg` asks for its version: Enter keeps the one remembered for the session.
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("dwg"))
        {
            self.versioning = Some((path, as_drawn));
            let mut ask = Request::new("prompt.export.dwg_version", Kind::Choice);
            ask.allow_empty = true;
            ask.options = DWG_YEARS.to_vec();
            return Step::Ask(ask);
        }
        self.finish(doc, path, as_drawn)
    }

    /// The file itself: the mesh settings a meshing format asks for first, then the sheet as drawn
    /// or the model as it has always been written.
    fn finish(&mut self, doc: &mut Document, path: PathBuf, as_drawn: bool) -> Step {
        // A format that meshes asks for the mesh settings first, in the interface's panel.
        if doc.formats().of(&path).is_some_and(|f| f.meshes) {
            self.meshing = Some(path);
            return Step::Ask(Request::panel_step(
                "prompt.export.mesh",
                crate::Panel::MeshSettings,
            ));
        }
        if as_drawn {
            let Some(sheet) = doc.space() else {
                return Step::Failed(Message::new("error.export_svg_no_layouts"));
            };
            return Step::View(ViewRequest::Print(PrintJob {
                layouts: vec![sheet],
                black: false,
                to: PrintTo::Sheets(path.display().to_string()),
            }));
        }
        self.written(doc, &path)
    }

    /// The model, or the chosen objects, written to `path` by its format.
    fn written(&self, doc: &Document, path: &Path) -> Step {
        let path = path.to_path_buf();
        if let Some(export) = doc.formats().of(&path).and_then(|f| f.export) {
            let chosen = self.chosen.as_deref();
            // Rhino, DXF and DWG files keep hidden objects as hidden: the model or selection is written whole.
            if keeps_hidden(&path) {
                return done(export(doc, chosen, &path, &path.display().to_string()));
            }
            return without_hidden(doc, chosen, &path, export);
        }
        if doc.formats().of(&path).is_some_and(|f| f.drawing.is_some()) {
            // A drawing: the open layout, as it prints, or every layout from the model.
            if self.selected {
                return Step::Failed(Message::new("error.export_svg_selected"));
            }
            let layouts = match doc.space() {
                Some(sheet) => vec![sheet],
                None => doc.layouts().iter().map(|l| l.id).collect(),
            };
            if layouts.is_empty() {
                return Step::Failed(Message::new("error.export_svg_no_layouts"));
            }
            return Step::View(ViewRequest::Print(PrintJob {
                layouts,
                black: false,
                to: PrintTo::Svg(path.display().to_string()),
            }));
        }
        Step::Failed(Message::with(
            "error.export_kind",
            vec![path.display().to_string()],
        ))
    }
}

impl Command for Export {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        if let Some(path) = self.drawn.take() {
            // Enter keeps the mode remembered for the session; as drawn at first.
            let as_drawn = match answer {
                Some(Answer::Option(mode)) => match DRAWN_MODES.iter().position(|m| *m == mode) {
                    Some(index) => {
                        doc.remember(DRAWN_KEY, index as f64);
                        index == 0
                    }
                    None => return unexpected(),
                },
                Some(Answer::Empty) | None => !doc.export_choices().drawn_live,
                Some(_) => return unexpected(),
            };
            return self.then_version(doc, path, as_drawn);
        }
        if let Some((path, as_drawn)) = self.versioning.take() {
            match answer {
                Some(Answer::Option(year)) => match DWG_YEARS.iter().position(|y| *y == year) {
                    Some(index) => doc.remember(DWG_VERSION_KEY, index as f64),
                    None => return unexpected(),
                },
                Some(Answer::Empty) | None => {}
                Some(_) => return unexpected(),
            }
            return self.finish(doc, path, as_drawn);
        }
        match answer {
            Some(Answer::Objects(list)) if self.selected && self.chosen.is_none() => {
                if list.is_empty() {
                    return ask_objects("prompt.export.objects");
                }
                self.chosen = Some(list);
                Step::Ask(Request::file_to_save(
                    "prompt.export.path",
                    doc.formats().exporting(),
                    model_name(doc),
                ))
            }
            None if self.selected => {
                let chosen = doc.selection();
                if chosen.is_empty() {
                    return ask_objects("prompt.export.objects");
                }
                self.chosen = Some(chosen);
                Step::Ask(Request::file_to_save(
                    "prompt.export.path",
                    doc.formats().exporting(),
                    model_name(doc),
                ))
            }
            None => Step::Ask(Request::file_to_save(
                "prompt.export.path",
                doc.formats().exporting(),
                model_name(doc),
            )),
            Some(Answer::Path(text)) => self.write(doc, &text),
            Some(Answer::Empty) if self.meshing.is_some() => match self.meshing.take() {
                Some(path) => self.written(doc, &path),
                None => unexpected(),
            },
            Some(_) => unexpected(),
        }
    }
}

/// Whether a file of this name keeps hidden objects as hidden: Rhino, DXF and DWG files do.
fn keeps_hidden(path: &Path) -> bool {
    path.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case("3dm")
            || e.eq_ignore_ascii_case("dxf")
            || e.eq_ignore_ascii_case("dwg")
    })
}

/// Writes a file in a format that cannot keep hidden objects. The chosen objects, or the model's
/// when none are chosen, are written without the hidden ones, and the done line says how many were
/// left out. Nothing is written when every object is hidden. A whole model is left to the exporter,
/// which also says what it leaves out in paper space.
fn without_hidden(
    doc: &Document,
    chosen: Option<&[u64]>,
    path: &Path,
    export: curva_document::formats::Exporter,
) -> Step {
    let (visible, hidden) = visible_and_hidden(doc, chosen);
    let shown = path.display().to_string();
    if visible.is_empty() {
        let key = if chosen.is_some() {
            "error.export_nothing"
        } else {
            "error.export_model_nothing"
        };
        return Step::Failed(Message::new(key));
    }
    let only = chosen.map(|_| visible.as_slice());
    if hidden == 0 {
        return done(export(doc, only, path, &shown));
    }
    match export(doc, only, path, &shown) {
        Ok(written) => {
            // The exporter's own summary (what else was left out, such as layers) stays in the line.
            let summary = written.args.get(1).cloned().unwrap_or_default();
            Step::Done(Some(Message::with(
                "done.export_left_out",
                vec![
                    visible.len().to_string(),
                    shown,
                    hidden.to_string(),
                    summary,
                ],
            )))
        }
        Err(error) => done(Err(error)),
    }
}

/// The chosen objects (the model's objects when none are chosen) that are shown, and how many
/// are hidden, on a hidden layer or not, and so left out of the file.
fn visible_and_hidden(doc: &Document, chosen: Option<&[u64]>) -> (Vec<u64>, usize) {
    let state = doc.state();
    let mut visible = Vec::new();
    let mut hidden = 0;
    for object in &state.objects {
        let wanted = match chosen {
            Some(ids) => ids.contains(&object.id),
            None => object.space.is_none(),
        };
        if !wanted {
            continue;
        }
        if state.object_shown(object) {
            visible.push(object.id);
        } else {
            hidden += 1;
        }
    }
    (visible, hidden)
}

/// Whether `path` is a DXF or DWG file, the drawing formats that can draw an open layout as a sheet.
fn is_sheet_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dxf") || e.eq_ignore_ascii_case("dwg"))
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;

    fn folder(name: &str) -> std::path::PathBuf {
        let f = std::env::temp_dir().join(format!("curva-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&f).unwrap();
        f
    }

    #[test]
    fn export_then_open_gives_the_model_back() {
        let dir = folder("export3dm");
        let file = dir.join("drawing.3dm");
        let typed = file.display().to_string();
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "line", "0,0", "5,0", "circle", "0,0", "2", "box", "0,0", "3,3", "2", "export",
                &typed,
            ],
        );
        assert!(file.exists());
        let mut other = Document::default();
        run(&mut other, &["open", &typed]);
        assert_eq!(other.state().objects.len(), doc.state().objects.len());
        // Unsaved, named after the file, and never saving over the .3dm.
        assert_eq!(other.path(), Some(dir.join("drawing.curva").as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_adds_to_the_model_and_undo_takes_it_away() {
        let dir = folder("import3dm");
        let typed = dir.join("parts.3dm").display().to_string();
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "5,0", "export", &typed]);
        let before = doc.state().clone();
        let mut processor = run(&mut doc, &["import", &typed]);
        assert_eq!(doc.state().objects.len(), 2);
        // The file's layer is merged with the model's of the same name.
        assert_eq!(doc.state().layers.len(), before.layers.len());
        processor.submit(&mut doc, "undo");
        assert_eq!(doc.state(), &before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_selected_writes_only_the_selection() {
        let dir = folder("exportsel");
        let file = dir.join("one.3dm");
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "5,0", "line", "0,1", "5,1"]);
        let first = doc.state().objects[0].id;
        doc.select(&[first]);
        run(&mut doc, &["exportselected", file.to_str().unwrap()]);
        let model = curva_3dm::read::read(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(model.objects.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rhino_file_says_which_unit_it_is_written_in() {
        let dir = folder("threedmunit");
        let file = dir.join("unit.3dm");
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &["line", "0,0", "5,0", "export", file.to_str().unwrap()],
        );
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("in Millimetres"), "{last}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_dxf_says_which_unit_it_is_written_in() {
        let dir = folder("dxfunit");
        let file = dir.join("unit.dxf");
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &["line", "0,0", "5,0", "export", file.to_str().unwrap()],
        );
        assert!(file.exists());
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("in Millimetres"), "{last}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_selected_with_only_hidden_objects_writes_no_file() {
        let dir = folder("exporthidden");
        let file = dir.join("none.obj");
        let mut doc = Document::default();
        run(&mut doc, &["box", "0,0", "3,3", "2"]);
        let id = doc.state().objects[0].id;
        doc.hide(&[id]);
        doc.select(&[id]);
        let processor = run(&mut doc, &["exportselected", file.to_str().unwrap()]);
        assert!(!file.exists(), "no file for nothing visible");
        assert_eq!(
            processor.log().last().map(String::as_str),
            Some("Nothing to write: the selection has no visible objects, so no file was written.")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_selected_says_how_many_hidden_objects_it_left_out() {
        let dir = folder("exportleft");
        let file = dir.join("some.obj");
        let mut doc = Document::default();
        run(
            &mut doc,
            &["box", "0,0", "3,3", "2", "box", "10,0", "13,3", "2"],
        );
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.hide(&ids[1..]);
        doc.select(&ids);
        let processor = run(&mut doc, &["exportselected", file.to_str().unwrap()]);
        assert!(file.exists());
        assert_eq!(
            processor.log().last().map(String::as_str),
            Some(&*format!(
                "Wrote 1 objects to {}; 1 hidden object(s) were left out. (1 meshes)",
                file.display()
            ))
        );
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            text.lines().filter(|l| l.starts_with("o ")).count(),
            1,
            "OBJ holds the visible box only"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_whole_model_obj_says_how_many_hidden_objects_it_left_out() {
        let dir = folder("exportwholeleft");
        let file = dir.join("model.obj");
        let mut doc = Document::default();
        run(
            &mut doc,
            &["box", "0,0", "3,3", "2", "box", "10,0", "13,3", "2"],
        );
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.hide(&ids[1..]);
        let processor = run(&mut doc, &["export", file.to_str().unwrap()]);
        assert!(file.exists());
        let last = processor.log().last().cloned().unwrap_or_default();
        assert!(last.contains("1 hidden object(s) were left out"), "{last}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An object on a hidden layer counts as hidden, and is left out of an OBJ and a STEP file.
    #[test]
    fn a_hidden_layer_object_is_counted_and_left_out_of_mesh_and_step_files() {
        let dir = folder("exporthiddenlayer");
        let mut doc = Document::default();
        run(
            &mut doc,
            &["box", "0,0", "3,3", "2", "box", "10,0", "13,3", "2"],
        );
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let off = doc.add_layer("Off".to_owned());
        doc.move_to_layer(&ids[1..], off);
        doc.set_layer_visible(off, false);
        for name in ["layers.obj", "layers.step"] {
            let file = dir.join(name);
            let processor = run(&mut doc, &["export", file.to_str().unwrap()]);
            assert!(file.exists(), "{name}");
            let last = processor.log().last().cloned().unwrap_or_default();
            assert!(
                last.contains("1 hidden object(s) were left out"),
                "{name}: {last}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An object in a layout's paper space is counted as left out of a whole model's OBJ and STEP file.
    #[test]
    fn a_paper_space_object_is_counted_in_mesh_and_step_files() {
        let dir = folder("exportpaper");
        let mut doc = Document::default();
        run(&mut doc, &["box", "0,0", "3,3", "2"]);
        let sheet = doc.add_layout(
            "Sheet".to_owned(),
            curva_document::layouts::paper_size("A3").unwrap(),
            true,
        );
        doc.set_space(Some(sheet));
        run(&mut doc, &["box", "10,0", "13,3", "2"]);
        doc.set_space(None);
        for name in ["paper.obj", "paper.step"] {
            let file = dir.join(name);
            let processor = run(&mut doc, &["export", file.to_str().unwrap()]);
            let last = processor.log().last().cloned().unwrap_or_default();
            assert!(last.contains("1 objects in paper space"), "{name}: {last}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_3dm_selection_keeps_hidden_objects_as_hidden_when_read_back() {
        let dir = folder("exporthidden3dm");
        let file = dir.join("kept.3dm");
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "5,0", "line", "0,1", "5,1"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        doc.hide(&ids[1..]);
        doc.select(&ids);
        run(&mut doc, &["exportselected", file.to_str().unwrap()]);
        let model = curva_3dm::read::read(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(model.objects.len(), 2, "hidden objects are written too");
        let hidden = model
            .objects
            .iter()
            .filter(|o| !o.attributes.visible)
            .count();
        assert_eq!(hidden, 1, "one is written as hidden");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saveas_3dm_writes_rhino_and_keeps_saving_curva() {
        let dir = folder("saveas3dm");
        let curva = dir.join("model.curva");
        let rhino = dir.join("model.3dm");
        let mut doc = Document::default();
        doc.save(&curva).unwrap();
        run(
            &mut doc,
            &["line", "0,0", "5,0", "saveas", rhino.to_str().unwrap()],
        );
        assert!(curva_3dm::read::read(&std::fs::read(&rhino).unwrap()).is_ok());
        assert_eq!(doc.path(), Some(curva.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn svg_exports_the_open_layout_or_every_layout_as_drawings() {
        use crate::{PrintJob, PrintTo, ViewRequest};
        let mut doc = Document::default();
        let mut processor = run(&mut doc, &["export", "plan.svg"]);
        assert_eq!(processor.take_view_request(), None, "no layouts to draw");
        run(&mut doc, &["layout", "", "0", "layout", "", "0"]);
        let mut processor = run(&mut doc, &["export", "plan.svg"]);
        assert_eq!(
            processor.take_view_request(),
            Some(ViewRequest::Print(PrintJob {
                layouts: vec![doc.layouts()[1].id],
                black: false,
                to: PrintTo::Svg("plan.svg".to_owned()),
            }))
        );
        doc.set_space(None);
        let mut processor = run(&mut doc, &["export", "plan.svg"]);
        let Some(ViewRequest::Print(job)) = processor.take_view_request() else {
            panic!("no print");
        };
        assert_eq!(job.layouts.len(), 2);
    }

    #[test]
    fn ifc_is_offered_by_export_and_writes_the_model() {
        let dir = folder("ifcfile");
        let file = dir.join("house.ifc");
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "5,0"]);
        run(&mut doc, &["export", file.to_str().unwrap()]);
        let text = std::fs::read_to_string(&file).expect("house.ifc written");
        assert!(text.contains("ISO-10303-21"), "an IFC file: {text:.60}");
        // A line is not a wall or a door: the file holds none, and lists the line instead.
        assert!(!text.contains("=IFCWALL("), "{text:.60}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dxf_and_dwg_go_out_and_open_or_import() {
        let dir = folder("cadfiles");
        let mut doc = Document::default();
        run(&mut doc, &["line", "0,0", "5,0", "circle", "10,10", "3"]);
        for name in ["plan.dxf", "plan.dwg"] {
            let file = dir.join(name);
            let mut export = run(&mut doc, &["export", file.to_str().unwrap()]);
            if name.ends_with(".dwg") {
                // A DWG asks its AutoCAD version: Enter keeps the default.
                export.submit(&mut doc, "");
            }
            assert!(file.exists(), "{name} written");
            let mut opened = Document::default();
            run(&mut opened, &["open", file.to_str().unwrap()]);
            assert_eq!(opened.state().objects.len(), 2, "{name} opened");
            assert_eq!(opened.path(), Some(dir.join("plan.curva").as_path()));
            run(&mut opened, &["import", file.to_str().unwrap()]);
            assert_eq!(opened.state().objects.len(), 4, "{name} imported");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_damaged_3dm_is_refused_and_the_model_kept() {
        let dir = folder("bad3dm");
        let file = dir.join("bad.3dm");
        std::fs::write(&file, b"3D Geometry File Format       70 not really").unwrap();
        let mut doc = Document::default();
        run(
            &mut doc,
            &["line", "0,0", "1,0", "open", "no", file.to_str().unwrap()],
        );
        assert_eq!(doc.state().objects.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

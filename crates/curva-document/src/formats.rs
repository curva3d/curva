//! The list of file formats Curva reads and writes (spec `docs/specs/file-formats.md`). Each
//! format describes itself once and joins the list; the file commands ask the list rather than
//! knowing every format. The list travels with the open model and is never saved.

use crate::Document;
use std::path::Path;
use std::sync::Arc;

/// What a format reports when its work is done: the message's key in `locales/en.txt` and its
/// values, so each format keeps the wording it has always had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    /// The message's key, such as `done.open_3dm`.
    pub key: &'static str,
    /// The values the message shows, in order.
    pub args: Vec<String>,
}

/// Reads a file into a new model. Given the file, how to name it in the message, and the model
/// open now, whose remembered choices (such as a format's import options) it may follow.
pub type Opener = fn(&Path, &str, &Document) -> Result<(Document, Done), String>;
/// Reads a file into the open model.
pub type Importer = fn(&mut Document, &Path, &str) -> Result<Done, String>;
/// Writes the whole model to a file, for `Save` and `SaveAs`.
pub type Saver = fn(&mut Document, &Path, &str) -> Result<Done, String>;
/// Writes the model, or only the objects given, to a file, for `Export` and `ExportSelected`.
pub type Exporter = fn(&Document, Option<&[u64]>, &Path, &str) -> Result<Done, String>;
/// Writes pages the viewport has drawn from layouts to a file. `info` says what the file is about;
/// a format with no use for it ignores it.
pub type PageWriter = fn(&[crate::drawing::Page], &Path, &str, &PageInfo) -> Result<Done, String>;

/// What a printed file says about itself: its title, author and subject. Empty by default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageInfo {
    /// The document's title.
    pub title: String,
    /// Who made it.
    pub author: String,
    /// What it is about.
    pub subject: String,
}

impl Document {
    /// The printed file's properties: the project name as its title, else the open file's name
    /// without its extension; the author and subject only when their user text is set.
    #[must_use]
    pub fn page_info(&self) -> PageInfo {
        let file = self
            .path()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = |key: &str| {
            self.state
                .document_text
                .get(key)
                .cloned()
                .unwrap_or_default()
        };
        let project = text("Project");
        PageInfo {
            title: if project.is_empty() { file } else { project },
            author: text("Author"),
            subject: text("Subject"),
        }
    }
}

/// One kind of file and what Curva can do with it.
#[derive(Clone, Debug)]
pub struct Format {
    /// The key of its name for file dialogs, such as `files.rhino`.
    pub name: &'static str,
    /// Its file extensions, the usual one first, without the dot.
    pub extensions: &'static [&'static str],
    /// Reading a file as a new model, for `Open`.
    pub open: Option<Opener>,
    /// Reading a file into the open model, for `Import`.
    pub import: Option<Importer>,
    /// Writing the model, for `Save` and `SaveAs`.
    pub save: Option<Saver>,
    /// Writing the model or the chosen objects, for `Export` and `ExportSelected`.
    pub export: Option<Exporter>,
    /// Writing printed pages, for `Print` and `ExportPDF` (spec `drawing-output.md` §1).
    pub print: Option<PageWriter>,
    /// Writing layouts as drawings, as `Export` offers them: the open layout, or every one.
    pub drawing: Option<PageWriter>,
    /// Whether writing it meshes the surfaces and solids, so `Export` asks for the mesh settings
    /// first (issue #387).
    pub meshes: bool,
    /// A panel of its options the interface shows before the file is read by `Open` or
    /// `Import`, such as SketchUp's import options (issue #432).
    pub asks: Option<crate::formats::Panel>,
}

/// A panel of a format's options the interface shows (see [`Format::asks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// Rhino's "SketchUp Import Options": how faces come in, joining, and groups.
    SketchUpImport,
}

/// The choices of Rhino 8's "SketchUp Import Options" (issue #432), kept in the model so the
/// SketchUp format reads them and the interface's panel shows them, with Rhino's first settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SketchUpImport {
    /// Faces as flat trimmed surfaces rather than meshes.
    pub trimmed_planes: bool,
    /// Loose edges joined into polylines where they meet.
    pub join_edges: bool,
    /// With trimmed planes, faces that share edges joined into polysurfaces.
    pub join_faces: bool,
    /// Objects inside a group on the group's layer.
    pub group_layers: bool,
    /// Each top-level group's objects grouped.
    pub add_to_groups: bool,
}

impl Default for SketchUpImport {
    fn default() -> Self {
        Self {
            trimmed_planes: false,
            join_edges: true,
            join_faces: true,
            group_layers: false,
            add_to_groups: true,
        }
    }
}

/// Where each SketchUp choice is remembered in the model, as `0` or `1`.
const SKETCHUP_KEYS: [&str; 5] = [
    "skp.trimmedplanes",
    "skp.joinedges",
    "skp.joinfaces",
    "skp.grouplayers",
    "skp.addtogroups",
];

impl SketchUpImport {
    fn bits(self) -> [bool; 5] {
        [
            self.trimmed_planes,
            self.join_edges,
            self.join_faces,
            self.group_layers,
            self.add_to_groups,
        ]
    }

    /// The choices last kept in `doc`, or Rhino's first settings.
    #[must_use]
    pub fn remembered(doc: &Document) -> Self {
        let start = Self::default().bits();
        let on: [bool; 5] = std::array::from_fn(|k| {
            doc.remembered(SKETCHUP_KEYS[k])
                .map_or(start[k], |v| v != 0.0)
        });
        Self {
            trimmed_planes: on[0],
            join_edges: on[1],
            join_faces: on[2],
            group_layers: on[3],
            add_to_groups: on[4],
        }
    }

    /// Keeps these choices in `doc`, for the next SketchUp file read.
    pub fn remember(self, doc: &mut Document) {
        for (key, on) in SKETCHUP_KEYS.iter().zip(self.bits()) {
            doc.remember(key, if on { 1.0 } else { 0.0 });
        }
    }

    /// Whether `doc` holds choices already.
    #[must_use]
    pub fn kept_in(doc: &Document) -> bool {
        doc.remembered(SKETCHUP_KEYS[0]).is_some()
    }
}

impl Format {
    /// A format that can do nothing yet, to fill in.
    #[must_use]
    pub fn new(name: &'static str, extensions: &'static [&'static str]) -> Self {
        Self {
            name,
            extensions,
            open: None,
            import: None,
            save: None,
            export: None,
            print: None,
            drawing: None,
            meshes: false,
            asks: None,
        }
    }

    /// Its name and extensions, as a file dialog lists them.
    #[must_use]
    pub fn listed(&self) -> (&'static str, &'static [&'static str]) {
        (self.name, self.extensions)
    }

    /// Whether a file's location ends in one of its extensions, in any case.
    #[must_use]
    pub fn matches(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| {
            self.extensions
                .iter()
                .any(|ours| e.eq_ignore_ascii_case(ours))
        })
    }
}

/// The formats Curva knows, in the order file dialogs list them.
#[derive(Clone, Debug)]
pub struct Formats(Vec<Format>);

impl Default for Formats {
    /// Curva's own files, which every model knows.
    fn default() -> Self {
        Self(vec![curva()])
    }
}

impl Formats {
    /// No formats at all.
    #[must_use]
    pub fn none() -> Self {
        Self(Vec::new())
    }

    /// Adds a format at the end of the list.
    pub fn add(&mut self, format: Format) {
        self.0.push(format);
    }

    /// Every format, in order.
    #[must_use]
    pub fn all(&self) -> &[Format] {
        &self.0
    }

    /// The format a file is, by its extension, in any case.
    #[must_use]
    pub fn of(&self, path: &Path) -> Option<&Format> {
        self.0.iter().find(|f| f.matches(path))
    }

    /// The formats that can do something, as a file dialog lists them.
    fn listed(
        &self,
        can: impl Fn(&Format) -> bool,
    ) -> Vec<(&'static str, &'static [&'static str])> {
        self.0
            .iter()
            .filter(|f| can(f))
            .map(Format::listed)
            .collect()
    }

    /// What `Open` offers.
    #[must_use]
    pub fn opening(&self) -> Vec<(&'static str, &'static [&'static str])> {
        self.listed(|f| f.open.is_some())
    }

    /// What `Import` offers.
    #[must_use]
    pub fn importing(&self) -> Vec<(&'static str, &'static [&'static str])> {
        self.listed(|f| f.import.is_some())
    }

    /// What `Save` and `SaveAs` offer.
    #[must_use]
    pub fn saving(&self) -> Vec<(&'static str, &'static [&'static str])> {
        self.listed(|f| f.save.is_some())
    }

    /// What `Export` and `ExportSelected` offer.
    #[must_use]
    pub fn exporting(&self) -> Vec<(&'static str, &'static [&'static str])> {
        self.listed(|f| f.export.is_some() || f.drawing.is_some())
    }

    /// What `Print` and `ExportPDF` write to a file.
    #[must_use]
    pub fn printing(&self) -> Vec<(&'static str, &'static [&'static str])> {
        self.listed(|f| f.print.is_some())
    }
}

/// Curva's own `.curva` files: opened as a new model, and saved as the model's own file.
#[must_use]
pub fn curva() -> Format {
    Format {
        open: Some(open_curva),
        save: Some(save_curva),
        ..Format::new("files.curva", &["curva"])
    }
}

fn open_curva(path: &Path, shown: &str, _: &Document) -> Result<(Document, Done), String> {
    let opened = Document::open(path).map_err(|e| e.to_string())?;
    let done = Done {
        key: "done.open",
        args: vec![shown.to_owned()],
    };
    Ok((opened, done))
}

fn save_curva(doc: &mut Document, path: &Path, shown: &str) -> Result<Done, String> {
    doc.save(path).map_err(|e| e.to_string())?;
    Ok(Done {
        key: "done.save",
        args: vec![shown.to_owned()],
    })
}

impl Document {
    /// The formats the file commands offer for this model.
    #[must_use]
    pub fn formats(&self) -> &Arc<Formats> {
        &self.formats
    }

    /// Sets the formats, as the interface does when it starts.
    pub fn set_formats(&mut self, formats: Arc<Formats>) {
        self.formats = formats;
    }

    /// An empty model with this one's formats and remembered settings, for reading a file on
    /// another thread (#480): a format's options, such as SketchUp's, are read from it.
    #[must_use]
    pub fn settings_copy(&self) -> Document {
        Document {
            formats: Arc::clone(&self.formats),
            remembered: self.remembered.clone(),
            remembered_text: self.remembered_text.clone(),
            undo_limits: self.undo_limits,
            export_defaults: self.export_defaults,
            ..Document::default()
        }
    }

    /// Replaces this model with `other`, which keeps this one's formats, as `Open` and `New` do.
    pub fn replace_with(&mut self, mut other: Document) {
        other.formats = Arc::clone(&self.formats);
        // The history setting belongs to the session, not to the file (#loft memory).
        other.recording_history = self.recording_history;
        // The export choices from the settings are the session's too, so a model opened or made keeps them.
        other.export_defaults = self.export_defaults;
        other.just_opened = true;
        other.arrivals = self.arrivals + 1;
        *self = other;
        self.remember_inputs();
        // What was just opened or made counts as saved (#996).
        self.mark_saved();
    }

    /// A number that changes each time another model takes this one's place
    /// ([`Self::replace_with`]), so what the window keeps of a model is not kept for the next.
    #[must_use]
    pub fn arrivals(&self) -> u64 {
        self.arrivals
    }

    /// Whether the model has just replaced another (see [`Self::replace_with`]), once: asking
    /// clears it, so the views are fitted to a newly opened model only once (#479).
    pub fn take_just_opened(&mut self) -> bool {
        std::mem::take(&mut self.just_opened)
    }

    /// Whether a file just opened left views for the viewports to show.
    #[must_use]
    pub fn has_opened_views(&self) -> bool {
        !self.opened_views.is_empty()
    }

    /// Keeps the views a file was saved with, for the viewports to show once it is opened (#479).
    pub fn set_opened_views(&mut self, views: Vec<crate::SavedView>) {
        self.opened_views = views;
    }

    /// The views the file just opened was saved with, once: asking clears them.
    pub fn take_opened_views(&mut self) -> Vec<crate::SavedView> {
        std::mem::take(&mut self.opened_views)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rhino() -> Format {
        Format {
            open: Some(|_, _, _| Err("not here".to_owned())),
            ..Format::new("files.rhino", &["3dm"])
        }
    }

    #[test]
    fn a_format_is_found_by_its_extension_in_any_case() {
        let mut formats = Formats::default();
        formats.add(rhino());
        assert_eq!(
            formats.of(Path::new("a/Plan.3DM")).map(|f| f.name),
            Some("files.rhino")
        );
        assert_eq!(
            formats.of(Path::new("plan.CURVA")).map(|f| f.name),
            Some("files.curva")
        );
        assert!(formats.of(Path::new("plan.dxf")).is_none());
        assert!(formats.of(Path::new("plan")).is_none());
    }

    #[test]
    fn a_format_that_cannot_export_is_not_offered_for_export() {
        let mut formats = Formats::default();
        formats.add(rhino());
        assert_eq!(
            formats.opening(),
            vec![
                ("files.curva", &["curva"][..]),
                ("files.rhino", &["3dm"][..])
            ]
        );
        assert!(formats.exporting().is_empty());
        assert_eq!(formats.saving(), vec![("files.curva", &["curva"][..])]);
    }

    #[test]
    fn a_model_that_replaces_another_keeps_its_formats() {
        let mut formats = Formats::default();
        formats.add(rhino());
        let mut doc = Document::default();
        doc.set_formats(Arc::new(formats));
        doc.replace_with(Document::default());
        assert_eq!(doc.formats().all().len(), 2);
    }

    #[test]
    fn a_curva_file_opens_through_the_list() {
        let folder = std::env::temp_dir().join(format!("curva-formats-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("model.curva");
        let mut doc = Document::default();
        let formats = Arc::clone(doc.formats());
        let save = formats.of(&file).and_then(|f| f.save).unwrap();
        assert_eq!(save(&mut doc, &file, "model").unwrap().key, "done.save");
        assert_eq!(doc.path(), Some(file.as_path()));
        let open = formats.of(&file).and_then(|f| f.open).unwrap();
        let (opened, done) = open(&file, "model", &doc).unwrap();
        assert_eq!(done.args, vec!["model".to_owned()]);
        assert_eq!(opened.path(), Some(file.as_path()));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

/// The key a session's chosen `.dwg` version is remembered under (an index into the years, oldest
/// first).
pub const DWG_VERSION_KEY: &str = "dwg.version";

/// The key a session's chosen drawing mode is remembered under: 0 as drawn on the sheet, 1 live
/// from the model.
pub const DRAWN_KEY: &str = "export.drawn";

/// The export choices kept in the user's settings: the last `.dwg` version and drawing mode chosen.
/// They are used when the session has chosen none; a choice made in the session wins over them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ExportChoices {
    /// The index of the `.dwg` version: 0 is AutoCAD 2000, and the last is 2018.
    pub dwg_version: u8,
    /// Whether a layout is drawn live from the model rather than as it is on its sheet.
    pub drawn_live: bool,
}

/// The number of `.dwg` versions the Version option offers.
const DWG_VERSION_COUNT: u8 = 6;

impl ExportChoices {
    /// The choices with an unknown `.dwg` version put back to the default, so a damaged settings
    /// entry falls back rather than failing.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            dwg_version: if self.dwg_version < DWG_VERSION_COUNT {
                self.dwg_version
            } else {
                0
            },
            ..self
        }
    }
}

#[cfg(test)]
mod choice_tests {
    use super::*;
    use crate::Document;

    #[test]
    fn the_settings_choice_is_used_until_the_session_chooses_and_a_damaged_one_falls_back() {
        let mut doc = Document::default();
        doc.set_export_defaults(ExportChoices {
            dwg_version: 3,
            drawn_live: true,
        });
        assert_eq!(doc.export_choices().dwg_version, 3);
        assert!(doc.export_choices().drawn_live);
        doc.remember(DWG_VERSION_KEY, 1.0);
        doc.remember(DRAWN_KEY, 0.0);
        assert_eq!(
            doc.export_choices().dwg_version,
            1,
            "the session's choice wins"
        );
        assert!(!doc.export_choices().drawn_live);
        let mut damaged = Document::default();
        damaged.set_export_defaults(ExportChoices {
            dwg_version: 99,
            drawn_live: false,
        });
        assert_eq!(
            damaged.export_choices().dwg_version,
            0,
            "a damaged entry falls back"
        );
    }

    #[test]
    fn a_model_opened_or_made_keeps_the_settings_export_choices() {
        let mut session = Document::default();
        session.set_export_defaults(ExportChoices {
            dwg_version: 4,
            drawn_live: true,
        });
        session.replace_with(Document::default());
        assert_eq!(session.export_choices().dwg_version, 4);
        assert!(session.export_choices().drawn_live);
    }
}

//! The command framework. A command is a small state machine that asks for one input at a time,
//! so the command line, viewport clicks and, later, scripts and agents all drive it the same way.

pub mod commands;
mod processor;
mod reasons;
pub mod recipe;
mod repairing;
pub mod selection_report;
mod text;
mod working;

use curva_document::Document;
use curva_kernel::{Curve, Point};

pub use commands::save_beside_command;
pub use processor::{HistoryLine, Processor};
pub use text::Translations;
pub use working::{Finish, Working};

/// Wording to show, by its key in the translation file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// The key in the translation file.
    pub key: &'static str,
    /// Values for the placeholders.
    pub args: Vec<String>,
}

impl Message {
    /// A message without values.
    #[must_use]
    pub fn new(key: &'static str) -> Self {
        Self::with(key, Vec::new())
    }

    /// A message with values for its placeholders.
    #[must_use]
    pub fn with(key: &'static str, args: Vec<String>) -> Self {
        Self { key, args }
    }
}

/// What sort of answer a step wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A position.
    Point,
    /// A number; a click can give a distance from [`Request::from`].
    Number,
    /// Objects, chosen in the viewport.
    Objects,
    /// A file location, or other typed words: a name, an id.
    Path,
    /// A position, or a typed number instead.
    PointOrNumber,
    /// A clicked part of a curve; the answer is the exact point on it.
    PickPart,
    /// One of the request's option words, and nothing else.
    Choice,
    /// Edges of surfaces and solids, picked in the viewport.
    Edges,
    /// Faces of surfaces and solids, picked in the viewport.
    Faces,
    /// Points, edges and faces of meshes and SubDs, picked in the viewport (#333).
    MeshParts,
}

/// The one kind of mesh part a step takes, when it takes only one: Rhino's "Select mesh edges" or
/// "Select mesh vertices". Such a step passes over the other kinds, so a click near a vertex and an
/// edge takes the edge, and a vertex step takes no edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartOnly {
    /// Vertices only.
    Points,
    /// Edges only.
    Edges,
}

/// One question a command asks.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    /// What to show the user.
    pub prompt: Message,
    /// The sort of answer wanted.
    pub kind: Kind,
    /// Whether pressing Enter with nothing typed is an answer.
    pub allow_empty: bool,
    /// Words the user may type instead, such as `Close`.
    pub options: Vec<&'static str>,
    /// Points to draw a live preview line through, ending at the cursor.
    pub preview: Vec<Point>,
    /// Where a clicked distance is measured from.
    pub from: Option<Point>,
    /// For a size measured along a direction, such as a height or an extrusion: where it starts and
    /// the direction, of length 1. The pointer, snapped, is projected onto that line, so the size
    /// follows the mouse and lines up with what it snaps to, as in Rhino.
    pub along: Option<(Point, Point)>,
    /// Whether the step picks the far corner of a rectangle from [`Self::from`], so the pointer's
    /// tag shows width × depth.
    pub corner: bool,
    /// How to show the options in the prompt, Rhino's way, such as `Solid=Yes`; when empty the
    /// option words are shown as they are.
    pub option_labels: Vec<String>,
    /// For a file location: the system's file dialog the interface shows instead of asking for
    /// typing (spec `feedback-0.4.2.md` §1). Left out for scripts, agents and the dashed
    /// commands, such as `-Open`, which ask on the command line.
    pub file: Option<FileDialog>,
    /// For a step the interface answers with one of its panels, such as the mesh settings
    /// (issue #387). Left out, as `file` is, for scripts, agents and the dashed commands, which
    /// answer on the command line.
    pub panel: Option<Panel>,
    /// Whether the step exists only for its panel: without the panel it is answered with Enter
    /// at once, so scripts never see it.
    pub panel_only: bool,
    /// For an objects step: whether only locked objects can be picked, as while UnlockSelected
    /// asks (#715); the others cannot.
    pub locked_only: bool,
    /// For an objects step: whether the hidden objects are drawn alone, and only they can be
    /// picked, as while Rhino's ShowSelected asks (#851).
    pub hidden_only: bool,
    /// For a point step: a box dragged in a viewport answers it at once with the objects the box
    /// takes, in this mode whichever way it is dragged, as Rhino's SelWindow asks (#851). A click
    /// or a typed point is a corner, as usual.
    pub in_box: Option<BoxMode>,
    /// For a mesh parts step: whether only faces can be picked, as Rhino's "Select mesh faces"
    /// (#819); points and edges are passed over.
    pub faces_only: bool,
    /// For a mesh parts step: the one kind of part it takes, if only one (see [`PartOnly`]).
    pub parts_only: Option<PartOnly>,
    /// For an objects step: whether typed words answer it too, as Rhino's AddToGroup takes a
    /// group's name where it asks for a group.
    pub typed_words: bool,
    /// For an objects step: whether a pick takes one member of a group rather than the whole
    /// group, as Rhino's RemoveFromGroup picks.
    pub members: bool,
}

/// A panel of the interface a step can open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// The mesh settings (spec `docs/specs/export-formats.md` §2), shared by `Mesh` and every
    /// export that meshes. OK keeps the settings with `curva_document::meshing::remember_settings`
    /// and answers the step with Enter; Cancel ends the command.
    MeshSettings,
    /// A format's options, asked before its file is read by `Open` or `Import`, such as
    /// SketchUp's import options. OK keeps them in the model, as the format reads them, and
    /// answers the step with Enter; Cancel ends the command.
    Format(curva_document::formats::Panel),
    /// The file templates `New` starts from. Its answer is the name of one, or Enter for an empty
    /// model; Cancel ends the command.
    FileTemplates,
    /// The name of a new file template and whether its objects go along, answered one after the
    /// other; Cancel ends the command.
    SaveTemplate,
}

/// A kind of file, as a file dialog lists it: the key of its name in `locales/en.txt`, and its
/// extensions.
pub type FileFormat = (&'static str, &'static [&'static str]);

/// Curva's own files.
pub const CURVA_FILES: FileFormat = ("files.curva", &["curva"]);

/// Hatch pattern files, as AutoCAD and Rhino write them.
pub const PAT_FILES: FileFormat = ("files.pat", &["pat"]);

/// Where a print goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrintTo {
    /// A PDF file at this location, every page in it.
    Pdf(String),
    /// One PDF file per sheet, in this folder, each named after its sheet's number and name.
    PdfEachSheet(String),
    /// SVG files at this location: one for one page; for more, one each, named after their
    /// layouts beside it.
    Svg(String),
    /// A DXF or DWG file at this location, the layouts as drawn on their sheets (its format is the
    /// file's extension); the export's "As drawn" choice.
    Sheets(String),
    /// The system's printer, through its print command.
    Printer,
}

/// The colours a print or export uses: as the sheet shows them, in shades of grey, or all black.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JobColour {
    /// As shown, with white lines printing black.
    #[default]
    Colour,
    /// Shades of grey, each colour at its brightness.
    Grey,
    /// Everything black.
    Black,
}

/// The margin kept clear on each edge of a paper sheet when a page is printed on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Margin {
    /// No margin: the whole sheet prints.
    #[default]
    None,
    /// A normal margin: 10 mm on each edge.
    Normal,
    /// The least margin a printer can print to: 5 mm on each edge.
    PrinterMinimum,
    /// A margin the user typed, in millimetres on each edge.
    Own(f64),
}

impl Margin {
    /// The margin on each edge, in millimetres.
    #[must_use]
    pub fn millimetres(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Normal => 10.0,
            Self::PrinterMinimum => 5.0,
            Self::Own(mm) => mm.max(0.0),
        }
    }
}

/// The size a print is made at: the sheet's own, or a chosen paper that each page is drawn to fit
/// with the margin kept clear on it, and whether line widths shrink with a page drawn smaller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrintOutput {
    /// The paper each page is fitted to, or `None` for the sheet's own size.
    pub paper: Option<curva_document::layouts::PaperSize>,
    /// Whether line widths and dashes scale with the page.
    pub scale_widths: bool,
    /// The margin kept clear on each edge of the paper.
    pub margin: Margin,
}

impl Default for PrintOutput {
    fn default() -> Self {
        Self {
            paper: None,
            scale_widths: true,
            margin: Margin::None,
        }
    }
}

/// What to print and how (spec `drawing-output.md` §1).
#[derive(Clone, Debug, PartialEq)]
pub struct PrintJob {
    /// The layouts, in order, one page each.
    pub layouts: Vec<u64>,
    /// The colours the lines and fills print in.
    pub colour: JobColour,
    /// The size the pages print at.
    pub output: PrintOutput,
    /// Where it goes.
    pub to: PrintTo,
}

/// A file dialog to show for a [`Kind::Path`] request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDialog {
    /// Whether it picks a file to write, with a name field, rather than one to read.
    pub save: bool,
    /// The kinds of file offered, the usual one first.
    pub formats: Vec<FileFormat>,
    /// For saving: the name the field starts with; `None` for an untitled model, which the
    /// interface names in its own language.
    pub name: Option<String>,
}

impl Request {
    /// A request with no options or preview.
    #[must_use]
    pub fn new(key: &'static str, kind: Kind) -> Self {
        Self {
            prompt: Message::new(key),
            kind,
            allow_empty: false,
            options: Vec::new(),
            preview: Vec::new(),
            from: None,
            along: None,
            corner: false,
            option_labels: Vec::new(),
            file: None,
            panel: None,
            panel_only: false,
            locked_only: false,
            hidden_only: false,
            in_box: None,
            faces_only: false,
            parts_only: None,
            typed_words: false,
            members: false,
        }
    }

    /// A step that exists only to show `panel`: Enter answers it, and without the panel (in
    /// scripts, for agents and in the dashed commands) it is answered at once.
    #[must_use]
    pub fn panel_step(key: &'static str, panel: Panel) -> Self {
        Self {
            allow_empty: true,
            panel: Some(panel),
            panel_only: true,
            ..Self::new(key, Kind::Choice)
        }
    }

    /// A request for a file to read, with the system's open dialog offering `formats`.
    #[must_use]
    pub fn file_to_open(key: &'static str, formats: impl Into<Vec<FileFormat>>) -> Self {
        Self {
            file: Some(FileDialog {
                save: false,
                formats: formats.into(),
                name: None,
            }),
            ..Self::new(key, Kind::Path)
        }
    }

    /// A request for a file to write, with the system's save dialog offering `formats` and its
    /// name field starting with `name` (see [`FileDialog::name`]).
    #[must_use]
    pub fn file_to_save(
        key: &'static str,
        formats: impl Into<Vec<FileFormat>>,
        name: Option<String>,
    ) -> Self {
        Self {
            file: Some(FileDialog {
                save: true,
                formats: formats.into(),
                name,
            }),
            ..Self::new(key, Kind::Path)
        }
    }

    /// The point this step measures from: the last point placed, or where distances start.
    #[must_use]
    pub fn base(&self) -> Option<Point> {
        self.preview.last().copied().or(self.from)
    }

    /// The signed size of `point` along [`Self::along`], if this step measures one.
    #[must_use]
    pub fn along_value(&self, point: Point) -> Option<f64> {
        let (origin, direction) = self.along?;
        Some((0..3).map(|i| (point[i] - origin[i]) * direction[i]).sum())
    }
}

/// A distance or angle typed for the next point, held while the mouse supplies the rest, as Rhino's
/// typed constraints are: `25` holds the distance from the step's base, `<30` the angle on the
/// construction plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lock {
    /// The distance from the base point.
    pub distance: Option<f64>,
    /// The angle on the construction plane, in degrees from its X axis.
    pub angle: Option<f64>,
}

impl Lock {
    /// Whether anything is held.
    #[must_use]
    pub fn is_set(&self) -> bool {
        self.distance.is_some() || self.angle.is_some()
    }

    /// Where the pointer at `cursor` lands with this lock, measured from `base`, on the construction
    /// plane with axes `plane`. A held angle fixes the direction on the plane and the mouse gives the
    /// distance along it; a held distance keeps the mouse's direction at that distance.
    #[must_use]
    pub fn apply(&self, base: Point, cursor: Point, plane: [Point; 2]) -> Point {
        let [x, y] = plane;
        let offset: Point = std::array::from_fn(|i| cursor[i] - base[i]);
        let direction = match self.angle {
            Some(degrees) => {
                let (sin, cos) = degrees.to_radians().sin_cos();
                std::array::from_fn(|i| cos * x[i] + sin * y[i])
            }
            None => curva_kernel::unit(offset).unwrap_or(x),
        };
        let reach = match (self.distance, self.angle) {
            (Some(distance), _) => distance,
            (None, Some(_)) => (0..3).map(|i| offset[i] * direction[i]).sum(),
            (None, None) => return cursor,
        };
        std::array::from_fn(|i| base[i] + direction[i] * reach)
    }
}

/// A reply to a [`Request`].
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// A position.
    Point(Point),
    /// A number.
    Number(f64),
    /// Chosen objects.
    Objects(Vec<u64>),
    /// Picked edges of surfaces and solids.
    Edges(Vec<curva_document::EdgePick>),
    /// Picked faces of surfaces and solids.
    Faces(Vec<curva_document::FacePick>),
    /// Picked points, edges and faces of meshes and SubDs.
    MeshParts(Vec<curva_document::MeshPick>),
    /// A file location.
    Path(String),
    /// One of the request's option words.
    Option(&'static str),
    /// Enter with nothing typed.
    Empty,
}

/// What a command does next.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// It needs another input.
    Ask(Request),
    /// It finished, with an optional report.
    Done(Option<Message>),
    /// It could not continue; its changes are discarded.
    Failed(Message),
    /// It finished by asking the interface to change a view.
    View(ViewRequest),
    /// It is working on its own thread; its next step comes when the work is done (#480).
    Working(Working),
    /// It ends without putting anything in: the model is left as it is, with no undo step, and
    /// the message says why (a result that is out of date, for one).
    Dropped(Message),
}

/// A named view a command can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewName {
    /// From above.
    Top,
    /// From the front.
    Front,
    /// From the right.
    Right,
    /// The orbiting perspective view.
    Perspective,
}

/// The question `Pan` asks, at which the interface slides a view for a drag.
pub const PAN_PROMPT: &str = "prompt.pan.drag";

/// One step of `Pan`, as Rhino's options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanStep {
    /// What is seen moves down.
    Down,
    /// What is seen moves left.
    Left,
    /// What is seen moves right.
    Right,
    /// What is seen moves up.
    Up,
    /// The camera moves forward along its view.
    In,
    /// The camera moves back along its view.
    Out,
}

impl PanStep {
    /// The options' names, in Rhino's order.
    pub const NAMES: &[&str] = &["Down", "Left", "Right", "Up", "In", "Out"];

    /// The step an option names.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Some(match name {
            "Down" => Self::Down,
            "Left" => Self::Left,
            "Right" => Self::Right,
            "Up" => Self::Up,
            "In" => Self::In,
            "Out" => Self::Out,
            _ => return None,
        })
    }
}

/// How a box drawn for a selection takes objects, as Rhino's SelWindow and SelCrossing do
/// whichever way round the box is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxMode {
    /// Only objects wholly inside it.
    Window,
    /// Objects inside it or crossing it.
    Crossing,
}

/// A change of view, which the interface carries out as the document knows nothing of views.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewRequest {
    /// Bring the last-used viewport closer by this factor; below 1 moves it away.
    ZoomBy(f64),
    /// Slide the last-used viewport one step.
    PanBy(PanStep),
    /// Fit the box between two corners in the last-used viewport.
    ZoomWindow(Point, Point),
    /// Look at this point from the same distance in the last-used viewport.
    ZoomTarget(Point),
    /// Save the last-used viewport's camera under this name.
    SaveView(String),
    /// Show the view saved under this name in the last-used viewport.
    RestoreView(String),
    /// Save the last-used viewport's construction plane under this name.
    SaveCPlane(String),
    /// Go back to the last-used viewport's view before the latest camera move.
    UndoView,
    /// Go forward again through views stepped back from.
    RedoView,
    /// Fit the model in every viewport.
    ZoomExtents,
    /// Show in each viewport the view the file just opened was saved with, by the viewport's
    /// name, as Rhino does; the document holds them ([`curva_document::Document::take_opened_views`]).
    OpenedViews,
    /// Fit the selection in every viewport.
    ZoomSelected,
    /// Add to the selection what the box between two typed corners takes in the last-used
    /// viewport, in this mode whichever way round they were typed, as Rhino's SelWindow and
    /// SelCrossing do (#851).
    SelectInBox(Point, Point, BoxMode),
    /// Add to the selection everything with a part in the last-used viewport, as Rhino's
    /// SelVisible does when Enter answers it (#851).
    SelectVisible,
    /// Add to the selection what lies inside a closed curve as the last-used viewport shows it,
    /// leaving the curve itself out, as Rhino's SelBoundary does (#851).
    SelectInBoundary {
        /// The points the boundary is drawn through, in the model.
        points: Vec<Point>,
        /// The boundary curve, which ends unselected.
        boundary: u64,
        /// Whether only what is wholly inside is taken (`SelectionMode=Window`), or what crosses
        /// the boundary too.
        window: bool,
        /// Whether what is inside is taken exactly (`Precise=Yes`), or on the screen's pixels,
        /// where the boundary's own pixels count as outside.
        precise: bool,
    },
    /// Go back to four viewports in their standard arrangement.
    FourViews,
    /// Give the last-used viewport a construction plane of its own.
    SetCPlane {
        /// Where the plane starts.
        origin: Point,
        /// Its X direction, of length 1.
        x: Point,
        /// Its Y direction, of length 1.
        y: Point,
    },
    /// Put the last-used viewport back on its standard plane.
    ResetCPlane,
    /// Put the last-used viewport back on the plane it had before (CPlane Undo, #776).
    UndoCPlane,
    /// Go forward again to a plane stepped back from (CPlane Redo).
    RedoCPlane,
    /// Turn the last-used viewport into this view.
    Show(ViewName),
    /// Draw the last-used viewport this way.
    Display(DisplayMode),
    /// Turn the last-used viewport to look straight down on its construction plane.
    Plan,
    /// Open the Blocks panel.
    ShowBlocks,
    /// Open the Layouts panel.
    ShowLayouts,
    /// Open the Annotation Styles panel.
    ShowAnnotationStyles,
    /// Open the Style panel.
    ShowStyles,
    /// Open the Print panel.
    ShowPrint,
    /// Open the Notes panel.
    ShowNotes,
    /// Opens the Levels panel.
    ShowLevels,
    /// Print or export layouts; the interface makes the pages.
    Print(PrintJob),
    /// Clipping planes, by their rectangles, cut (`true`) or stop cutting the active viewport,
    /// or the detail being worked in.
    ClipIn(Vec<u64>, bool),
    /// Show or stop showing draft analysis colours on the last-used viewport.
    DraftAnalysis,
    /// Show or stop showing zebra stripes on the last-used viewport's shaded faces.
    Zebra,
    /// Show or hide the selection filter row in the status bar.
    ShowSelectionFilter,
    /// Turn the selection filter off or back on, keeping its ticks.
    ToggleSelectionFilter,
}

/// How a viewport draws the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisplayMode {
    /// Lines only: curves, and the edges of surfaces and solids.
    Wireframe,
    /// Surfaces and solids filled in and lit, with their edges on top.
    Shaded,
    /// Surfaces and solids see-through at half strength, so edges behind them show.
    Ghosted,
    /// Surfaces flat in paper white hiding what is behind them, and the visible edges, curves and
    /// outlines in black ink, as Rhino 8's Hidden mode (#164).
    Hidden,
    /// As Hidden, with the lines faces hide drawn dotted, as Rhino 8's Technical mode (#164).
    Technical,
    /// Massing, a white study model (#551): white faces lit by the sun, with their shadows, thin
    /// black edges and thick black outlines, on a background shading from light blue at the top
    /// to grey at the bottom.
    Massing,
    /// Paper: a model or drawing as printed on paper or PDF, as Massing but on a white background,
    /// with no shadows and no grid.
    Paper,
}

/// What a preview can follow while a command waits for its next answer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Live {
    /// Where the next click would land, if the cursor is over a viewport.
    pub cursor: Option<Point>,
    /// The number typed so far on the command line, if it is one.
    pub number: Option<f64>,
}

/// A running command.
pub trait Command {
    /// Advances the command. The first call has no answer.
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step;

    /// The curves to show while waiting for the next answer: the result so far and any
    /// construction lines. It must not change anything.
    fn preview(&self, _doc: &Document, _live: &Live) -> Vec<Curve> {
        Vec::new()
    }

    /// What Escape does while the command asks for a pick that answers one of its options: goes
    /// back to the options, changing nothing, and gives the step that asks for them. `None` (the
    /// default) when Escape ends the command instead.
    fn escape_back(&mut self, _doc: &mut Document) -> Option<Step> {
        None
    }

    /// Whether, when the command is ended with Escape, what it has already put in the model
    /// stays, as Rhino keeps the copies Copy placed. Nothing stays by default.
    fn keeps_on_cancel(&self) -> bool {
        false
    }

    /// Whether the command chose the selection it ends with, as the selection commands do: the
    /// objects picked as its answers then stay selected when they are among what it chose. No by
    /// default.
    fn chose_selection(&self) -> bool {
        false
    }

    /// The selection to give back if the command is ended with Escape or fails: the one it set
    /// aside while it ran, if it did. None by default.
    fn selection_on_cancel(&self) -> Option<Vec<u64>> {
        None
    }

    /// The objects the preview changes in place, which the viewport hides meanwhile. None by
    /// default.
    fn preview_replaces(&self, _doc: &Document, _live: &Live) -> Vec<u64> {
        Vec::new()
    }

    /// The surfaces and solids the command would make or change, for the viewport to show
    /// ghosted in the accent colour beside [`Self::preview`]'s lines. It must not change anything.
    fn preview_bodies(&self, _doc: &Document, _live: &Live) -> Vec<curva_kernel::Body> {
        Vec::new()
    }

    /// Where the pointer was when the next answer is given (`None` for one given without it, as
    /// in a script), so a typed number can go on the side the pointer is on. Called just before
    /// [`Self::step`] with that answer.
    fn note_cursor(&mut self, _cursor: Option<Point>) {}
}

//! The Curva application: a window with a viewport and a command line.
//!
//! `curva --look-pictures <folder>` saves pictures of Bevy's looks beside Curva's own Shaded.
//! `curva --picture out.png --run "line;0,0;50,20"` runs commands without a window and saves a
//! picture of the viewport, which is how automatic runs check the drawing.
//! `curva --mcp` runs as an MCP server for AI agents, on standard input and output, on a model of
//! its own. `curva --mcp --connect` connects an agent to the window that is open instead.
//! `curva --orbit-benchmark --curves 5000` opens the window on a scene of that many circles, spins
//! the view and prints how fast it drew and snapped. `--solids 500` adds that many cylinders.
//! `--scene medium`, `large` or `far` uses a standard scene (spec `display-pipeline.md` §6);
//! `--splines` and `--trees` change its counts of spline curves and tree instances, and
//! `--wireframe` spins it in Wireframe rather than Shaded, and `--occlusion` in Shaded with the
//! Ambient occlusion layer on, `--shadows` with the Shadows layer on.
//!
//! On Windows Curva is a GUI program, so no console opens beside it. Output from the command-line
//! modes reaches a terminal when it is piped (`curva --picture out.png --run line | more`), and the
//! MCP modes talk through the pipes the agent opens. An error that stops Curva starting is also kept
//! in `curva.log` in its settings folder.
//!
//! This file only starts the program and runs the frame loop. Each part of the window is a module
//! that adds its own methods to [`Curva`] and keeps its own state in a field of it
//! (`docs/reviews/code-health-2026-11-14.md`, fix 4): `viewports` (panes, views, drawing),
//! `mouse` (clicks, boxes, sketching, snaps), `gumball`, `grips`, `command_line`, `top_bar`,
//! `panels` (`frames`, `layers`, `properties`, `blocks`), `settings`, `assistant_panel`, `agent`
//! (MCP), `notices` (opening, updates, recovery) and `benchmark`. A new part gets a module of its
//! own rather than growing this file.

// No console window beside Curva on Windows (spec `windows-no-console.md`).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod agent;
mod aiming;
mod assistant;
mod assistant_panel;
mod benchmark;
mod box_selections;
mod clipping;
mod close_prompt;
mod command_jobs;
mod command_line;
mod cplane_history;
mod desktop;
mod detail_grips;
mod dimension_edit;
mod dimension_layout;
mod dots;
mod file_dialogs;
mod flat_space;
mod gestures;
mod grid;
mod grip_drag;
mod grips;
mod gumball;
mod gumball_relocate;
mod icons;
mod inside_detail;
mod keymap;
mod layout;
mod member_grips;
mod menus;
mod mesh_preview;
mod mouse;
mod named_views;
mod navigation;
mod notices;
mod opening_dimensions;
mod opening_slide;
mod opo_select;
mod outline_handles;
mod pan;
mod pane_drawing;
mod panels;
mod part_picking;
mod printing;
mod recovery;
mod screen_lines;
mod scrolling;
mod selection_filter;
mod selection_menu;
mod settings;
mod sheets;
mod sheets_png;
mod shortcut_profile;
mod shortcut_settings;
mod shortcuts;
mod side_dimensions;
mod size_dimensions;
mod sketchup_import;
mod slab_edit;
mod status_bar;
mod style_panel;
mod styles;
mod text_edit;
mod theme;
mod top_bar;
mod ui_checks;
mod ui_kit;
mod ui_pictures;
mod updates;
mod viewports;
mod wall_arrows;
mod wall_dimensions;
mod wall_edit;
mod wall_handles;
mod window_sill_head;

#[allow(clippy::wildcard_imports)]
use {
    agent::*, assistant_panel::*, benchmark::*, clipping::*, command_line::*, file_dialogs::*,
    grid::*, gumball::*, mouse::*, notices::*, pane_drawing::*, panels::frames::*, settings::*,
    sheets::*, sketchup_import::*, text_edit::*, top_bar::*, viewports::*,
};

use curva_commands::{DisplayMode, Kind, Message, Processor, Translations, ViewName, ViewRequest};
use curva_document::{Document, Grip, Shape, State};
use curva_kernel::{Curve, Point};
use curva_mcp::Session;
use curva_viewport::{
    CPlane, Camera, DEPTH_BITS, Drawing, Gumball, GumballChange, Handle, LineRenderer, MeshCache,
    MeshVertex, Outlines, PickFilter, Picture, SnapHit, SnapKind, SnapSet, StandardView,
    VIEW_SLOTS, constrained, ghost_faces, ghost_lines, grid_lines_in, save_picture,
};
use eframe::egui;
use std::sync::Arc;

/// How close to a curve a click must be, in pixels.
const PICK_REACH: f64 = 6.0;
/// How far, in points, a left press must travel to draw a selection box and not be a click.
const BOX_MIN_DRAG: f32 = 6.0;
const SNAP_MARKER_SIZE: f32 = 10.0;
/// What Curva puts on the system clipboard when it copies objects, so that the next Ctrl+V
/// (which the window only reports as a paste of text) is known to be theirs.
const CLIPBOARD_MARK: &str = "Curva objects (paste them into Curva with Ctrl+V)";
/// How long the pointer rests on a snap point to hold it, or let it go, in seconds.
const HOLD_AFTER: f64 = 0.5;
/// The Perspective viewport's place in the list of viewports.
const PERSPECTIVE: usize = 1;
/// The band at the top of a viewport that holds its title, in points.
const TITLE_HEIGHT: f32 = 22.0;
const PANE_GAP: f32 = 2.0;
/// Which viewport fills the window when Curva opens.
const STARTING_LAYOUT: Option<usize> = Some(PERSPECTIVE);
#[cfg(test)]
const LOG_LINES: usize = 3;
/// Rows the list of matching commands shows before it scrolls.
const MOST_MATCH_ROWS: f32 = 10.0;
const PANEL_MARGIN: f32 = ui_kit::PAD;
/// The height of a panel's title row, holding its name or tabs.
const TITLE_ROW: f32 = ui_kit::TITLE_ROW;
/// How near a panel's edge, in points, the pointer turns into a resize arrow.
const RESIZE_REACH: f32 = 6.0;
/// Room left around a panel for its shadow, beyond which nothing it holds is drawn.
const SHADOW_ROOM: f32 = 20.0;
/// How long a panel takes to slide in or out, in seconds.
const SLIDE_TIME: f32 = 0.2;
/// How far the pointer moves, in points, between the points Sketch takes while drawing.
const SKETCH_STEP: f32 = 4.0;
/// How long the command bar's opening lines glow, in seconds.
const NOTICE_GLOW: f32 = 2.0;
/// Views kept for each viewport's `UndoView`.
const MOST_VIEWS_KEPT: usize = 50;
/// How fast Ctrl + right-drag zooms, per pixel dragged.
const ZOOM_DRAG_SPEED: f64 = 0.01;

struct Curva {
    doc: Document,
    processor: Processor,
    /// The system's file dialogs for commands that ask for a file.
    file_dialogs: FileDialogs,
    /// The Print panel's choices and its waiting save dialog.
    print_panel: panels::print::PrintPanel,
    /// The layout open in the viewport area, if any.
    sheets: Sheets,
    /// Each viewport's area last frame, and the part of it the floating panels leave free.
    pane_areas: [Option<(egui::Rect, egui::Rect)>; VIEW_SLOTS],
    /// Section fills where clipping planes cut closed solids.
    section_fills: SectionFills,
    /// The note being edited in place, if any.
    text_editing: TextEditing,
    text: Translations,
    typed: String,
    highlight: usize,
    panes: [Pane; VIEW_SLOTS],
    active: usize,
    maximised: Option<usize>,
    gumball_on: bool,
    /// Whether a text field other than the command line has the keyboard, so keys go there.
    naming_layer: bool,
    /// A right-click without a drag in a viewport, which the command line takes as Enter this
    /// frame, as in Rhino (#697).
    enter_requested: bool,
    /// The last click on a sheet, by time and place: its double-click is told from these.
    sheet_last_click: Option<(f64, egui::Pos2)>,
    /// The command line's text field, to tell it from other fields.
    command_field: Option<egui::Id>,
    agent_on: bool,
    /// When each linked block's file was last read, to read it again when it changes.
    linked_seen: std::collections::HashMap<String, std::time::SystemTime>,
    /// Whether the window had focus last frame.
    window_had_focus: bool,
    /// Where a close with unsaved changes has got to (#996).
    window_closing: close_prompt::Closing,
    /// Whether Alt is held this frame, which turns object snaps off for the moment.
    alt_held: bool,
    snaps: SnapSet,
    ortho: bool,
    /// Rhino's Planar: points picked with the pointer stay level with the last one.
    planar: bool,
    grid_snap: bool,
    /// Which kinds of object clicking and boxing may pick.
    pick_filter: selection_filter::SelectionFilter,
    /// Whether the selection filter row shows in the status bar.
    filter_row: bool,
    outlines: Outlines,
    /// A wall corner being dragged, until it is committed or cancelled (spec §4).
    corner_drag: Option<wall_edit::CornerDrag>,
    scene: Arc<Vec<curva_viewport::Vertex>>,
    /// The selected solid or surface measured for the properties panel, on its own thread.
    measured: panels::measure::Measure,
    /// The model and selection last drawn, and whether the hidden objects were drawn alone, as
    /// while ShowSelected asks.
    drawn: Option<(State, Vec<u64>, bool)>,
    benchmark: Option<Benchmark>,
    /// Keeps a recovery copy of the model; off for benchmarks.
    autosave: Option<recovery::Autosave>,
    /// Where the panels are.
    layout: layout::Layout,
    /// The user's settings: theme, glass or solid panels, grid.
    settings: theme::Settings,
    /// A panel whose cross was clicked, while asking whether to close it.
    closing: Option<layout::PanelId>,
    /// The window's area this frame, for panels that open in its centre.
    window_rect: egui::Rect,
    /// Where the pointer last aimed in a viewport, for Enter to place a point with a held distance.
    last_aim: Option<Point>,
    /// The last aim, with its snap, held while the view is turned or slid.
    held_aim: Option<(Point, Option<SnapHit>)>,
    /// Objects copied with Ctrl+C or Ctrl+X, with their layers, for Ctrl+V.
    clipboard: Vec<(Shape, Option<u64>)>,
    /// The command bar's own lines: an update on offer, the welcome.
    notices: Vec<Notice>,
    /// A newer release on offer.
    update: Option<updates::Release>,
    /// The bodies of the last solid preview, and their ghosted triangles.
    ghosted: (Vec<curva_kernel::Body>, Arc<Vec<MeshVertex>>),
    /// The origin the ghosted triangles were made from, as each pane's scene has its own.
    ghosted_origin: Point,
    /// The agents' connection and what they asked for.
    agents: Agents,
    /// The AI Assistant panel's chat and connection choices.
    assistant: AssistantPanel,
    /// A gumball drag or typed value under way.
    gumball_state: GumballState,
    /// What the mouse is in the middle of in the viewports.
    mouse: MouseState,
    /// A model left behind by a crash, and the update check and download.
    startup: Startup,
    /// The panels' focus, sliding and dragging.
    frames: Frames,
    /// The Settings panel's tab and the questions it is asking.
    settings_ui: SettingsUi,
    /// The top bar's chosen command tab and specialization.
    bar: TopBar,
    /// What the viewports draw, kept between frames: the active pane's scene.
    drawing: ViewportCache,
    /// The scene the fields above hold, by what it was drawn for.
    current_scene: viewports::SceneId,
    /// The other panes' scenes, each kept while a pane shows it (see `viewports::Scene`).
    scenes: std::collections::HashMap<viewports::SceneId, viewports::Scene>,
}

impl Curva {
    fn new(context: &eframe::CreationContext<'_>, benchmark: Option<BenchmarkScene>) -> Self {
        context.egui_ctx.set_fonts(theme::fonts());
        install_renderers(context);
        let mut doc = curva_formats::new_document();
        // Benchmarks neither autosave nor offer recovery.
        let folder = recovery::folder().filter(|_| benchmark.is_none());
        let left_behind = folder.as_deref().and_then(recovery::left_behind);
        let autosave = folder
            .as_deref()
            .map(|folder| recovery::Autosave::new(folder, &doc, std::time::Instant::now()));
        let panes = starting_panes(&mut doc, benchmark);
        Self {
            doc,
            processor: command_processor(benchmark.is_none()),
            file_dialogs: FileDialogs::default(),
            print_panel: panels::print::PrintPanel::default(),
            sheets: Sheets::default(),
            pane_areas: [None; VIEW_SLOTS],
            section_fills: SectionFills::default(),
            text_editing: TextEditing::default(),
            text: Translations::english(),
            typed: String::new(),
            highlight: 0,
            panes,
            active: PERSPECTIVE,
            maximised: STARTING_LAYOUT,
            gumball_on: true,
            naming_layer: false,
            enter_requested: false,
            sheet_last_click: None,
            command_field: None,
            // A benchmark must not take over the connection of a window that is in use.
            agent_on: benchmark.is_none(),
            linked_seen: std::collections::HashMap::new(),
            window_had_focus: false,
            window_closing: close_prompt::Closing::default(),
            alt_held: false,
            snaps: SnapSet::default(),
            ortho: false,
            planar: false,
            grid_snap: false,
            pick_filter: selection_filter::SelectionFilter::default(),
            filter_row: false,
            outlines: Outlines::default(),
            corner_drag: None,
            scene: Arc::new(Vec::new()),
            measured: panels::measure::Measure::default(),
            drawn: None,
            // Made after `starting_panes` has made the model.
            benchmark: benchmark.map(Benchmark::of),
            autosave,
            settings: theme::file()
                .filter(|_| benchmark.is_none())
                .map(|file| theme::Settings::load(&file))
                .unwrap_or_default(),
            closing: None,
            window_rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0)),
            layout: layout::file()
                .filter(|_| benchmark.is_none())
                .map(|file| layout::Layout::load(&file))
                .unwrap_or_default(),
            last_aim: None,
            held_aim: None,
            clipboard: Vec::new(),
            notices: Vec::new(),
            update: None,
            ghosted: (Vec::new(), Arc::new(Vec::new())),
            ghosted_origin: [0.0; 3],
            agents: Agents::default(),
            assistant: AssistantPanel::default(),
            gumball_state: GumballState::default(),
            mouse: MouseState::default(),
            startup: Startup {
                left_behind,
                ..Startup::default()
            },
            frames: Frames::default(),
            settings_ui: SettingsUi::default(),
            bar: TopBar::default(),
            drawing: ViewportCache::default(),
            current_scene: (
                curva_viewport::scene_numbers::SceneKey::new(None, Vec::new(), [0.0; 3]),
                false,
            ),
            scenes: std::collections::HashMap::new(),
        }
    }
}

/// What runs the commands: with `dialogs`, commands that ask for a file show the system's
/// dialog; scripts, agents and benchmarks type locations instead.
fn command_processor(dialogs: bool) -> Processor {
    let mut processor = Processor::default();
    processor.use_file_dialogs(dialogs);
    processor
}

/// Hands egui's renderer Curva's line drawer, and what Bevy starts from the first time a view
/// draws with it (decision 0028).
fn install_renderers(context: &eframe::CreationContext<'_>) {
    let Some(state) = context.wgpu_render_state.as_ref() else {
        return;
    };
    let mut renderer = LineRenderer::new(&state.device, state.target_format);
    // Software graphics, as over some remote desktops, show the glass's tint alone.
    renderer
        .set_blur(state.adapter.get_info().device_type != eframe::egui_wgpu::wgpu::DeviceType::Cpu);
    let mut egui_renderer = state.renderer.write();
    egui_renderer.callback_resources.insert(renderer);
    let seed = curva_viewport::PilotSeed {
        instance: state.instance.clone(),
        adapter: state.adapter.clone(),
    };
    // Bevy starts now, on a thread of its own, while the window opens and the model is worked
    // out, rather than in the first frame.
    let starting = curva_viewport::PilotStarting::start(
        seed.clone(),
        state.device.clone(),
        state.queue.clone(),
        state.target_format,
    );
    egui_renderer.callback_resources.insert(seed);
    if let Some(starting) = starting {
        egui_renderer.callback_resources.insert(starting);
    }
}

/// The viewports Curva opens with: the standard ones, with `benchmark`'s scene made in `doc` when
/// measuring speed, which the first frame frames them on ([`Curva::frame_benchmark`]).
fn starting_panes(doc: &mut Document, benchmark: Option<BenchmarkScene>) -> [Pane; VIEW_SLOTS] {
    let mut panes = standard_panes();
    if benchmark.is_some_and(|scene| scene.wireframe) {
        panes[PERSPECTIVE].set_display(curva_commands::DisplayMode::Wireframe);
    }
    // Shaded with the Ambient occlusion layer on, kept in the model as a style of its own.
    if let Some(scene) = benchmark.filter(|scene| scene.occlusion || scene.shadows) {
        let mut style = curva_document::style::ViewStyle::shaded();
        style.name = "Shaded with extra layers".to_owned();
        style.occlusion.shown = scene.occlusion;
        style.shadows.shown = scene.shadows;
        let name = style.name.clone();
        if doc.save_style(style).is_ok() {
            panes[PERSPECTIVE].set_style(&name);
        }
    }
    if let Some(scene) = benchmark
        && let Ok(summary) = benchmark_scene(doc, scene)
    {
        println!("{summary}");
    }
    panes
}

/// Curva's icon, for the window's title bar and the task bar.
const ICON_PNG: &[u8] = include_bytes!("../../../packaging/icons/curva-256.png");

/// The icon as the window wants it, or `None` if it cannot be read, in which case the system's
/// default icon shows.
fn window_icon() -> Option<egui::IconData> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(ICON_PNG));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut rgba).ok()?;
    (info.color_type == png::ColorType::Rgba).then(|| egui::IconData {
        rgba: rgba[..info.buffer_size()].to_vec(),
        width: info.width,
        height: info.height,
    })
}

fn egui_wgpu_callback(rect: egui::Rect, drawing: Drawing) -> egui::Shape {
    eframe::egui_wgpu::Callback::new_paint_callback(rect, drawing).into()
}

impl eframe::App for Curva {
    /// A normal close: the recovery copy is no longer needed.
    fn on_exit(&mut self) {
        if let Some(autosave) = &self.autosave {
            autosave.finish();
        }
        // The arrangement is only a convenience; failing to keep it is not worth stopping for.
        if self.benchmark.is_none()
            && let Some(file) = layout::file()
        {
            let _ = self.layout.save(&file);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.frame_ui(ui, frame);
    }

    /// `--ui-checks` feeds its pointer events here, as the window's own input for the frame.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(checks) = self.startup.ui_checks.as_mut() {
            // A check's frames can take seconds in a debug build, far more than egui's 0.3 s
            // for two clicks to make a double-click, so the checks allow a longer gap.
            ctx.options_mut(|options| options.input_options.max_double_click_delay = 120.0);
            raw_input.events.extend(checks.due_events());
        }
    }
}

impl Curva {
    /// Keys go to the command line unless another text box has them. A toggle or button clicked
    /// last holds the focus too, and it took Space and the letters typed (owner, 22 November
    /// 2026), so the command line takes the focus back before anything sees this frame's keys.
    fn keys_to_command_line(&mut self, ctx: &egui::Context) {
        let focused = ctx.memory(|memory| memory.focused());
        self.naming_layer = ctx.text_edit_focused() && focused != self.command_field;
        if let Some(field) = self.command_field
            && !self.naming_layer
            && focused != Some(field)
            && self.gumball_state.gumball_typing.is_none()
        {
            ctx.memory_mut(|memory| memory.request_focus(field));
        }
    }

    /// The dialogs that open over the window, in the order they are shown.
    fn dialogs(&mut self, ui: &mut egui::Ui) {
        self.approval_window(ui);
        self.recovery_window(ui);
        self.close_prompt(ui);
    }

    fn frame_ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.take_ui_harnesses(ui);
        self.apply_theme(ui.ctx());
        self.serve_file_dialogs(frame);
        self.follow_space();
        self.text_editor(ui.ctx());
        // Opening or starting a model makes a new document, so its undo limits are set here.
        let limits = self.settings.undo_limits();
        if self.doc.undo_limits() != limits {
            self.doc.set_undo_limits(limits);
        }
        // Linked blocks are read again when Curva gets focus back, in case their files changed.
        let has_focus = ui.ctx().input(|input| input.focused);
        if has_focus && !self.window_had_focus && !self.doc.definitions().is_empty() {
            self.reload_linked(false);
        }
        self.window_had_focus = has_focus;
        // Keys go to whichever field has focus; the command line takes them when no other does.
        self.keys_to_command_line(ui.ctx());
        // Before the panels, so its Enter is not also taken by the command line.
        self.gumball_value_box(ui.ctx());
        // Before the panels too, so their Tab, Enter and Space are not taken by the command line.
        self.selection_menu(ui.ctx());
        self.tab_through_objects(ui.ctx());
        self.share_work_plane();
        // The panels float over the viewports, which take the area they leave free.
        let (free, reach) = self.panels(ui.ctx(), ui.max_rect());
        self.keep_agent_link(ui.ctx());
        self.serve_agents();
        self.dialogs(ui);
        self.mesh_panel(ui.ctx());
        self.sketchup_import_window(ui);
        self.unit_question(ui.ctx());
        self.close_question(ui.ctx());
        if let Some(autosave) = &mut self.autosave {
            autosave.tick(&self.doc, std::time::Instant::now());
        }
        // A command working on its own thread carries on once its work is done; meanwhile the
        // frames keep coming so the command bar's progress moves (#480).
        if self.processor.poll(&mut self.doc) || !curva_document::progress::running().is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        // What is typed holds the preview and the next click, as long as it stays typed (#510).
        self.processor.set_typed(&self.doc, &self.typed);
        self.apply_view_request();
        self.frame_benchmark();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::current().window))
            .show(ui, |ui| self.viewports(ui, free, reach));
        if self.processor.take_typed_used() {
            self.typed.clear();
        }
        if let Some(benchmark) = &mut self.benchmark {
            self.panes[PERSPECTIVE].camera.orbit(BENCHMARK_DRAG, 0.0);
            // Snapping is measured with every snap on, the slowest case.
            let every_snap = SnapSet {
                near: true,
                ..self.snaps
            };
            let started = std::time::Instant::now();
            benchmark.settle_snapping(&self.outlines);
            let _ = self.outlines.snap(
                &self.panes[PERSPECTIVE].camera,
                [400.0, 300.0],
                [800.0, 600.0],
                &every_snap,
                Some([0.0; 3]),
            );
            benchmark.note_snap(started);
            benchmark.select_step(&mut self.doc);
            if benchmark.record(ui, frame) {
                benchmark.report(frame);
                self.window_closing = close_prompt::Closing::Confirmed;
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                self.benchmark = None;
            }
        }
    }
}

fn main() -> Result<(), String> {
    // Lines a format writes for the log, such as a DWG's type codes, go to `curva.log` too.
    curva_document::log_file::set_log(notices::append_to_log);
    let result = run();
    if let Err(error) = &result {
        // Without a console the error would be lost, so it is kept where a user can find it.
        if let Some(folder) = recovery::app_folder() {
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::write(
                folder.join("curva.log"),
                format!("Curva could not run: {error}\n"),
            );
        }
    }
    result
}

fn run() -> Result<(), String> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| flag_value(&arguments, flag);
    if arguments.iter().any(|argument| argument == "--mcp") {
        if arguments.iter().any(|argument| argument == "--connect") {
            return curva_mcp::bridge_to_window();
        }
        let mut server = curva_mcp::Server::new(mcp_picture);
        return server
            .serve(std::io::stdin().lock(), std::io::stdout().lock())
            .map_err(|error| error.to_string());
    }
    if let Some(folder) = value("--look-pictures") {
        return agent::look_pictures(std::path::Path::new(folder));
    }
    if let Some(path) = value("--picture") {
        return picture_from_arguments(&arguments, path);
    }
    // `--sheets-png <folder> --open <model>`: each sheet of a saved model as a PNG, no window.
    if let Some(folder) = value("--sheets-png") {
        let model = value("--open").ok_or("--sheets-png needs --open <model>")?;
        for name in
            sheets_png::sheets_png(std::path::Path::new(model), std::path::Path::new(folder))?
        {
            println!("{name}");
        }
        return Ok(());
    }
    // The engine's one-off set-up, done now on a thread of its own rather than during the first
    // command (#835: it froze the first Box preview for seconds on a busy machine).
    drop(curva_kernel::warm_up());
    // A model given on the command line opens, as after an update: the first argument that a
    // format Curva opens reads (`.curva`, Rhino, DWG, DXF, SketchUp, STEP, ...).
    let file = arguments
        .iter()
        .find(|argument| opens_at_start(argument))
        .map(std::path::PathBuf::from);
    let benchmark = benchmark_from_arguments(&arguments);
    // `--open <file>` with `--orbit-benchmark`: orbit a model from a file (`.3dm`, `.dwg`, `.dxf`
    // or `.curva`) instead of a generated scene.
    let pictures = value("--ui-pictures")
        .map(|folder| ui_pictures::UiPictures::new(std::path::Path::new(folder)));
    // `--ui-checks <folder>`: Curva's checks, fed to itself. Everything it keeps per user goes to
    // `<folder>\app-data`, so the owner's files are neither read nor written.
    let options = ui_checks::Options {
        saved_layout: arguments
            .iter()
            .any(|argument| argument == "--saved-layout"),
        first_sheet: arguments.iter().any(|argument| argument == "--first-sheet"),
        check: value("--check")
            .map_or("layouts", String::as_str)
            .to_owned(),
    };
    let checks = value("--ui-checks").map(|folder| {
        recovery::use_checks_folder(std::path::Path::new(folder).join("app-data"));
        ui_checks::UiChecks::new(std::path::Path::new(folder), options)
    });
    let checking = checks.is_some();
    // With the checks, `--open <file>` loads the model too (`.3dm`, `.dwg`, `.dxf` or `.curva`).
    let model = value("--open")
        .filter(|_| benchmark.is_some() || checking)
        .map(std::path::PathBuf::from);
    eframe::run_native(
        "Curva",
        native_options(),
        Box::new(move |context| {
            let mut app = Curva::new(context, benchmark).opened(&context.egui_ctx, file.as_deref());
            app.startup.pictures_run = pictures.is_some() || checking;
            app.startup.ui_pictures = pictures;
            app.startup.ui_checks = checks;
            if let Some(path) = model.as_deref() {
                app.open_for_benchmark(path);
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|error| error.to_string())
}

/// The word after `flag` on the command line, if both are there.
/// Whether a command-line argument is a file that Curva opens on its own (its format has an
/// opener), so that a double-click on it starts Curva with the model.
fn opens_at_start(argument: &str) -> bool {
    curva_formats::all()
        .of(std::path::Path::new(argument))
        .is_some_and(|format| format.open.is_some())
}

fn flag_value<'a>(arguments: &'a [String], flag: &str) -> Option<&'a String> {
    arguments
        .iter()
        .position(|argument| argument == flag)
        .and_then(|index| arguments.get(index + 1))
}

/// `--picture <path>`: runs `--run`'s command lines and saves a picture to `path`, in `--style`
/// if given, of `--scene` if given, from `--view` if given.
fn picture_from_arguments(arguments: &[String], path: &str) -> Result<(), String> {
    let value = |flag: &str| flag_value(arguments, flag);
    let script = value("--run").map_or("", String::as_str);
    let style = match value("--style") {
        Some(name) => Some(
            curva_viewport::PictureStyle::named(name)
                .ok_or_else(|| format!("unknown style: {name}"))?,
        ),
        None => None,
    };
    let scene = value("--scene").and_then(|name| BenchmarkScene::named(name));
    // A standard view by name, any case: top, front, right or perspective.
    let view = value("--view").and_then(|name| {
        [
            StandardView::Top,
            StandardView::Front,
            StandardView::Right,
            StandardView::Perspective,
        ]
        .into_iter()
        .find(|view| view.key().eq_ignore_ascii_case(name))
    });
    picture(path, script, style, scene, view)
}

/// `--orbit-benchmark`: the scene to orbit, if asked for.
fn benchmark_from_arguments(arguments: &[String]) -> Option<BenchmarkScene> {
    let value = |flag: &str| flag_value(arguments, flag);
    arguments
        .iter()
        .any(|argument| argument == "--orbit-benchmark")
        .then(|| {
            let count = |flag: &str| value(flag).and_then(|n| n.parse().ok());
            // A named scene (`--scene medium`, `large` or `far`), with `--curves` and `--solids`
            // changing its counts if given.
            let scene = value("--scene")
                .and_then(|name| BenchmarkScene::named(name))
                .unwrap_or_default();
            BenchmarkScene {
                curves: count("--curves").unwrap_or(scene.curves),
                solids: count("--solids").unwrap_or(scene.solids),
                splines: count("--splines").unwrap_or(scene.splines),
                trees: count("--trees").unwrap_or(scene.trees),
                meshes: count("--meshes").unwrap_or(scene.meshes),
                select: arguments.iter().any(|argument| argument == "--select"),
                wireframe: arguments.iter().any(|argument| argument == "--wireframe"),
                occlusion: arguments.iter().any(|argument| argument == "--occlusion"),
                shadows: arguments.iter().any(|argument| argument == "--shadows"),
                ..scene
            }
        })
}

/// The window and its graphics: drawn with wgpu, not waiting for the display, with depth, and
/// maximised.
fn native_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        // Waiting for the display adds a frame or more of lag: over Remote Desktop the display runs
        // at 32 Hz, and measured frames took 31 ms this way against 2 ms without waiting.
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            surface: eframe::egui_wgpu::SurfaceConfig {
                present_mode: eframe::wgpu::PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: Some(1),
            },
            // The viewport says what it asks of the graphics card: the baseline every
            // supported card has, plus optional extras when present (spec
            // `display-pipeline.md` §5).
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(
                eframe::egui_wgpu::WgpuSetupCreateNew {
                    device_descriptor: std::sync::Arc::new(|adapter| {
                        curva_viewport::device_descriptor(adapter, true)
                    }),
                    ..eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle()
                },
            ),
            ..eframe::egui_wgpu::WgpuConfiguration::default()
        },
        // Shaded views need depth, so nearer faces hide farther ones.
        depth_buffer: DEPTH_BITS,
        viewport: match window_icon() {
            Some(icon) => egui::ViewportBuilder::default()
                .with_icon(icon)
                .with_app_id(desktop::APP_ID)
                .with_maximized(true),
            None => egui::ViewportBuilder::default()
                .with_app_id(desktop::APP_ID)
                .with_maximized(true),
        },
        ..eframe::NativeOptions::default()
    }
}

/// A program to run without a console window of its own: on Windows, a console program started
/// from Curva (a GUI program) would otherwise flash one up.
pub(crate) fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut command = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW.
        command.creation_flags(0x0800_0000);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_icon_reads_as_a_square_with_see_through_corners() {
        let icon = window_icon().expect("the icon reads");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        // The corner is outside the mark; the middle is on it, where the tube crosses.
        assert_eq!(icon.rgba[3], 0);
        let middle = (128 * 256 + 128) * 4;
        assert_eq!(icon.rgba[middle + 3], 255);
    }
}

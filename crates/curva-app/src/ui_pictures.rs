//! `curva --ui-pictures <folder>` saves pictures of Curva's own window in several states (both
//! themes, Settings, a command running, the Print, Layouts and Style panels, and the dialogs), taken by the window itself
//! through egui, so the interface can be looked at without anyone driving the screen. It opens a
//! small building to show, then closes when the last picture is saved.

use crate::*;

/// The window's size in the pictures, in points.
const WINDOW: egui::Vec2 = egui::vec2(1600.0, 1000.0);
/// Frames to let a state settle (panels slide, the scene draws) before its picture; or fewer that
/// took as long, on a computer that draws slowly.
const SETTLE: u32 = 40;
const SETTLE_SLOW: (u32, std::time::Duration) = (12, std::time::Duration::from_secs(5));

/// The states pictured, in the order taken, each with its file name.
const STATES: &[&str] = &[
    "1-main-dark",
    "2-main-light",
    "20-search",
    "21-command-sheet",
    "3-command-running",
    "22-properties-wall",
    "23-properties-several",
    "24-properties-command",
    "25-layers",
    "4-settings",
    "5-print",
    "6-layouts",
    "7-display-panel",
    "8-mesh-settings",
    "9-sketchup-import",
    "10-units-question",
    "11-recovery",
    "12-selected-layer",
    "13-styles",
    "14-style-objects",
    "15-layout-open",
    "16-inside-detail",
    "17-layouts-list",
    // Before 18, which puts a ball and a block in place of the building the details show.
    "19-detail-selected",
    "18-mesh-preview",
    "25-section-grip",
    "26-section-grip-wide",
    "27-door-slide",
    "28-rotate-grip",
    "29-rotate-grip-no-gumball",
    "30-chair-gumball-off",
    "31-chair-gumball-on",
    "32-wall-gumball-off",
    "33-wall-gumball-on",
    "34-wall-one-layer",
    "35-wall-core-style",
];

/// Where the pictures go and how far along they are.
pub(crate) struct UiPictures {
    folder: std::path::PathBuf,
    state: usize,
    /// The states taken: all, or those whose numbers `CURVA_PICTURES_ONLY` lists, as `3,22`.
    states: Vec<&'static str>,
    frames: u32,
    since: std::time::Instant,
    asked: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl UiPictures {
    pub(crate) fn new(folder: &std::path::Path) -> Self {
        Self {
            folder: folder.to_owned(),
            state: 0,
            states: chosen_states(),
            frames: 0,
            since: std::time::Instant::now(),
            asked: None,
        }
    }

    fn settled(&self) -> bool {
        let (frames, time) = SETTLE_SLOW;
        self.frames > SETTLE || (self.frames > frames && self.since.elapsed() > time)
    }
}

fn chosen_states() -> Vec<&'static str> {
    let Ok(only) = std::env::var("CURVA_PICTURES_ONLY") else {
        return STATES.to_vec();
    };
    let wanted = |state: &str| {
        let number = state.split('-').next();
        only.split(',').any(|chosen| Some(chosen) == number)
    };
    STATES.iter().copied().filter(|s| wanted(s)).collect()
}

impl Curva {
    /// Moves the pictures along: sets up each state, waits for it to settle, asks the window for
    /// a picture of itself, and saves it when it comes; closes the window after the last.
    pub(crate) fn take_ui_pictures(&mut self, ctx: &egui::Context) {
        let Some(mut pictures) = self.startup.ui_pictures.take() else {
            return;
        };
        ctx.request_repaint();
        if pictures.state == 0 && pictures.frames == 0 {
            // The standard arrangement, so the pictures never depend on a saved one.
            self.reset_layout();
            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            self.picture_model();
            self.processor.submit(&mut self.doc, "ZoomExtents");
        }
        if pictures.state == 0 && pictures.frames < 3 {
            // `CURVA_PICTURES_WIDTH` and `CURVA_PICTURES_HEIGHT` take them in a window of that
            // size, and `CURVA_PICTURES_SIZE` at that interface size, in percent.
            let number = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<f32>().ok());
            self.settings.interface_size =
                number("CURVA_PICTURES_SIZE").map_or(100, |size| size as u32);
            let size = egui::vec2(
                number("CURVA_PICTURES_WIDTH").unwrap_or(WINDOW.x),
                number("CURVA_PICTURES_HEIGHT").unwrap_or(WINDOW.y),
            );
            let size = size / ctx.zoom_factor();
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size));
        }
        if pictures.states.is_empty() {
            self.close_now(ctx);
            return;
        }
        if pictures.frames == 0 {
            pictures.since = std::time::Instant::now();
            self.set_up_picture(pictures.states[pictures.state]);
            if pictures.states[pictures.state] == "18-mesh-preview" {
                panels::mesh::turn_preview_on(ctx);
            }
        }
        pictures.frames += 1;
        let saved = pictures
            .asked
            .as_ref()
            .is_some_and(|done| done.load(std::sync::atomic::Ordering::SeqCst));
        if saved {
            pictures.state += 1;
            pictures.frames = 0;
            pictures.asked = None;
            if pictures.state == pictures.states.len() {
                self.close_now(ctx);
                return;
            }
        } else if pictures.settled() && pictures.asked.is_none() {
            let file = pictures
                .folder
                .join(format!("{}.png", pictures.states[pictures.state]));
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (flag, repaint) = (done.clone(), ctx.clone());
            let callback = egui::ScreenshotCallback::new(move |image| {
                if let Err(error) = save_picture(&image, &file) {
                    eprintln!("{}: {error}", file.display());
                }
                flag.store(true, std::sync::atomic::Ordering::SeqCst);
                repaint.request_repaint();
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(callback));
            pictures.asked = Some(done);
        }
        self.startup.ui_pictures = Some(pictures);
    }

    /// A small building, in a file with a name and a folder for the top row.
    fn picture_model(&mut self) {
        let scene = BenchmarkScene {
            curves: 0,
            splines: 0,
            solids: 0,
            shapes: 0,
            trees: 0,
            offset: [0.0; 3],
            select: false,
            wireframe: false,
            building: true,
            house: false,
            meshes: 0,
            occlusion: false,
            shadows: false,
        };
        let _ = benchmark_scene(&mut self.doc, scene);
        // A name and a folder for the top row; nothing is written there.
        let file = std::path::Path::new("Projects")
            .join("Riverside House")
            .join("Phase 2")
            .join("house-plan.curva");
        self.doc.set_path(Some(file));
    }

    /// Puts the window in the state named `name`.
    fn set_up_picture(&mut self, name: &str) {
        // `CURVA_PICTURES_LIGHT` takes every picture in the light theme.
        let light = name.contains("light") || std::env::var_os("CURVA_PICTURES_LIGHT").is_some();
        // `CURVA_PICTURES_SOLID` takes them with solid panels rather than frosted glass.
        self.settings.glass = std::env::var_os("CURVA_PICTURES_SOLID").is_none();
        self.settings.theme = if light {
            theme::ThemeChoice::Light
        } else {
            theme::ThemeChoice::Dark
        };
        if self.processor.is_running() {
            self.processor.cancel(&mut self.doc);
        }
        self.bar.search = top_bar::search::Search::default();
        self.command_bar.sheet = command_bar::Sheet::default();
        self.settings_ui.unit_asked = None;
        self.startup.left_behind = None;
        match name {
            "20-search" => self.bar.search = top_bar::search::Search::typing("sa"),
            "21-command-sheet" => self.command_bar.sheet.toggle(0),
            "3-command-running" => self.processor.submit(&mut self.doc, "Circle"),
            "4-settings" => self.open_settings(SettingsTab::General),
            "5-print" => {
                self.picture_layouts_list();
                self.reset_layout();
                self.open_piece(layout::Piece::Print);
            }
            "6-layouts" => self.open_piece(layout::Piece::Layouts),
            "7-display-panel" => self.open_piece(layout::Piece::Display),
            "8-mesh-settings" => {
                let all: Vec<u64> = self.doc.state().objects.iter().map(|o| o.id).collect();
                self.doc.select(&all);
                self.processor.submit(&mut self.doc, "Mesh");
            }
            "9-sketchup-import" => {
                self.doc.select(&[]);
                self.processor.submit(&mut self.doc, "Import");
                self.processor.submit(&mut self.doc, "picture.skp");
            }
            "10-units-question" => self.settings_ui.unit_asked = Some(curva_document::Unit::Metres),
            "11-recovery" => self.startup.left_behind = Some("recovery.curva".into()),
            "12-selected-layer" => self.picture_selected_layer(),
            "15-layout-open" => self.picture_layout(),
            "16-inside-detail" => self.picture_inside_detail(),
            "17-layouts-list" => self.picture_layouts_list(),
            "18-mesh-preview" => self.picture_mesh_preview(),
            "19-detail-selected" => self.picture_detail_selected(),
            "13-styles" | "14-style-objects" => {
                self.doc.select(&[]);
                self.open_piece(layout::Piece::Styles);
                self.settings_ui.styles.show_tab(if name == "13-styles" {
                    crate::style_panel::StyleTab::Look
                } else {
                    crate::style_panel::StyleTab::Objects
                });
            }
            "22-properties-wall" => self.picture_properties(true),
            "23-properties-several" => self.picture_properties(false),
            "25-layers" => self.picture_layers(),
            "24-properties-command" => self.processor.submit(&mut self.doc, "Fillet"),
            "25-section-grip" => self.picture_section_grip(false),
            "26-section-grip-wide" => self.picture_section_grip(true),
            "27-door-slide" => self.picture_door_slide(),
            "34-wall-one-layer" => self.picture_wall_layers(false),
            "35-wall-core-style" => self.picture_wall_layers(true),
            name => self.set_up_turn_picture(name),
        }
    }

    /// The pictures of the rotate handle and the turned objects, set up in an empty model or a model with a curtain wall.
    fn set_up_turn_picture(&mut self, name: &str) {
        match name {
            "28-rotate-grip" => self.picture_rotate_grip(),
            "29-rotate-grip-no-gumball" => {
                self.picture_rotate_grip();
                self.gumball_on = false;
            }
            "30-chair-gumball-off" => self.picture_turn_object("furniture-chair", false, false),
            "31-chair-gumball-on" => self.picture_turn_object("furniture-chair", false, true),
            "32-wall-gumball-off" => self.picture_turn_object(
                curva_architecture::curtain_walls::CURTAIN_TYPE,
                true,
                false,
            ),
            "33-wall-gumball-on" => self.picture_turn_object(
                curva_architecture::curtain_walls::CURTAIN_TYPE,
                true,
                true,
            ),
            _ => {}
        }
    }
}

impl Curva {
    /// The Layers panel with a tree of layers, one of them picked, scrolled as it starts.
    fn picture_layers(&mut self) {
        self.reset_layout();
        self.open_piece(layout::Piece::Layers);
        let tree: [(&str, [f32; 3], &[&str]); 5] = [
            (
                "Walls",
                [0.62, 0.66, 0.74],
                &["Exterior 300", "Interior 300"],
            ),
            ("Doors", [0.77, 0.55, 0.32], &[]),
            ("Windows", [0.38, 0.67, 0.86], &[]),
            ("Annotation", [0.85, 0.87, 0.91], &["Dimensions", "Axes"]),
            ("Site", [0.55, 0.64, 0.44], &["Plot boundary"]),
        ];
        for (name, colour, under) in tree {
            let parent = self.doc.add_layer(name.to_owned());
            self.doc.set_layer_colour(parent, colour);
            for name in under {
                let made = self.doc.add_sublayer(parent, (*name).to_owned());
                self.doc.set_layer_colour(made, colour);
                self.frames.layers_ui.picked = [made].into();
            }
        }
        if let Some(axes) = self.doc.state().layer_named("Axes") {
            let dashed = curva_document::Linetype::Dashed;
            self.doc.set_layer_linetype(axes, dashed);
            self.doc.set_layer_print_colour(axes, Some([0.0; 3]));
            self.doc.set_layer_print_width(axes, Some(0.25));
        }
    }

    /// Properties in front, with a wall of its own selected, `alone` or with a part of the
    /// building.
    fn picture_properties(&mut self, alone: bool) {
        self.reset_layout();
        self.open_piece(layout::Piece::Properties);
        let is_wall = |o: &&Arc<curva_document::Object>| matches!(o.shape, Shape::Opo(_));
        if !self.doc.state().objects.iter().any(|o| is_wall(&o)) {
            for line in ["Wall", "0,-9000", "6000,-9000", "6000,-5000", ""] {
                self.processor.submit(&mut self.doc, line);
            }
        }
        let objects = &self.doc.state().objects;
        let walls = objects.iter().filter(is_wall).map(|o| o.id);
        let mut ids: Vec<u64> = walls.take(if alone { 1 } else { 2 }).collect();
        if !alone {
            ids.extend(objects.iter().take(12).map(|o| o.id));
        }
        self.doc.select(&ids);
    }

    /// A wall of its own with its layers, as the Wall command makes them: one plain core layer,
    /// or, with `styled`, a finish, a structure core and a finish. Selected, zoomed to, gumball off.
    fn picture_wall_layers(&mut self, styled: bool) {
        self.layout = layout::Layout::default();
        self.doc = curva_document::Document::default();
        let layers = if styled {
            serde_json::json!([
                {"material": "plain", "thickness": 0.05, "function": "finish"},
                {"material": "plain", "thickness": 0.1, "function": "structure", "core": true},
                {"material": "plain", "thickness": 0.05, "function": "finish"}
            ])
        } else {
            serde_json::json!([
                {"material": "plain", "thickness": 0.2, "function": "structure", "core": true}
            ])
        };
        let wall = curva_document::opo::OpoObject::new(curva_architecture::walls::WALL_TYPE)
            .with_input("path", vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]])
            .with_value("layers", layers);
        let id = self.doc.add_opo(wall);
        self.doc.refresh_history();
        self.doc.select(&[id]);
        self.processor.submit(&mut self.doc, "ZoomSelected");
        self.gumball_on = false;
    }

    /// One object of its own in an empty model, selected and zoomed to, with the gumball on or
    /// off, for the rotate handle pictures. The camera is left to ZoomSelected and its glide.
    fn picture_turn_object(&mut self, opo_type: &str, path: bool, gumball: bool) {
        self.layout = layout::Layout::default();
        self.doc = curva_document::Document::default();
        let mut object = curva_document::opo::OpoObject::new(opo_type);
        if path {
            object = object.with_input("path", vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        }
        let id = self.doc.add_opo(object);
        self.doc.refresh_history();
        self.doc.select(&[id]);
        self.processor.submit(&mut self.doc, "ZoomSelected");
        self.gumball_on = gumball;
    }

    /// A curtain wall of its own, selected, with the gumball on, so the rotate handle shows beside it.
    fn picture_rotate_grip(&mut self) {
        self.layout = layout::Layout::default();
        // A curtain wall: on main it is the one placed object with a body that the rotate handle turns.
        let wall =
            curva_document::opo::OpoObject::new(curva_architecture::curtain_walls::CURTAIN_TYPE)
                .with_input("path", vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]);
        let id = self.doc.add_opo(wall);
        self.doc.refresh_history();
        self.doc.select(&[id]);
        self.processor.submit(&mut self.doc, "ZoomSelected");
    }

    /// A section line of its own, selected, so its depth grip and flip arrow show.
    fn picture_section_grip(&mut self, wide: bool) {
        self.layout = layout::Layout::default();
        let points = vec![[-6000.0, -6000.0, 0.0], [6000.0, -6000.0, 0.0]];
        if let Some(id) = self.doc.add_section_line(points, 4000.0, "A") {
            self.doc.select(&[id]);
            self.processor.submit(&mut self.doc, "ZoomSelected");
            // The wide picture frames everything, so the gumball is drawn at another scale.
            if wide {
                self.processor.submit(&mut self.doc, "ZoomExtents");
            }
        }
    }

    /// A door of its own in a wall, selected, so its slide grip shows.
    fn picture_door_slide(&mut self) {
        self.layout = layout::Layout::default();
        let wall = self.doc.add_opo(
            curva_document::opo::OpoObject::new(curva_architecture::walls::WALL_TYPE)
                .with_input("path", vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]),
        );
        let door = curva_document::opo::OpoObject::new(curva_architecture::doors::DOOR_TYPE)
            .hosted(curva_document::opo::Host::new(wall, 3000.0));
        let id = self.doc.add_opo(door);
        self.doc.refresh_history();
        self.doc.select(&[id]);
        self.processor.submit(&mut self.doc, "ZoomSelected");
    }

    /// A layout open: one detail on its page, one half off it, and a line on the desk, all of
    /// which show (#872); the Display panel's view picker is greyed.
    fn picture_layout(&mut self) {
        self.reset_layout();
        self.open_piece(layout::Piece::Display);
        let size = [420.0, 297.0];
        let unit = curva_document::layouts::PaperUnit::Millimetres;
        let sheet = self.doc.add_layout_sized("Plan".to_owned(), size, unit);
        self.doc.set_space(Some(sheet));
        for ([x0, y0], [x1, y1], view) in [
            ([20.0, 40.0], [250.0, 270.0], "Top"),
            ([300.0, 120.0], [520.0, 270.0], "Front"),
        ] {
            let corners = vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]];
            let Ok(frame) = Curve::polyline(corners, true) else {
                continue;
            };
            let frame = self.doc.add(frame);
            self.doc.add_detail(
                sheet,
                curva_document::layouts::Detail {
                    frame,
                    projection: view.to_owned(),
                    target: [0.0; 3],
                    distance: 1.0,
                    scale: Some(0.005),
                    display: "Wireframe".to_owned(),
                    locked: false,
                    hidden_layers: Vec::new(),
                    look: None,
                },
            );
        }
        if let Ok(line) = Curve::line([300.0, -25.0, 0.0], [500.0, 60.0, 0.0]) {
            self.doc.add(line);
        }
        self.doc.select(&[]);
    }

    /// The Layouts panel listing sheets in two folders, one sheet open (#874).
    fn picture_layouts_list(&mut self) {
        self.go_to_space(self.open_layout());
        self.open_piece(layout::Piece::Layouts);
        let unit = curva_document::layouts::PaperUnit::Millimetres;
        for (folder, number, name, size) in [
            ("Licensing", "A-101", "Ground floor plan", [420.0, 297.0]),
            ("Licensing", "A-102", "First floor plan", [420.0, 297.0]),
            ("Licensing", "A-201", "Street elevation", [841.0, 594.0]),
            ("Construction", "A-501", "Stair details", [297.0, 420.0]),
        ] {
            let sheet = self.doc.add_layout_sized(name.to_owned(), size, unit);
            let number_key = curva_document::layout_folders::NUMBER;
            self.doc.set_layout_text(sheet, number_key, number);
            self.doc.place_layout(sheet, Some(folder), None);
        }
    }

    /// The mesh panel with Preview on, its mesh's edges over a ball and a block (#407).
    fn picture_mesh_preview(&mut self) {
        self.reset_layout();
        self.go_to_space(None);
        let ids: Vec<u64> = self.doc.state().objects.iter().map(|o| o.id).collect();
        self.doc.select(&ids);
        self.processor.submit(&mut self.doc, "Delete");
        let block = curva_kernel::Body::cuboid([20.0, -8.0, -10.0], [16.0, 16.0, 20.0]);
        let ball = curva_kernel::Body::sphere([0.0; 3], 12.0);
        for body in [ball, block].into_iter().flatten() {
            self.doc.add_body(body);
        }
        self.processor.submit(&mut self.doc, "ZoomExtents");
        let all: Vec<u64> = self.doc.state().objects.iter().map(|o| o.id).collect();
        self.doc.select(&all);
        self.processor.submit(&mut self.doc, "Mesh");
    }

    /// The first detail of the open layout worked in (#873): a line drawn by command goes into the
    /// model, so both details show it, and an object of the model is selected with its gumball.
    fn picture_inside_detail(&mut self) {
        let layout = self.open_layout().unwrap_or_default();
        let Some(frame) = self.doc.details_on(layout).first().map(|(d, _)| d.frame) else {
            return;
        };
        self.enter_detail(frame);
        for typed in ["Line", "-20000,-20000,0", "20000,20000,0"] {
            self.processor.submit(&mut self.doc, typed);
        }
        if let Some(id) = self.doc.state().objects.last().map(|o| o.id) {
            self.doc.select(&[id]);
        }
    }

    /// A detail selected by its frame on a layout just made (#1003): the frame in the selection's
    /// colour with the gumball on it, as Rhino 8 shows a selected detail.
    fn picture_detail_selected(&mut self) {
        self.picture_layout();
        let Some(sheet) = self.doc.space() else {
            return;
        };
        if let Some(frame) = self.doc.details_on(sheet).first().map(|(d, _)| d.frame) {
            self.doc.select(&[frame]);
        }
    }

    /// Half the building on a Trees layer and two of its objects selected, so the Layers panel
    /// shows the layer of what is selected softly lit.
    fn picture_selected_layer(&mut self) {
        self.reset_layout();
        let trees = self.doc.add_layer("Trees".to_owned());
        let ids: Vec<u64> = self.doc.state().objects.iter().map(|o| o.id).collect();
        let half = &ids[..ids.len() / 2];
        self.doc.move_to_layer(half, trees);
        self.doc.select(&half[..half.len().min(2)]);
    }
}

/// Saves `image` as a PNG file at `file`.
pub(crate) fn save_picture(image: &egui::ColorImage, file: &std::path::Path) -> Result<(), String> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    let [width, height] = image.size;
    let out = std::fs::File::create(file).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(out), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = image.pixels.iter().flat_map(|c| c.to_array()).collect();
    writer.write_image_data(&bytes).map_err(|e| e.to_string())
}

//! Small pictures of the saved views for the Views panel (spec `layouts-and-views-panels.md` §2.2, the picture beside
//! each view). Each is drawn from the view's own look on a background thread, from a copy of the model, one view at a
//! time, and drawn again only when the view or the model has changed. A picture is not started while the model is still
//! moving or the pointer is down. Until a picture is ready the row shows an outline, so the panel never waits for one.

use crate::sheet_thumbs::still;
use curva_document::Document;
use curva_document::SavedView;
use curva_document::layouts::{Detail, PaperUnit};
use curva_kernel::Curve;
use curva_viewport::print::PrintColour;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// The picture's resolution, in dots per inch: small, for a row of the panel.
const VIEW_DPI: f64 = 20.0;
/// The picture's height in the panel, in points; its width follows the paper's proportions.
const PICTURE_HEIGHT: f32 = 34.0;
/// The paper each picture is drawn on, in millimetres.
const PAPER: [f64; 2] = [150.0, 110.0];
/// The scale a flat view is drawn at when it was saved without one (1:100).
const DEFAULT_SCALE: f64 = 0.01;
/// How long the model must stay unchanged before a picture is started.
const STILL: Duration = Duration::from_millis(500);

/// The pictures of the saved views, and the one being drawn.
#[derive(Default)]
pub(crate) struct ViewPictures {
    /// The picture of each view that has one.
    textures: HashMap<u64, egui::TextureHandle>,
    /// What each view's picture was last made from, whether or not it came out.
    made: HashMap<u64, u64>,
    /// The model's undo mark at the last look, and when it last changed.
    seen: Option<(usize, Instant)>,
    /// The views whose picture is out of date, in the panel's order.
    stale: Vec<u64>,
    /// The view being drawn in the background, with its key and where its picture comes back.
    working: Option<(u64, u64, Receiver<Option<egui::ColorImage>>)>,
}

impl ViewPictures {
    /// Keeps the pictures in step with the views: queues the out-of-date ones, collects a finished one, and starts
    /// the next when the model has been still for a while and the pointer is up.
    pub(crate) fn update(&mut self, ctx: &egui::Context, doc: &Document) {
        let now = Instant::now();
        let mark = doc.undo_mark();
        if self.seen.is_none_or(|(seen, _)| seen != mark) {
            self.seen = Some((mark, now));
        }
        self.queue_stale(doc, mark);
        self.collect(ctx);
        let quiet = self.seen.is_some_and(|(_, since)| still(since, now));
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        if self.working.is_none() && quiet && !pointer_down && !self.stale.is_empty() {
            let view = self.stale.remove(0);
            if let Some(saved) = doc.view_by_id(view).cloned() {
                self.start(doc, view, key_for(&saved, mark), saved);
            }
        }
        if self.working.is_some() {
            ctx.request_repaint();
        } else if !self.stale.is_empty() {
            ctx.request_repaint_after(STILL);
        }
    }

    /// Queues the views whose picture no longer matches them or the model, and forgets those that are gone.
    fn queue_stale(&mut self, doc: &Document, mark: usize) {
        let ids: Vec<u64> = doc.views().iter().map(|view| view.id).collect();
        self.textures.retain(|id, _| ids.contains(id));
        self.made.retain(|id, _| ids.contains(id));
        self.stale.retain(|id| ids.contains(id));
        for view in doc.views() {
            let key = key_for(view, mark);
            let current = self.made.get(&view.id) == Some(&key);
            let queued = self.stale.contains(&view.id);
            let busy = self
                .working
                .as_ref()
                .is_some_and(|(id, _, _)| *id == view.id);
            if !current && !queued && !busy {
                self.stale.push(view.id);
            }
        }
    }

    /// Takes the picture of the view being drawn, if it has come back.
    fn collect(&mut self, ctx: &egui::Context) {
        let Some((view, key, done)) = self.working.take() else {
            return;
        };
        match done.try_recv() {
            Ok(image) => {
                self.made.insert(view, key);
                match image {
                    Some(image) => {
                        let texture = ctx.load_texture(
                            format!("view {view}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        );
                        self.textures.insert(view, texture);
                    }
                    None => {
                        self.textures.remove(&view);
                    }
                }
            }
            Err(TryRecvError::Empty) => self.working = Some((view, key, done)),
            Err(TryRecvError::Disconnected) => {}
        }
    }

    /// Draws `saved` on a background thread, from a copy of the model.
    fn start(&mut self, doc: &Document, view: u64, key: u64, saved: SavedView) {
        let copy = doc.read_copy();
        let (sender, done) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(draw(copy, &saved));
        });
        self.working = Some((view, key, done));
    }

    /// Paints the view's picture in its row, or an outline until the picture is ready.
    pub(crate) fn paint(&self, ui: &mut egui::Ui, view: u64) {
        let ratio = PAPER[0] / PAPER[1];
        let size = egui::vec2(PICTURE_HEIGHT * ratio as f32, PICTURE_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        match self.textures.get(&view) {
            Some(texture) => {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter()
                    .image(texture.id(), rect, uv, egui::Color32::WHITE);
            }
            None => {
                let stroke = ui.visuals().widgets.noninteractive.fg_stroke;
                ui.painter()
                    .rect_stroke(rect, 0.0, stroke, egui::StrokeKind::Inside);
            }
        }
    }
}

/// What a view's picture is made from: the view as saved, and the model's undo mark, so a change to either remakes it.
fn key_for(view: &SavedView, mark: usize) -> u64 {
    let mut hasher = DefaultHasher::new();
    format!("{view:?}").hash(&mut hasher);
    mark.hash(&mut hasher);
    hasher.finish()
}

/// The view drawn as a picture: a sheet of its own with one detail that looks the way the view looks, printed through
/// the same drawing code as the sheets. A flat view is drawn at its saved scale; a perspective one has none.
fn draw(mut doc: Document, saved: &SavedView) -> Option<egui::ColorImage> {
    let layout = doc.add_layout_sized("View".to_owned(), PAPER, PaperUnit::Millimetres);
    doc.set_space(Some(layout));
    let corners = vec![
        [10.0, 10.0, 0.0],
        [140.0, 10.0, 0.0],
        [140.0, 100.0, 0.0],
        [10.0, 100.0, 0.0],
    ];
    let frame = doc.add(Curve::polyline(corners, true).ok()?);
    let flat = saved.kind != "Perspective";
    doc.add_detail(
        layout,
        Detail {
            crop: None,
            frame,
            projection: saved.kind.clone(),
            target: saved.target,
            distance: saved.distance,
            scale: flat.then(|| saved.scale.unwrap_or(DEFAULT_SCALE)),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let drawing =
        curva_viewport::print::layout_drawing(&doc, layout, &fields, PrintColour::Display)?;
    let (width, height, rgb) = curva_viewport::print::page_rgb(&drawing.page, VIEW_DPI);
    Some(egui::ColorImage::from_rgb([width, height], &rgb))
}

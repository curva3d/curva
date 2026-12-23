//! Thumbnails of views and sheets for the panels (spec `layouts-and-views-panels.md` §2.2 and §3):
//! 64 by 48 points, drawn one at a time on a worker thread from a copy of the model, kept in memory
//! only, and drawn again only when what a thumbnail shows has changed: its own view or sheet, or the
//! model, which any picture may show. A grey box until the first picture is there.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

use curva_document::layouts::PaperUnit;
use curva_document::{Document, State, ViewsSnapshot};
use eframe::egui;

/// What a thumbnail shows: a view, or a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Thumb {
    View(u64),
    Sheet(u64),
}

/// A thumbnail's size on screen, in points.
pub(crate) const SIZE: [f32; 2] = [64.0, 48.0];

/// The paper a view's thumbnail is drawn on, in millimetres, and the resolution it is drawn at.
const PAPER_MM: [f64; 2] = [64.0, 48.0];
const DPI: f64 = 50.0;

/// The pixels of a picture: width, height and RGB bytes; None when it cannot be drawn.
type Picture = Option<(usize, usize, Vec<u8>)>;

/// A batch for the worker: the thumbnails to draw, and the model and views they are drawn from.
type Job = (Vec<Thumb>, State, ViewsSnapshot);

/// The thumbnails, and the worker that draws them.
pub(crate) struct Thumbnails {
    requests: Sender<Job>,
    results: Receiver<(Thumb, Picture)>,
    images: HashMap<Thumb, egui::TextureHandle>,
    /// What each thumbnail was last asked to draw, as text: its own view or sheet, and for a sheet
    /// the views its details show.
    drawn: HashMap<Thumb, String>,
    /// How many thumbnails the worker has still to send back.
    waiting: usize,
    /// The model the thumbnails were last asked to draw from.
    drawn_from: Option<State>,
    /// When the program last had input, and when the model was last compared, in seconds.
    last_input: f64,
    last_check: f64,
}

impl Default for Thumbnails {
    fn default() -> Self {
        let (requests, jobs) = channel::<Job>();
        let (done, results) = channel::<(Thumb, Picture)>();
        // One worker: its batches are drawn one thumbnail at a time, in order.
        std::thread::spawn(move || {
            for (keys, state, views) in jobs {
                for key in keys {
                    if done.send((key, render(&state, &views, key))).is_err() {
                        return;
                    }
                }
            }
        });
        Self {
            requests,
            results,
            images: HashMap::new(),
            drawn: HashMap::new(),
            waiting: 0,
            drawn_from: None,
            last_input: 0.0,
            last_check: f64::NEG_INFINITY,
        }
    }
}

impl Thumbnails {
    /// Brings in what the worker has drawn, and asks for the thumbnails that have changed when the
    /// program has been idle for a second. Call once a frame.
    pub(crate) fn update(&mut self, ctx: &egui::Context, doc: &Document, keys: &[Thumb]) {
        let now = ctx.input(|input| input.time);
        if ctx.input(|input| !input.events.is_empty()) {
            self.last_input = now;
        }
        while let Ok((key, picture)) = self.results.try_recv() {
            self.waiting = self.waiting.saturating_sub(1);
            if let Some((width, height, rgb)) = picture {
                let image = egui::ColorImage::from_rgb([width, height], &rgb);
                let texture =
                    ctx.load_texture(format!("{key:?}"), image, egui::TextureOptions::LINEAR);
                self.images.insert(key, texture);
            }
            ctx.request_repaint();
        }
        let idle = now - self.last_input >= 1.0;
        if self.waiting == 0 && idle && now - self.last_check >= 1.0 && !keys.is_empty() {
            self.last_check = now;
            self.ask_for_changed(doc, keys);
        }
        if !keys.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
    }

    /// Asks the worker for the thumbnails whose content differs from what was last asked for. A
    /// change to the model redraws all of them, since any object can show in any picture.
    fn ask_for_changed(&mut self, doc: &Document, keys: &[Thumb]) {
        self.images.retain(|key, _| keys.contains(key));
        self.drawn.retain(|key, _| keys.contains(key));
        let model_changed = match &self.drawn_from {
            Some(old) => !old.same_as(doc.state()),
            None => true,
        };
        let mut stale = Vec::new();
        for key in keys {
            let text = content(doc, *key);
            if model_changed || self.drawn.get(key) != Some(&text) {
                self.drawn.insert(*key, text);
                stale.push(*key);
            }
        }
        if stale.is_empty() {
            return;
        }
        self.drawn_from = Some(doc.state().clone());
        self.waiting = stale.len();
        let _ = self
            .requests
            .send((stale, doc.state().clone(), doc.views_snapshot()));
    }

    /// Draws the thumbnail of `key`: its picture, or a grey box until there is one.
    pub(crate) fn show(&self, ui: &mut egui::Ui, key: Thumb) {
        let size = egui::vec2(SIZE[0], SIZE[1]);
        match self.images.get(&key) {
            Some(texture) => {
                ui.add(egui::Image::new(texture).fit_to_exact_size(size));
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
            }
        }
    }
}

/// What a thumbnail draws, as text: a view's own settings, or a sheet's own and the views its
/// details show. A change to either is a change to the thumbnail.
fn content(doc: &Document, key: Thumb) -> String {
    match key {
        Thumb::View(id) => format!("{:?}", doc.view_by_id(id)),
        Thumb::Sheet(id) => {
            let mut text = format!("{:?}", doc.layout(id));
            for (detail, _) in doc.details_on(id) {
                let view = doc
                    .state()
                    .detail_views
                    .get(&detail.frame)
                    .and_then(|view| doc.view_by_id(*view));
                text.push_str(&format!("{detail:?}{view:?}"));
            }
            text
        }
    }
}

/// The picture of `key` in `state` and `views`: a sheet as it prints, or a view drawn on a sheet of
/// its own. None when the view cannot be placed or the sheet is gone.
fn render(state: &State, views: &ViewsSnapshot, key: Thumb) -> Picture {
    let mut doc = Document::from_state_and_views(state.clone(), views.clone());
    let layout = match key {
        Thumb::Sheet(sheet) => sheet,
        Thumb::View(view) => {
            let sheet =
                doc.add_layout_sized("Thumbnail".to_owned(), PAPER_MM, PaperUnit::Millimetres);
            doc.place_view_in_free_space(view, sheet, None, None).ok()?;
            sheet
        }
    };
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let drawing = curva_viewport::print::layout_drawing(
        &doc,
        layout,
        &fields,
        curva_viewport::print::PrintColour::Display,
    )?;
    Some(curva_viewport::print::page_pixels(&drawing.page, DPI))
}

impl crate::Curva {
    /// Brings the thumbnails up to date. Called by the Views and the Layouts panels, so whichever
    /// is showing keeps them current, and nothing is drawn when neither is open.
    pub(crate) fn update_thumbnails(&mut self, ui: &egui::Ui) {
        let keys: Vec<Thumb> = self
            .doc
            .views()
            .iter()
            .map(|view| Thumb::View(view.id))
            .chain(
                self.doc
                    .layouts()
                    .iter()
                    .map(|sheet| Thumb::Sheet(sheet.id)),
            )
            .collect();
        self.frames.thumbnails.update(ui.ctx(), &self.doc, &keys);
    }
}

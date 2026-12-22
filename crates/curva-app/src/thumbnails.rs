//! Thumbnails of views and sheets for the panels (spec `layouts-and-views-panels.md` §2.2 and §3):
//! 64 by 48 points, drawn one at a time on a worker thread from a copy of the model, kept in memory
//! only, and drawn again when the model has changed and the program has been idle for a second. A
//! grey box until the first picture is there.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender, channel};

use curva_document::State;
use curva_document::layouts::PaperUnit;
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

/// The thumbnails, and the worker that draws them.
pub(crate) struct Thumbnails {
    requests: Sender<(Vec<Thumb>, State)>,
    results: Receiver<(Thumb, Picture)>,
    images: HashMap<Thumb, egui::TextureHandle>,
    /// How many thumbnails the worker has still to send back.
    waiting: usize,
    /// The model the thumbnails were drawn from.
    drawn_from: Option<State>,
    /// When the program last had input, and when the model was last compared, in seconds.
    last_input: f64,
    last_check: f64,
}

impl Default for Thumbnails {
    fn default() -> Self {
        let (requests, jobs) = channel::<(Vec<Thumb>, State)>();
        let (done, results) = channel::<(Thumb, Picture)>();
        // One worker: its batches are drawn one thumbnail at a time, in order.
        std::thread::spawn(move || {
            for (keys, state) in jobs {
                for key in keys {
                    if done.send((key, render(&state, key))).is_err() {
                        return;
                    }
                }
            }
        });
        Self {
            requests,
            results,
            images: HashMap::new(),
            waiting: 0,
            drawn_from: None,
            last_input: 0.0,
            last_check: f64::NEG_INFINITY,
        }
    }
}

impl Thumbnails {
    /// Brings in what the worker has drawn, and asks for all of `keys` again when the model has
    /// changed and the program has been idle for a second. Call once a frame.
    pub(crate) fn update(&mut self, ctx: &egui::Context, state: &State, keys: &[Thumb]) {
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
            let changed = match &self.drawn_from {
                Some(old) => !old.same_as(state),
                None => true,
            };
            if changed {
                self.drawn_from = Some(state.clone());
                self.waiting = keys.len();
                let _ = self.requests.send((keys.to_vec(), state.clone()));
            }
        }
        if !keys.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(500));
        }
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

/// The picture of `key` in `state`: a sheet as it prints, or a view drawn on a sheet of its own.
/// None when the view cannot be placed or the sheet is gone.
fn render(state: &State, key: Thumb) -> Picture {
    let mut doc = curva_document::Document::from_state(state.clone());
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
        self.frames
            .thumbnails
            .update(ui.ctx(), self.doc.state(), &keys);
    }
}

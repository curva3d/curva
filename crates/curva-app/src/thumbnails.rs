//! Thumbnails of views and sheets for the panels (spec `layouts-and-views-panels.md` §2.2 and §3):
//! 64 by 48 points, drawn on a worker thread from a copy of the model, kept in memory only. Only the
//! thumbnails on screen are drawn, after the program has been idle for half a second; a thumbnail
//! that changed off screen is drawn when it scrolls into view. Nothing is drawn while no panel
//! shows thumbnails, and the program asks for no repaints once nothing has moved for a second. A
//! grey box until the first picture is there.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use curva_document::fields::FieldContext;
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

/// How long the program must be idle before thumbnails are drawn, in seconds.
const PAUSE: f64 = 0.5;

/// How often the model is compared and the drawing asked for, in seconds.
const CHECK: f64 = 0.25;

/// The pixels of a picture: width, height and RGB bytes; None when it cannot be drawn.
type Picture = Option<(usize, usize, Vec<u8>)>;

/// A batch for the worker: the thumbnails to draw, and the model and views they are drawn from.
type Job = (Vec<Thumb>, State, ViewsSnapshot);

/// The thumbnails, and the worker that draws them.
pub(crate) struct Thumbnails {
    requests: Sender<Job>,
    results: Receiver<(Thumb, Picture)>,
    images: HashMap<Thumb, egui::TextureHandle>,
    /// What each thumbnail was last asked to draw: the model's generation, and its content as text.
    drawn: HashMap<Thumb, (u64, String)>,
    /// The thumbnails a panel has shown on screen since the last check.
    shown: RefCell<HashSet<Thumb>>,
    /// How many thumbnails the worker has still to send back.
    waiting: usize,
    /// The model as last compared, and a count that goes up each time it changes.
    compared: Option<State>,
    generation: u64,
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
                let open = draw_batch(keys, &state, &views, |key, picture| {
                    done.send((key, picture)).is_ok()
                });
                if !open {
                    return;
                }
            }
        });
        Self {
            requests,
            results,
            images: HashMap::new(),
            drawn: HashMap::new(),
            shown: RefCell::new(HashSet::new()),
            waiting: 0,
            compared: None,
            generation: 0,
            last_input: 0.0,
            last_check: f64::NEG_INFINITY,
        }
    }
}

impl Thumbnails {
    /// Brings in what the worker has drawn, and asks for the thumbnails on screen that have changed.
    /// Call once a frame, while a panel that shows thumbnails is open.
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
        if now - self.last_check >= CHECK {
            self.last_check = now;
            self.note_model_change(doc);
            if self.waiting == 0 && now - self.last_input >= PAUSE {
                let shown = std::mem::take(&mut *self.shown.borrow_mut());
                self.ask_for_shown(doc, keys, &shown);
            }
        }
        // Keep checking for a short time after the last input, and wake the frame when a batch is
        // back. Once nothing has moved for a second, no repaint is asked for.
        if now - self.last_input < 1.0 && !keys.is_empty() {
            ctx.request_repaint_after(Duration::from_secs_f64(CHECK));
        }
        if self.waiting > 0 {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    /// Counts a change to the model, which any picture may show.
    fn note_model_change(&mut self, doc: &Document) {
        let changed = match &self.compared {
            Some(old) => !old.same_as(doc.state()),
            None => true,
        };
        if changed {
            self.generation += 1;
            self.compared = Some(doc.state().clone());
        }
    }

    /// Asks the worker for the thumbnails on screen whose content differs from what was last asked
    /// for. Thumbnails off screen are left old until they are shown.
    fn ask_for_shown(&mut self, doc: &Document, keys: &[Thumb], shown: &HashSet<Thumb>) {
        self.images.retain(|key, _| keys.contains(key));
        self.drawn.retain(|key, _| keys.contains(key));
        let mut stale = Vec::new();
        for key in keys.iter().filter(|key| shown.contains(*key)) {
            let mark = (self.generation, content(doc, *key));
            if self.drawn.get(key) != Some(&mark) {
                self.drawn.insert(*key, mark);
                stale.push(*key);
            }
        }
        if stale.is_empty() {
            return;
        }
        self.waiting = stale.len();
        let _ = self
            .requests
            .send((stale, doc.state().clone(), doc.views_snapshot()));
    }

    /// Draws the thumbnail of `key`: its picture, or a grey box until there is one. Records it as on
    /// screen when it is in view.
    pub(crate) fn show(&self, ui: &mut egui::Ui, key: Thumb) {
        let size = egui::vec2(SIZE[0], SIZE[1]);
        let rect = match self.images.get(&key) {
            Some(texture) => {
                ui.add(egui::Image::new(texture).fit_to_exact_size(size))
                    .rect
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
                rect
            }
        };
        if ui.is_rect_visible(rect) {
            self.shown.borrow_mut().insert(key);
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

/// Draws each of `keys` from one document made from `state` and `views`, which all of them share.
/// A view's sheet is made for it and taken away again. `each` gets each picture, and returns false
/// to stop; the result is false when it stopped.
fn draw_batch(
    keys: Vec<Thumb>,
    state: &State,
    views: &ViewsSnapshot,
    mut each: impl FnMut(Thumb, Picture) -> bool,
) -> bool {
    let mut doc = Document::from_state_and_views(state.clone(), views.clone());
    let fields = FieldContext::now(doc.path());
    for key in keys {
        let picture = draw(&mut doc, &fields, key);
        if !each(key, picture) {
            return false;
        }
    }
    true
}

/// The picture of one thumbnail in `doc`: a sheet as it prints, or a view on a sheet of its own.
fn draw(doc: &mut Document, fields: &FieldContext, key: Thumb) -> Picture {
    match key {
        Thumb::Sheet(sheet) => picture_of(doc, sheet, fields),
        Thumb::View(view) => {
            let sheet =
                doc.add_layout_sized("Thumbnail".to_owned(), PAPER_MM, PaperUnit::Millimetres);
            let picture = match doc.place_view_in_free_space(view, sheet, None, None) {
                Ok(_) => picture_of(doc, sheet, fields),
                Err(_) => None,
            };
            doc.delete_layout(sheet);
            picture
        }
    }
}

fn picture_of(doc: &Document, layout: u64, fields: &FieldContext) -> Picture {
    let drawing = curva_viewport::print::layout_drawing(
        doc,
        layout,
        fields,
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

#[cfg(test)]
mod timing {
    use super::*;
    use curva_document::{Grouping, SavedView};
    use curva_kernel::Curve;
    use std::time::Instant;

    fn view(i: usize) -> SavedView {
        SavedView {
            id: 0,
            look: None,
            display: None,
            name: format!("View {i}"),
            kind: "Top".to_owned(),
            target: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            distance: 10.0,
            axes: None,
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            folder: None,
            scale: None,
        }
    }

    /// 40 sheets, 60 views, 3 details per sheet and 300 squares: the model the cloud lane times.
    fn model() -> (Document, Vec<Thumb>) {
        let mut doc = Document::default();
        for i in 0..300 {
            let (x, y) = ((i % 20) as f64 * 1000.0, (i / 20) as f64 * 1000.0);
            let square = Curve::polyline(
                vec![
                    [x, y, 0.0],
                    [x + 500.0, y, 0.0],
                    [x + 500.0, y + 500.0, 0.0],
                    [x, y + 500.0, 0.0],
                ],
                true,
            )
            .unwrap();
            doc.add(square);
        }
        for i in 0..60 {
            doc.save_view(view(i));
        }
        let mut placed = 0;
        for s in 0..40 {
            let paper = curva_document::layouts::paper_size("A3").unwrap();
            let sheet = doc.add_layout(format!("Sheet {s}"), paper, true);
            for v in 0..3 {
                let name = format!("View {}", (s * 3 + v) % 60);
                let id = doc.saved_view(&name).unwrap().id;
                if doc.place_view_in_free_space(id, sheet, None, None).is_ok() {
                    placed += 1;
                }
            }
        }
        println!("details placed: {placed} of 120");
        let keys = doc
            .views()
            .iter()
            .map(|view| Thumb::View(view.id))
            .chain(doc.layouts().iter().map(|sheet| Thumb::Sheet(sheet.id)))
            .collect();
        (doc, keys)
    }

    /// Prints what the panels and the thumbnails cost. Run with:
    /// `cargo test -p curva-app timing -- --ignored --nocapture`
    #[test]
    #[ignore = "timing for the cloud lane"]
    fn times_the_panels_and_the_thumbnails_with_40_sheets_and_60_views() {
        let (doc, keys) = model();
        println!(
            "model: {} objects, {} views, {} sheets",
            doc.state().objects.len(),
            doc.views().len(),
            doc.layouts().len()
        );
        let runs: u32 = 20;

        let start = Instant::now();
        for _ in 0..runs {
            let _ = doc.view_rows_grouped(Grouping::Folder, "");
        }
        println!("views panel, rows per frame: {:?}", start.elapsed() / runs);

        let start = Instant::now();
        for _ in 0..runs {
            let _ = doc.layouts().to_vec();
        }
        println!(
            "layouts panel, sheet copy per frame: {:?}",
            start.elapsed() / runs
        );

        let start = Instant::now();
        for _ in 0..runs {
            for key in &keys {
                let _ = content(&doc, *key);
            }
        }
        println!(
            "thumbnails, check of all {} for changes: {:?}",
            keys.len(),
            start.elapsed() / runs
        );

        let mut pictures = 0;
        let start = Instant::now();
        draw_batch(
            keys.clone(),
            doc.state(),
            &doc.views_snapshot(),
            |_, picture| {
                pictures += usize::from(picture.is_some());
                true
            },
        );
        println!(
            "thumbnails after a model change, all {} drawn: {:?}, {pictures} pictures",
            keys.len(),
            start.elapsed()
        );

        let start = Instant::now();
        draw_batch(vec![keys[0]], doc.state(), &doc.views_snapshot(), |_, _| {
            true
        });
        println!("one view thumbnail: {:?}", start.elapsed());

        let start = Instant::now();
        draw_batch(
            vec![keys[60]],
            doc.state(),
            &doc.views_snapshot(),
            |_, _| true,
        );
        println!("one sheet thumbnail: {:?}", start.elapsed());
    }
}

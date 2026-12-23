//! Small pictures of the sheets for the Layouts panel (spec `layouts-and-views-panels.md` §3, thumbnails). Each is drawn
//! from the sheet's own page, one sheet at a time on a background thread, and drawn again only when the sheet or an
//! object it shows has changed. They are kept in memory, not in the file. Until a picture is ready the row shows the
//! sheet's outline at its real proportions, so the panel never waits for one.

use curva_document::Document;
use curva_document::layouts::Layout;
use curva_viewport::print::PrintColour;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// The picture's resolution, in dots per inch: small, for a row of the panel.
const THUMB_DPI: f64 = 20.0;
/// The picture's height in the panel, in points; its width follows the sheet's proportions.
const ROW_HEIGHT: f32 = 34.0;
/// Models with more sheets than this show no pictures unless the user turns them on.
const DEFAULT_LIMIT: usize = 50;

/// The pictures of the sheets, and the one being drawn.
#[derive(Default)]
pub(crate) struct Thumbnails {
    /// Whether pictures are shown; None until the user chooses, when they are shown for up to `DEFAULT_LIMIT` sheets.
    shown: Option<bool>,
    /// The fingerprint each sheet's picture was made from, whether or not it came out.
    made: HashMap<u64, u64>,
    /// The picture of each sheet that has one.
    textures: HashMap<u64, egui::TextureHandle>,
    /// The sheet being drawn in the background, if any.
    working: Option<Job>,
}

/// A sheet being drawn: which sheet, the fingerprint it is drawn for, and where its picture comes back.
struct Job {
    sheet: u64,
    print: u64,
    done: Receiver<Option<egui::ColorImage>>,
}

impl Thumbnails {
    /// Whether pictures are shown for `doc`.
    #[must_use]
    pub(crate) fn shows(&self, doc: &Document) -> bool {
        self.shown.unwrap_or(doc.layouts().len() <= DEFAULT_LIMIT)
    }

    /// Shows the pictures or hides them. Hiding stops the work: no new sheet is drawn, and the one in progress is
    /// let go.
    pub(crate) fn set_shown(&mut self, on: bool) {
        self.shown = Some(on);
        if !on {
            self.working = None;
        }
    }

    /// The sheets whose picture must be drawn again: none while hidden, else each sheet whose fingerprint has changed.
    #[must_use]
    pub(crate) fn wanted(&self, doc: &Document) -> Vec<(u64, u64)> {
        if !self.shows(doc) {
            return Vec::new();
        }
        doc.layouts()
            .iter()
            .filter_map(|layout| {
                let print = fingerprint(doc, layout.id);
                (self.made.get(&layout.id) != Some(&print)).then_some((layout.id, print))
            })
            .collect()
    }

    /// Collects a finished picture, and starts the next sheet that needs one. Keeps frames coming while one is drawn.
    pub(crate) fn update(&mut self, ctx: &egui::Context, doc: &Document) {
        if !self.shows(doc) {
            self.working = None;
            return;
        }
        if let Some(job) = self.working.take() {
            match job.done.try_recv() {
                Ok(image) => self.finish(ctx, job.sheet, job.print, image),
                Err(TryRecvError::Empty) => self.working = Some(job),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        if self.working.is_none() {
            if let Some((sheet, print)) = self.wanted(doc).into_iter().next() {
                self.start(doc, sheet, print);
            }
        }
        if self.working.is_some() {
            ctx.request_repaint();
        }
    }

    /// Keeps a finished picture, or none when the sheet could not be drawn.
    fn finish(
        &mut self,
        ctx: &egui::Context,
        sheet: u64,
        print: u64,
        image: Option<egui::ColorImage>,
    ) {
        self.made.insert(sheet, print);
        match image {
            Some(image) => {
                let name = format!("sheet {sheet}");
                let texture = ctx.load_texture(name, image, egui::TextureOptions::LINEAR);
                self.textures.insert(sheet, texture);
            }
            None => {
                self.textures.remove(&sheet);
            }
        }
    }

    /// Draws `sheet` on a background thread, from a copy of the model.
    fn start(&mut self, doc: &Document, sheet: u64, print: u64) {
        let copy = doc.read_copy();
        let (sender, done) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(draw(&copy, sheet));
        });
        self.working = Some(Job { sheet, print, done });
    }

    /// Paints the sheet's picture in the row, or its outline until the picture is ready. Paints nothing while pictures
    /// are hidden.
    pub(crate) fn paint(&self, ui: &mut egui::Ui, doc: &Document, layout: &Layout) {
        if !self.shows(doc) {
            return;
        }
        let [width, height] = layout.size;
        let ratio = if height > 0.0 { width / height } else { 1.0 };
        let size = egui::vec2((ROW_HEIGHT * ratio as f32).clamp(14.0, 60.0), ROW_HEIGHT);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        match self.textures.get(&layout.id) {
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

/// The sheet drawn as a picture of the panel's size: its own page, through the same drawing code as printing.
fn draw(doc: &Document, sheet: u64) -> Option<egui::ColorImage> {
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let drawing = curva_viewport::print::layout_drawing(doc, sheet, &fields, PrintColour::Display)?;
    let (width, height, rgb) = curva_viewport::print::page_rgb(&drawing.page, THUMB_DPI);
    Some(egui::ColorImage::from_rgb([width, height], &rgb))
}

/// What a sheet's picture shows: the sheet's own settings and text, the objects on it, the model when a detail shows it,
/// and the document's text fields. Each object is told apart by its place in memory, so an edit that replaces an object
/// changes the fingerprint and one that leaves it alone does not.
#[must_use]
pub(crate) fn fingerprint(doc: &Document, sheet: u64) -> u64 {
    let mut hasher = DefaultHasher::new();
    let layout = doc.layout(sheet);
    format!("{layout:?}").hash(&mut hasher);
    let shows_model = layout.is_some_and(|l| !l.details.is_empty());
    for object in &doc.state().objects {
        if object.space == Some(sheet) || (shows_model && object.space.is_none()) {
            (Arc::as_ptr(object) as usize, object.id).hash(&mut hasher);
        }
    }
    format!("{:?}", doc.state().document_text).hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::layouts::PAPER_SIZES;

    fn text() -> Annotation {
        Annotation::Text(Text {
            content: "Note".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: TextAlign::Left,
            style: 0,
        })
    }

    #[test]
    fn an_edit_on_one_sheet_remakes_only_that_one() {
        let mut doc = Document::default();
        let a = doc.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        let b = doc.add_layout("B".to_owned(), PAPER_SIZES[1], true);
        let mut thumbs = Thumbnails::default();
        for (sheet, print) in thumbs.wanted(&doc) {
            thumbs.made.insert(sheet, print);
        }
        assert!(thumbs.wanted(&doc).is_empty());
        doc.set_space(Some(a));
        doc.add_annotation(text());
        let remade: Vec<u64> = thumbs.wanted(&doc).into_iter().map(|(id, _)| id).collect();
        assert_eq!(remade, vec![a]);
        assert_ne!(a, b);
    }

    #[test]
    fn hiding_the_pictures_stops_new_work() {
        let mut doc = Document::default();
        doc.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        let mut thumbs = Thumbnails::default();
        assert_eq!(thumbs.wanted(&doc).len(), 1);
        thumbs.set_shown(false);
        assert!(thumbs.wanted(&doc).is_empty());
    }

    #[test]
    fn pictures_are_hidden_by_default_above_fifty_sheets() {
        let mut few = Document::default();
        let mut many = Document::default();
        for _ in 0..50 {
            few.add_layout("S".to_owned(), PAPER_SIZES[1], true);
        }
        for _ in 0..51 {
            many.add_layout("S".to_owned(), PAPER_SIZES[1], true);
        }
        let thumbs = Thumbnails::default();
        assert!(thumbs.shows(&few));
        assert!(!thumbs.shows(&many));
    }
}

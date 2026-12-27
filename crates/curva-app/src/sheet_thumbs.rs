//! Small pictures of the sheets for the Layouts panel (spec `layouts-and-views-panels.md` §3, thumbnails). Each is drawn
//! from the sheet's own page, one sheet at a time on a background thread, and drawn again only when what it shows has
//! changed. They are kept in memory, not in the file. Until a picture is ready the row shows the sheet's outline at its
//! real proportions, so the panel never waits for one. A picture is not started while the model is still moving.

use crate::ui_kit::STILL;
use curva_document::layouts::Layout;
use curva_document::{Document, Object};
use curva_viewport::print::PrintColour;
use eframe::egui;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

/// The picture's resolution, in dots per inch: small, for a row of the panel.
const THUMB_DPI: f64 = 20.0;
/// Models with more sheets than this show no pictures unless the user turns them on.
const DEFAULT_LIMIT: usize = 50;

/// The pictures of the sheets, and the one being drawn.
#[derive(Default)]
pub(crate) struct Thumbnails {
    /// Whether pictures are shown; None until the user chooses, when they are shown for up to `DEFAULT_LIMIT` sheets.
    shown: Option<bool>,
    /// The model's change signal at the last look, and when it last changed.
    seen: Option<(Signal, Instant)>,
    /// What each sheet's picture is now made from, as of the last change.
    current: HashMap<u64, Made>,
    /// What each sheet's picture was last made from, whether or not it came out.
    made: HashMap<u64, Made>,
    /// The sheets whose picture is out of date, in the model's order.
    stale: Vec<u64>,
    /// The picture of each sheet that has one.
    textures: HashMap<u64, egui::TextureHandle>,
    /// The sheet being drawn in the background, if any.
    working: Option<Job>,
    /// How many sheets' pictures have been worked out, so a still model can be seen to work out none.
    computed: usize,
    /// The model's copy shared by the sheets drawn from one revision, and that revision.
    copy: Option<(u64, Arc<Mutex<Document>>)>,
}

/// The model's revision, and the layers as a picture reads them. A layer change that is not an undo step is seen by
/// the layers part.
type Signal = (u64, u64);

/// What a sheet's picture shows, as a number for the settings and the objects themselves, shared by pointer: while a
/// picture holds an object's pointer, that object's place in memory cannot be reused.
#[derive(Clone)]
struct Made {
    settings: u64,
    objects: Vec<Arc<Object>>,
}

impl Made {
    /// Whether a picture made from `self` shows the same as one made from `other`.
    fn same(&self, other: &Made) -> bool {
        self.settings == other.settings
            && self.objects.len() == other.objects.len()
            && self
                .objects
                .iter()
                .zip(&other.objects)
                .all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

/// A sheet being drawn: which sheet, what it is drawn from, and where its picture comes back.
struct Job {
    sheet: u64,
    made: Made,
    done: Receiver<Option<egui::ColorImage>>,
}

impl Thumbnails {
    /// Whether pictures are shown for `doc`.
    #[must_use]
    pub(crate) fn shows(&self, doc: &Document) -> bool {
        self.shown.unwrap_or(doc.layouts().len() <= DEFAULT_LIMIT)
    }

    /// Shows the pictures or hides them. Hiding stops the work: nothing waits to be drawn, and the sheet in progress
    /// is let go.
    pub(crate) fn set_shown(&mut self, on: bool) {
        self.shown = Some(on);
        self.seen = None;
        if !on {
            self.working = None;
            self.stale.clear();
        }
    }

    /// Looks at the model. When its signal has moved, works out what each sheet's picture shows and which are out of
    /// date. A still model works nothing out.
    pub(crate) fn refresh(&mut self, doc: &Document, now: Instant) {
        // The revision is new for every change and every file, so it alone says whether the model is
        // the one the pictures were made from; the layers are added for the changes that are not undo steps.
        let signal: Signal = (doc.revision(), layers_signal(doc));
        if self.seen.map(|(seen, _)| seen) == Some(signal) {
            return;
        }
        self.seen = Some((signal, now));
        let shared = shared_settings(doc);
        self.current.clear();
        self.stale.clear();
        for layout in doc.layouts() {
            self.computed += 1;
            let made = made_for(doc, layout.id, shared);
            if !self.made.get(&layout.id).is_some_and(|m| m.same(&made)) {
                self.stale.push(layout.id);
            }
            self.current.insert(layout.id, made);
        }
        // A sheet that is gone takes its pictures with it, so none are kept for it.
        let live: std::collections::HashSet<u64> = doc.layouts().iter().map(|l| l.id).collect();
        self.made.retain(|sheet, _| live.contains(sheet));
        self.textures.retain(|sheet, _| live.contains(sheet));
    }

    /// Collects a finished picture, and starts the next out-of-date one once the model has been still. Keeps frames
    /// coming while work is pending.
    pub(crate) fn update(&mut self, ctx: &egui::Context, doc: &Document) {
        if !self.shows(doc) {
            self.working = None;
            return;
        }
        let now = Instant::now();
        self.refresh(doc, now);
        if let Some(job) = self.working.take() {
            match job.done.try_recv() {
                Ok(image) => self.finish(ctx, job.sheet, job.made, image),
                Err(TryRecvError::Empty) => self.working = Some(job),
                Err(TryRecvError::Disconnected) => {}
            }
        }
        let quiet = self.seen.is_some_and(|(_, since)| still(since, now));
        let pointer_down = ctx.input(|i| i.pointer.any_down());
        if self.working.is_none() && quiet && !pointer_down && !self.stale.is_empty() {
            let sheet = self.stale.remove(0);
            if let Some(made) = self.current.get(&sheet).cloned() {
                self.start(doc, sheet, made);
            }
        }
        if self.working.is_some() {
            ctx.request_repaint();
        } else if !self.stale.is_empty() {
            ctx.request_repaint_after(STILL);
        }
    }

    /// Keeps a finished picture, or none when the sheet could not be drawn.
    fn finish(
        &mut self,
        ctx: &egui::Context,
        sheet: u64,
        made: Made,
        image: Option<egui::ColorImage>,
    ) {
        self.made.insert(sheet, made);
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
    fn start(&mut self, doc: &Document, sheet: u64, made: Made) {
        // One copy of the model serves every sheet drawn from the same revision. A copy is locked while
        // its sheet is drawn, so the sheets are drawn one at a time as before.
        let revision = doc.revision();
        let kept = match &self.copy {
            Some((from, copy)) if *from == revision => Some(Arc::clone(copy)),
            _ => None,
        };
        let copy = match kept {
            Some(copy) => copy,
            None => {
                let copy = Arc::new(Mutex::new(doc.read_copy()));
                self.copy = Some((revision, Arc::clone(&copy)));
                copy
            }
        };
        let (sender, done) = mpsc::channel();
        std::thread::spawn(move || {
            let drawn = copy.lock().ok().and_then(|doc| draw(&doc, sheet));
            let _ = sender.send(drawn);
        });
        self.working = Some(Job { sheet, made, done });
    }

    /// Paints the sheet's picture in the row, or its outline until the picture is ready. Paints nothing while pictures
    /// are hidden.
    pub(crate) fn paint(&self, ui: &mut egui::Ui, doc: &Document, layout: &Layout) {
        if !self.shows(doc) {
            return;
        }
        let [width, height] = layout.size;
        let ratio = if height > 0.0 { width / height } else { 1.0 };
        let picture = self.textures.get(&layout.id).map(egui::TextureHandle::id);
        crate::ui_kit::sheet_picture(ui, ratio as f32, picture);
    }
}

/// Whether the model has stayed unchanged from `since` until `now` for long enough to start a picture.
#[must_use]
pub(crate) fn still(since: Instant, now: Instant) -> bool {
    now.duration_since(since) >= STILL
}

/// The sheet drawn as a picture of the panel's size: its own page, through the same drawing code as printing.
fn draw(doc: &Document, sheet: u64) -> Option<egui::ColorImage> {
    let fields = curva_document::fields::FieldContext::now(doc.path());
    let drawing = curva_viewport::print::layout_drawing(doc, sheet, &fields, PrintColour::Display)?;
    let (width, height, rgb) = curva_viewport::print::page_rgb(&drawing.page, THUMB_DPI);
    Some(egui::ColorImage::from_rgb([width, height], &rgb))
}

/// The layers as a picture reads them: visibility, lock, colour, print width and linetype. Hashed on each look, which is
/// cheap for the few layers a model has, so a layer change is seen even when it is not an undo step.
fn layers_signal(doc: &Document) -> u64 {
    let mut hasher = DefaultHasher::new();
    for layer in &doc.state().layers {
        layer.id.hash(&mut hasher);
        layer.visible.hash(&mut hasher);
        layer.locked.hash(&mut hasher);
        layer.colour.map(f32::to_bits).hash(&mut hasher);
        layer.print_width.map(f64::to_bits).hash(&mut hasher);
        format!("{:?}", layer.linetype).hash(&mut hasher);
    }
    hasher.finish()
}

/// The model's settings that every sheet's picture reads: its layers (visibility, colour and print width), its text and
/// dimension styles, its hatches, its blocks, its units and its document text. Hashed from their contents, so a change
/// to any of them changes it.
fn shared_settings(doc: &Document) -> u64 {
    let state = doc.state();
    let mut hasher = DefaultHasher::new();
    format!("{:?}", state.layers).hash(&mut hasher);
    format!("{:?}", state.annotation_styles).hash(&mut hasher);
    state.current_annotation_style.hash(&mut hasher);
    format!("{:?}", state.hatch_patterns).hash(&mut hasher);
    format!("{:?}", state.blocks).hash(&mut hasher);
    format!("{:?}", state.unit).hash(&mut hasher);
    format!("{:?}", state.length_display).hash(&mut hasher);
    format!("{:?}", state.document_text).hash(&mut hasher);
    hasher.finish()
}

/// What one sheet's picture shows: the sheet's own settings and text, the shared settings, and its objects, with the
/// model's own objects too when a detail shows the model.
fn made_for(doc: &Document, sheet: u64, shared: u64) -> Made {
    let layout = doc.layout(sheet);
    let mut hasher = DefaultHasher::new();
    shared.hash(&mut hasher);
    format!("{layout:?}").hash(&mut hasher);
    let shows_model = layout.is_some_and(|l| !l.details.is_empty());
    let objects = doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space == Some(sheet) || (shows_model && o.space.is_none()))
        .cloned()
        .collect();
    Made {
        settings: hasher.finish(),
        objects,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::layouts::PAPER_SIZES;
    use std::time::Duration;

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

    /// Records every sheet's current picture as made, as if each had been drawn.
    fn drawn(thumbs: &mut Thumbnails) {
        for (sheet, made) in thumbs.current.clone() {
            thumbs.made.insert(sheet, made);
        }
        // Each one drawn leaves the list of out-of-date pictures, as it does when its job starts.
        thumbs.stale.clear();
    }

    #[test]
    fn an_edit_on_one_sheet_remakes_only_that_one() {
        let mut doc = Document::default();
        let a = doc.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        let _b = doc.add_layout("B".to_owned(), PAPER_SIZES[1], true);
        let mut thumbs = Thumbnails::default();
        let now = Instant::now();
        thumbs.refresh(&doc, now);
        drawn(&mut thumbs);
        thumbs.refresh(&doc, now);
        assert!(thumbs.stale.is_empty());
        doc.set_space(Some(a));
        doc.add_annotation(text());
        thumbs.refresh(&doc, now);
        assert_eq!(thumbs.stale, vec![a]);
    }

    #[test]
    fn hiding_a_layer_remakes_the_sheets_that_show_it() {
        let mut doc = Document::default();
        doc.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        doc.add_layout("B".to_owned(), PAPER_SIZES[1], true);
        let mut thumbs = Thumbnails::default();
        let now = Instant::now();
        thumbs.refresh(&doc, now);
        drawn(&mut thumbs);
        // The current layer cannot be hidden, so the test hides another one.
        let layer = doc.add_layer("Hidden".to_owned());
        doc.set_layer_visible(layer, false);
        thumbs.refresh(&doc, now);
        assert_eq!(thumbs.stale.len(), 2);
    }

    #[test]
    fn a_still_model_works_nothing_out() {
        let mut doc = Document::default();
        doc.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        let mut thumbs = Thumbnails::default();
        let now = Instant::now();
        thumbs.refresh(&doc, now);
        let worked = thumbs.computed;
        assert_eq!(worked, 1);
        thumbs.refresh(&doc, now + Duration::from_secs(5));
        assert_eq!(thumbs.computed, worked);
    }

    #[test]
    fn hiding_the_pictures_stops_the_work() {
        let mut doc = Document::default();
        doc.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        let mut thumbs = Thumbnails::default();
        thumbs.refresh(&doc, Instant::now());
        assert_eq!(thumbs.stale.len(), 1);
        thumbs.set_shown(false);
        assert!(thumbs.stale.is_empty());
    }

    #[test]
    fn a_model_must_be_still_for_half_a_second() {
        let since = Instant::now();
        assert!(!still(since, since + Duration::from_millis(400)));
        assert!(still(since, since + Duration::from_millis(600)));
    }

    /// Two files opened in turn each have their own revision, so the pictures of the first are not
    /// kept for the second.
    #[test]
    fn pictures_of_one_file_are_not_kept_for_another() {
        let dir = std::env::temp_dir().join(format!("curva-thumbs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let (first_path, second_path) = (dir.join("first.curva"), dir.join("second.curva"));
        let mut first = Document::default();
        first.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        first.add_annotation(text());
        first.save(&first_path).expect("the first file saves");
        let mut second = Document::default();
        second.add_layout("A".to_owned(), PAPER_SIZES[1], true);
        second.add_annotation(text());
        second.save(&second_path).expect("the second file saves");
        let first = Document::open(&first_path).expect("the first file opens");
        let second = Document::open(&second_path).expect("the second file opens");
        let mut thumbs = Thumbnails::default();
        let now = Instant::now();
        thumbs.refresh(&first, now);
        drawn(&mut thumbs);
        assert!(!thumbs.made.is_empty());
        thumbs.refresh(&second, now);
        assert!(
            thumbs.made.is_empty(),
            "the first file's pictures were kept for the second"
        );
        assert_eq!(thumbs.stale.len(), 1, "the second file's sheet is drawn");
        let _ = std::fs::remove_dir_all(&dir);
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

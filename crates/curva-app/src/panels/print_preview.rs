//! The Print panel's page preview, built once on another thread and kept until the model or the
//! print choices change (#474): drawing a page of a large model takes long enough that building
//! it every frame slowed the whole app while the panel was open.

use curva_document::Document;
use curva_document::drawing::{Mark, Page};
use curva_document::fields::FieldContext;
use curva_viewport::print::{LayoutDrawing, PrintColour};
use eframe::egui;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What a preview was built from. Equal keys give the same page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreviewKey {
    /// The layout shown.
    layout: u64,
    /// The colours the page prints in.
    colour: PrintColour,
    /// The number of changes recorded for undo, which grows with every edit.
    changes: usize,
    /// Where each object is held: an edited object is a new one, so this changes with any edit,
    /// undo or redo, even one that leaves the count of changes as it was.
    objects: u64,
    /// The layouts, with their details, and the layers, which decide what prints and how; small
    /// enough to compare whole.
    layouts: Vec<curva_document::layouts::Layout>,
    layers: Vec<curva_document::Layer>,
}

impl PreviewKey {
    /// The key for `layout` of `doc` as it is now.
    pub(crate) fn of(doc: &Document, layout: u64, colour: PrintColour) -> Self {
        use std::hash::{Hash, Hasher};
        let state = doc.state();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for object in &state.objects {
            std::sync::Arc::as_ptr(object).hash(&mut hasher);
        }
        Self {
            layout,
            colour,
            changes: doc.undo_mark(),
            objects: hasher.finish(),
            layouts: state.layouts.clone(),
            layers: state.layers.clone(),
        }
    }
}

/// The preview held between frames.
#[derive(Default)]
pub(crate) struct Preview {
    /// The last page built and what it was built from.
    built: Option<(PreviewKey, Option<LayoutDrawing>)>,
    /// A page being built on another thread, and what it is built from.
    building: Option<(PreviewKey, Receiver<Option<LayoutDrawing>>)>,
}

impl Preview {
    /// The page for `key`, or the last one built while a newer one is on its way, and whether one
    /// is on its way. Starts building when nothing built or building matches `key`.
    pub(crate) fn page(
        &mut self,
        doc: &Document,
        key: &PreviewKey,
        fields: FieldContext,
    ) -> (Option<&Page>, bool) {
        self.collect();
        let fresh = self.built.as_ref().is_some_and(|(k, _)| k == key);
        let on_its_way = self.building.as_ref().is_some_and(|(k, _)| k == key);
        if !fresh && !on_its_way {
            self.start(doc, key.clone(), fields);
        }
        let page = self.drawing().map(|drawing| &drawing.page);
        (page, !fresh)
    }

    fn drawing(&self) -> Option<&LayoutDrawing> {
        self.built
            .as_ref()
            .and_then(|(_, drawing)| drawing.as_ref())
    }

    /// The materials with no hatch definition in the page shown.
    pub(crate) fn unhatched(&self) -> &[String] {
        self.drawing()
            .map_or(&[], |drawing| drawing.unhatched.as_slice())
    }

    /// Takes a finished page from the building thread.
    fn collect(&mut self) {
        let Some((_, receiver)) = &self.building else {
            return;
        };
        let page = match receiver.try_recv() {
            Ok(page) => page,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        if let Some((key, _)) = self.building.take() {
            self.built = Some((key, page));
        }
    }

    /// Builds the page for `key` on another thread, from a copy of the model; a page still being
    /// built for an older key is let go.
    fn start(&mut self, doc: &Document, key: PreviewKey, fields: FieldContext) {
        let mut copy = Document::default();
        copy.restore(doc.state().clone());
        let (layout, colour) = (key.layout, key.colour);
        let (send, receive) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let page = curva_viewport::print::layout_drawing(&copy, layout, &fields, colour);
            let _ = send.send(page);
        });
        self.building = Some((key, receive));
    }
}

/// The colour a mark prints in, as the screen shows it.
fn mark_colour(c: [f32; 3]) -> egui::Color32 {
    let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
    egui::Color32::from_rgb(r, g, b)
}

/// The screen point of a paper point `p` in millimetres, on `paper` drawn at `scale` per mm.
fn paper_point(paper: egui::Rect, scale: f64, p: [f64; 2]) -> egui::Pos2 {
    egui::pos2(
        paper.min.x + (p[0] * scale) as f32,
        paper.max.y - (p[1] * scale) as f32,
    )
}

/// Draws the visible marks of `marks` through `at`, with line widths scaled by `scale`.
fn draw_marks(
    painter: &egui::Painter,
    marks: &[Mark],
    at: &dyn Fn([f64; 2]) -> egui::Pos2,
    scale: f64,
) {
    for mark in &curva_document::drawing::with_strokes(marks) {
        match mark {
            Mark::Hatch { .. } => {}
            Mark::Line {
                points,
                closed,
                colour: c,
                width,
                ..
            } => {
                let stroke = egui::Stroke::new(((width * scale) as f32).max(0.6), mark_colour(*c));
                let mut shown: Vec<egui::Pos2> = points.iter().map(|p| at(*p)).collect();
                if *closed && let Some(first) = shown.first().copied() {
                    shown.push(first);
                }
                painter.add(egui::Shape::line(shown, stroke));
            }
            Mark::Fill {
                contours,
                colour: c,
                ..
            } => {
                for contour in contours {
                    let mut shown: Vec<egui::Pos2> = contour.iter().map(|p| at(*p)).collect();
                    if let Some(first) = shown.first().copied() {
                        shown.push(first);
                    }
                    painter.add(egui::Shape::line(
                        shown,
                        egui::Stroke::new(0.8, mark_colour(*c)),
                    ));
                }
            }
            // Invisible text: the outlines it sits over are already drawn.
            Mark::Text { .. } => {}
        }
    }
}

/// The preview's page drawn into `rect`, white paper with its marks; fills show as outlines.
pub(crate) fn paint_page(ui: &egui::Ui, page: &Page, rect: egui::Rect) {
    let painter = ui.painter_at(rect);
    let [width, height] = page.size;
    let scale = (rect.width() as f64 / width).min(rect.height() as f64 / height);
    let paper = egui::Rect::from_center_size(
        rect.center(),
        egui::vec2((width * scale) as f32, (height * scale) as f32),
    );
    painter.rect_filled(paper, 0.0, egui::Color32::WHITE);
    let at = |p: [f64; 2]| paper_point(paper, scale, p);
    draw_marks(&painter, &page.marks, &at, scale);
}

/// The colour of the margin and sheet lines on the preview's paper.
const GUIDE_LINE: egui::Color32 = egui::Color32::from_rgb(110, 110, 110);

/// The paper of `place` drawn into `rect`: the white paper, its margin as a thin line round the
/// printable area, the sheet's outline where it lands, and the page's marks on that sheet, as the
/// print job places them (see `placement`).
pub(crate) fn paint_placed(
    ui: &egui::Ui,
    page: &Page,
    rect: egui::Rect,
    place: &curva_viewport::print::Placement,
) {
    let painter = ui.painter_at(rect);
    let [width, height] = place.paper;
    let scale = (rect.width() as f64 / width).min(rect.height() as f64 / height);
    let paper = egui::Rect::from_center_size(
        rect.center(),
        egui::vec2((width * scale) as f32, (height * scale) as f32),
    );
    painter.rect_filled(paper, 0.0, egui::Color32::WHITE);
    let at = |p: [f64; 2]| paper_point(paper, scale, p);
    let [ox, oy] = place.printable_origin;
    let [pw, ph] = place.printable;
    let margin = egui::Rect::from_min_max(at([ox, oy + ph]), at([ox + pw, oy]));
    painter.rect_stroke(
        margin,
        0.0,
        egui::Stroke::new(0.5, GUIDE_LINE),
        egui::StrokeKind::Inside,
    );
    let [sx, sy] = place.sheet_origin;
    let [sw, sh] = place.sheet;
    let sheet = egui::Rect::from_min_max(at([sx, sy + sh]), at([sx + sw, sy]));
    painter.rect_stroke(
        sheet,
        0.0,
        egui::Stroke::new(0.5, GUIDE_LINE),
        egui::StrokeKind::Inside,
    );
    let k = sw / page.size[0].max(1e-9);
    let on_sheet = |p: [f64; 2]| at([sx + p[0] * k, sy + p[1] * k]);
    draw_marks(&painter, &page.marks, &on_sheet, scale * k);
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    fn model_with_a_layout() -> (Document, u64) {
        let mut doc = Document::default();
        let layout = doc.add_layout_sized(
            "Sheet".to_owned(),
            [297.0, 210.0],
            curva_document::layouts::PaperUnit::Millimetres,
        );
        let before = doc.state().clone();
        doc.add(Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        doc.record_change(before);
        (doc, layout)
    }

    fn wait_for(preview: &mut Preview, doc: &Document, key: &PreviewKey) {
        for _ in 0..2000 {
            if !preview.page(doc, key, FieldContext::default()).1 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the preview never finished");
    }

    #[test]
    fn the_preview_is_built_once_and_kept_while_nothing_changes() {
        let (doc, layout) = model_with_a_layout();
        let key = PreviewKey::of(&doc, layout, PrintColour::Display);
        let mut preview = Preview::default();
        wait_for(&mut preview, &doc, &key);
        assert!(preview.built.is_some());
        // Asked again with nothing changed: no new build starts.
        let (page, waiting) = preview.page(&doc, &key, FieldContext::default());
        assert!(page.is_some());
        assert!(!waiting);
        assert!(preview.building.is_none());
        assert_eq!(PreviewKey::of(&doc, layout, PrintColour::Display), key);
    }

    #[test]
    fn an_edit_or_a_print_choice_asks_for_a_new_preview() {
        let (mut doc, layout) = model_with_a_layout();
        let key = PreviewKey::of(&doc, layout, PrintColour::Display);
        assert_ne!(PreviewKey::of(&doc, layout, PrintColour::Black), key);
        let before = doc.state().clone();
        doc.add(Curve::line([0.0; 3], [0.0, 5.0, 0.0]).unwrap());
        doc.record_change(before);
        assert_ne!(PreviewKey::of(&doc, layout, PrintColour::Display), key);
        doc.undo();
        let undone = PreviewKey::of(&doc, layout, PrintColour::Display);
        doc.redo();
        assert_ne!(PreviewKey::of(&doc, layout, PrintColour::Display), undone);
    }
}

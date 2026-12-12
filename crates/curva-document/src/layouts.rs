//! Layouts: paper sheets beside the model, as in Rhino 8 (spec `layouts.md` §1). A layout has a
//! name and a paper size; objects drawn on it carry its id as their space.

use crate::{Document, Object};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

/// The unit a sheet is measured in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperUnit {
    /// Millimetres, for ISO sheets.
    Millimetres,
    /// Inches, for ANSI and Arch sheets.
    Inches,
}

impl PaperUnit {
    /// Its symbol.
    #[must_use]
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Inches => "in",
        }
    }
}

/// A paper sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Identifies it for as long as the document lasts; objects on it carry it as their space.
    pub id: u64,
    /// Its name, shown on its tab.
    pub name: String,
    /// The sheet's width and height in [`Self::unit`], as it lies (landscape is wider).
    pub size: [f64; 2],
    /// The unit the sheet is measured and drawn in.
    pub unit: PaperUnit,
    /// Its detail views; files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<Detail>,
    /// Rhino's layout user text, read by the `LayoutUserText` field; files leave out none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub user_text: std::collections::BTreeMap<String, String>,
    /// Its revision table's rows, oldest first (spec `layouts.md` §4); files leave out none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revisions: Vec<crate::sheet::Revision>,
}

impl PaperUnit {
    /// How many millimetres one of it is.
    #[must_use]
    pub fn millimetres(self) -> f64 {
        match self {
            Self::Millimetres => 1.0,
            Self::Inches => 25.4,
        }
    }
}

/// A detail view: a window on a layout that shows the model live (spec `layouts.md` §2). Its
/// frame is an ordinary rectangle on the sheet, so it moves, resizes, sits on a layer and is
/// picked like any curve; this holds what it shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Detail {
    /// The rectangle on the sheet that frames it.
    pub frame: u64,
    /// The standard view it looks from, by key: `Top`, `Front`, `Right` or `Perspective`.
    pub projection: String,
    /// The model point at the frame's centre.
    pub target: curva_kernel::Point,
    /// For a perspective detail, how much of the model it shows from its bottom to its top, at the
    /// target; a scaled detail's follows from its scale and its frame's height.
    pub distance: f64,
    /// Paper length per model length, both in millimetres (1:50 is 0.02); `None` for a
    /// perspective detail, which has no scale.
    pub scale: Option<f64>,
    /// How it draws the model, by display mode name (`Wireframe`, `Shaded`, `Ghosted`).
    pub display: String,
    /// Whether it cannot be panned or zoomed.
    pub locked: bool,
    /// Layers hidden in this detail only.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_layers: Vec<u64>,
    /// The way it looks, where that is not its standard view's: turned while worked in, or from a
    /// file (#873). Files saved before this was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<DetailLook>,
}

/// The way a detail looks, when not its standard view's. It is flat when the detail has a scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DetailLook {
    /// The direction looked along, of length 1.
    pub direction: Point,
    /// Up on the sheet, of length 1 and square to `direction`.
    pub up: Point,
    /// A perspective's lens length in millimetres, as Rhino gives it; `None` for the standard lens.
    pub lens: Option<f64>,
}

impl DetailLook {
    /// Looks along `direction` with `up` as near the top as it can be; `None` when they give no
    /// direction, or the same one.
    #[must_use]
    pub fn new(direction: Point, up: Point, lens: Option<f64>) -> Option<Self> {
        let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let unit = |v: Point| {
            let length = dot(v, v).sqrt();
            (length.is_finite() && length > 1e-9).then(|| v.map(|c| c / length))
        };
        let direction = unit(direction)?;
        let along = dot(up, direction);
        let up = unit(std::array::from_fn(|k| up[k] - direction[k] * along))?;
        Some(Self {
            direction,
            up,
            lens,
        })
    }
}

impl Detail {
    /// Whether it has no perspective, and so a scale.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.scale.is_some() || (self.look.is_none() && flat_view_axes(&self.projection).is_some())
    }

    /// The direction it looks along, and up on the sheet.
    #[must_use]
    pub fn line_of_sight(&self) -> (Point, Point) {
        if let Some(look) = self.look {
            return (look.direction, look.up);
        }
        flat_view_axes(&self.projection).unwrap_or_else(|| {
            // Where a new perspective view looks from.
            let ((sin, cos), (rise, level)) = ((-1f64).sin_cos(), 0.6f64.sin_cos());
            (
                [-level * cos, -level * sin, -rise],
                [-rise * cos, -rise * sin, level],
            )
        })
    }
}

/// The flat standard views a detail can show, by key, each with the way it looks and the
/// direction up on the sheet, as Rhino's are.
pub const FLAT_VIEWS: [(&str, Point, Point); 6] = [
    ("Top", [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]),
    ("Bottom", [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]),
    ("Front", [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ("Back", [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
    ("Right", [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ("Left", [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
];

/// The flat standard view looking along `looking` (any length), within a degree of it, as the
/// owner's files have elevations a few hundredths of a degree off square (#478); `None` for any
/// other way.
#[must_use]
pub fn flat_view_looking(looking: Point) -> Option<&'static str> {
    let length = looking.iter().map(|c| c * c).sum::<f64>().sqrt();
    if length < 1e-12 {
        return None;
    }
    let near = 1f64.to_radians().cos();
    FLAT_VIEWS
        .iter()
        .find(|(_, way, _)| (0..3).map(|k| way[k] * looking[k]).sum::<f64>() / length > near)
        .map(|(key, _, _)| *key)
}

/// The way a flat standard view looks and the direction up on the sheet, by its key.
#[must_use]
pub fn flat_view_axes(key: &str) -> Option<(Point, Point)> {
    FLAT_VIEWS
        .iter()
        .find(|(name, _, _)| *name == key)
        .map(|(_, way, up)| (*way, *up))
}

/// A typed detail scale as paper length per model length: `1:50`, `2:1`, `1/4" = 1'-0"` or
/// `1" = 20'` (spec `layouts.md` §2). Lengths with units are compared as lengths; plain numbers
/// as a ratio.
#[must_use]
pub fn parse_scale(text: &str) -> Option<f64> {
    let (paper, model) = text.split_once(':').or_else(|| text.split_once('='))?;
    let read = |part: &str| crate::units::parse_length(part, crate::Unit::Millimetres);
    let (paper, model) = (read(paper)?, read(model)?);
    (paper > 0.0 && model > 0.0).then(|| paper / model)
}

/// A scale as it is usually written: `1:50` below 1:1, `2:1` above.
#[must_use]
pub fn scale_text(scale: f64) -> String {
    let tidy = |v: f64| {
        let text = format!("{v:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    if scale <= 0.0 {
        String::new()
    } else if scale < 1.0 {
        format!("1:{}", tidy(1.0 / scale))
    } else {
        format!("{}:1", tidy(scale))
    }
}

impl Layout {
    /// The name of the standard size it is, either way round, if it is one.
    #[must_use]
    pub fn paper_name(&self) -> Option<&'static str> {
        PAPER_SIZES.iter().find_map(|paper| {
            let [w, h] = paper.size;
            let same = |a: f64, b: f64| (a - b).abs() < 0.01;
            (paper.unit == self.unit
                && ((same(w, self.size[0]) && same(h, self.size[1]))
                    || (same(h, self.size[0]) && same(w, self.size[1]))))
            .then_some(paper.name)
        })
    }
}

/// A standard sheet, portrait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaperSize {
    /// Its name, as printers know it.
    pub name: &'static str,
    /// Width and height, portrait, in [`Self::unit`].
    pub size: [f64; 2],
    /// Its unit.
    pub unit: PaperUnit,
}

const fn iso(name: &'static str, w: f64, h: f64) -> PaperSize {
    PaperSize {
        name,
        size: [w, h],
        unit: PaperUnit::Millimetres,
    }
}

const fn inch(name: &'static str, w: f64, h: f64) -> PaperSize {
    PaperSize {
        name,
        size: [w, h],
        unit: PaperUnit::Inches,
    }
}

/// The standard sheets: ISO A0 to A4, ANSI A to E and Arch A to E (spec `layouts.md` §1).
pub const PAPER_SIZES: [PaperSize; 15] = [
    iso("A4", 210.0, 297.0),
    iso("A3", 297.0, 420.0),
    iso("A2", 420.0, 594.0),
    iso("A1", 594.0, 841.0),
    iso("A0", 841.0, 1189.0),
    inch("ANSI A", 8.5, 11.0),
    inch("ANSI B", 11.0, 17.0),
    inch("ANSI C", 17.0, 22.0),
    inch("ANSI D", 22.0, 34.0),
    inch("ANSI E", 34.0, 44.0),
    inch("Arch A", 9.0, 12.0),
    inch("Arch B", 12.0, 18.0),
    inch("Arch C", 18.0, 24.0),
    inch("Arch D", 24.0, 36.0),
    inch("Arch E", 36.0, 48.0),
];

/// The standard sheet named `name`, ignoring case.
#[must_use]
pub fn paper_size(name: &str) -> Option<PaperSize> {
    PAPER_SIZES
        .iter()
        .copied()
        .find(|paper| paper.name.eq_ignore_ascii_case(name))
}

impl Document {
    /// The layouts, in their order.
    #[must_use]
    pub fn layouts(&self) -> &[Layout] {
        &self.state.layouts
    }

    /// The layout with this id.
    #[must_use]
    pub fn layout(&self, id: u64) -> Option<&Layout> {
        self.state.layouts.iter().find(|layout| layout.id == id)
    }

    /// Adds a layout of `paper`, landscape or portrait, at the end; returns its id.
    pub fn add_layout(&mut self, name: String, paper: PaperSize, landscape: bool) -> u64 {
        let [w, h] = paper.size;
        let size = if landscape {
            [h.max(w), h.min(w)]
        } else {
            [w.min(h), w.max(h)]
        };
        self.add_layout_sized(name, size, paper.unit)
    }

    /// Adds a layout of any size; returns its id.
    pub fn add_layout_sized(&mut self, name: String, size: [f64; 2], unit: PaperUnit) -> u64 {
        let id = self.state.next_layout;
        self.state.next_layout += 1;
        self.state.layouts.push(Layout {
            id,
            name,
            size,
            unit,
            details: Vec::new(),
            user_text: std::collections::BTreeMap::new(),
            revisions: Vec::new(),
        });
        // Beside the sheet being worked on.
        let open = self.space.and_then(|open| self.layout(open));
        if let Some(folder) = open.and_then(Layout::folder).map(str::to_owned) {
            self.place_layout(id, Some(&folder), None);
        }
        id
    }

    /// Copies a layout and everything on it, after it, named `name`; returns the copy's id.
    pub fn copy_layout(&mut self, id: u64, name: String) -> Option<u64> {
        let index = self.state.layouts.iter().position(|l| l.id == id)?;
        let copy = self.state.next_layout;
        self.state.next_layout += 1;
        let mut layout = self.state.layouts[index].clone();
        layout.id = copy;
        layout.name = name;
        // No two sheets have the same number.
        layout.user_text.remove(crate::layout_folders::NUMBER);
        self.state.layouts.insert(index + 1, layout);
        let on_it: Vec<Object> = self
            .state
            .objects
            .iter()
            .filter(|o| o.space == Some(id))
            .map(|o| Object::clone(o))
            .collect();
        let mut renamed = std::collections::BTreeMap::new();
        for mut object in on_it {
            renamed.insert(object.id, self.state.next_id);
            object.id = self.state.next_id;
            self.state.next_id += 1;
            object.space = Some(copy);
            self.state.objects.push(std::sync::Arc::new(object));
        }
        // The copy's details follow the copies of their frames.
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == copy) {
            layout
                .details
                .retain_mut(|detail| match renamed.get(&detail.frame) {
                    Some(frame) => {
                        detail.frame = *frame;
                        true
                    }
                    None => false,
                });
        }
        Some(copy)
    }

    /// Renames a layout.
    pub fn rename_layout(&mut self, id: u64, name: String) {
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == id) {
            layout.name = name;
        }
    }

    /// Changes a layout's sheet.
    pub fn resize_layout(&mut self, id: u64, size: [f64; 2], unit: PaperUnit) {
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == id) {
            layout.size = size;
            layout.unit = unit;
        }
    }

    /// Moves a layout to `to` in the order.
    pub fn move_layout(&mut self, id: u64, to: usize) {
        if let Some(from) = self.state.layouts.iter().position(|l| l.id == id) {
            let layout = self.state.layouts.remove(from);
            let to = to.min(self.state.layouts.len());
            self.state.layouts.insert(to, layout);
        }
    }

    /// Deletes a layout and everything on it. If it was being worked on, the model is again.
    pub fn delete_layout(&mut self, id: u64) {
        self.state.layouts.retain(|l| l.id != id);
        self.state.objects.retain(|o| o.space != Some(id));
        if self.space == Some(id) {
            self.space = None;
        }
        self.drop_missing_selection();
    }

    /// The details on a layout whose frames are still there, with the frame's corners on the
    /// sheet (lowest, highest).
    #[must_use]
    pub fn details_on(&self, layout: u64) -> Vec<(Detail, [[f64; 2]; 2])> {
        let Some(layout) = self.layout(layout) else {
            return Vec::new();
        };
        layout
            .details
            .iter()
            .filter_map(|detail| {
                let frame = self.state.objects.iter().find(|o| o.id == detail.frame)?;
                let points = frame.curve()?.sample().ok()?;
                let first = *points.first()?;
                let (low, high) = points.iter().fold((first, first), |(lo, hi), p| {
                    (
                        std::array::from_fn(|k| lo[k].min(p[k])),
                        std::array::from_fn(|k| hi[k].max(p[k])),
                    )
                });
                Some((detail.clone(), [[low[0], low[1]], [high[0], high[1]]]))
            })
            .collect()
    }

    /// The detail framed by object `frame`, and the layout it is on.
    #[must_use]
    pub fn detail_of(&self, frame: u64) -> Option<(u64, &Detail)> {
        self.state.layouts.iter().find_map(|layout| {
            layout
                .details
                .iter()
                .find(|d| d.frame == frame)
                .map(|d| (layout.id, d))
        })
    }

    /// Adds a detail on `layout`, framed by the rectangle `frame` already on its sheet.
    pub fn add_detail(&mut self, layout: u64, detail: Detail) {
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == layout) {
            layout.details.push(detail);
        }
    }

    /// Changes the detail framed by `frame`.
    pub fn change_detail(&mut self, frame: u64, change: impl FnOnce(&mut Detail)) {
        for layout in &mut self.state.layouts {
            if let Some(detail) = layout.details.iter_mut().find(|d| d.frame == frame) {
                change(detail);
                return;
            }
        }
    }

    /// Where new objects go and what can be picked: `None` for the model, or a layout's id.
    #[must_use]
    pub fn space(&self) -> Option<u64> {
        self.space
    }

    /// Works on the model, or on a layout's sheet. Not saved, and not part of undo.
    pub fn set_space(&mut self, space: Option<u64>) {
        let space = space.filter(|id| self.layout(*id).is_some());
        if space != self.space {
            self.space = space;
            self.select(&[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    #[test]
    fn scales_are_read_in_every_usual_form() {
        let close = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-12);
        assert!(close(parse_scale("1:50"), 0.02));
        assert!(close(parse_scale("2:1"), 2.0));
        assert!(close(parse_scale("1/4\" = 1'-0\""), 0.25 / 12.0));
        assert!(close(parse_scale("1\" = 20'"), 1.0 / 240.0));
        assert_eq!(parse_scale("50"), None);
        assert_eq!(parse_scale("0:5"), None);
        assert_eq!(scale_text(0.02), "1:50");
        assert_eq!(scale_text(2.0), "2:1");
        assert_eq!(scale_text(1.0 / 240.0), "1:240");
    }

    #[test]
    fn a_copied_layout_keeps_its_details_on_the_copied_frames() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [10.0, 10.0, 0.0],
                    [100.0, 10.0, 0.0],
                    [100.0, 80.0, 0.0],
                    [10.0, 80.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Top".to_owned(),
                target: [0.0; 3],
                distance: 100.0,
                scale: Some(0.02),
                display: "Wireframe".to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        assert_eq!(doc.details_on(sheet).len(), 1);
        assert_eq!(doc.details_on(sheet)[0].1, [[10.0, 10.0], [100.0, 80.0]]);
        let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
        let copied = doc.details_on(copy);
        assert_eq!(copied.len(), 1);
        assert_ne!(copied[0].0.frame, frame);
        // A detail whose frame is deleted is gone.
        doc.remove(&[frame]);
        assert!(doc.details_on(sheet).is_empty());
    }

    fn line() -> Curve {
        Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap()
    }

    #[test]
    fn a_layout_is_a_sheet_of_a_standard_size_either_way_round() {
        let mut doc = Document::default();
        let a3 = paper_size("a3").unwrap();
        let id = doc.add_layout("Plans".to_owned(), a3, true);
        let layout = doc.layout(id).unwrap();
        assert_eq!(layout.size, [420.0, 297.0]);
        assert_eq!(layout.paper_name(), Some("A3"));
        let tall = doc.add_layout("Detail".to_owned(), paper_size("ANSI B").unwrap(), false);
        assert_eq!(doc.layout(tall).unwrap().size, [11.0, 17.0]);
        assert_eq!(doc.layout(tall).unwrap().unit, PaperUnit::Inches);
    }

    #[test]
    fn objects_go_into_the_space_being_worked_on_and_only_those_can_be_picked() {
        let mut doc = Document::default();
        let model = doc.add(line());
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A4").unwrap(), false);
        doc.set_space(Some(sheet));
        let on_paper = doc.add(line());
        assert_eq!(doc.state().objects[1].space, Some(sheet));
        assert_eq!(doc.selectable(), vec![on_paper]);
        doc.set_space(None);
        assert_eq!(doc.selectable(), vec![model]);
    }

    #[test]
    fn copying_a_layout_copies_what_is_on_it_and_deleting_removes_it() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A4").unwrap(), false);
        doc.set_space(Some(sheet));
        doc.add(line());
        doc.set_space(None);
        let copy = doc.copy_layout(sheet, "Sheet copy".to_owned()).unwrap();
        assert_eq!(doc.layouts().len(), 2);
        assert_eq!(doc.layouts()[1].id, copy);
        let count = |doc: &Document, id| {
            doc.state()
                .objects
                .iter()
                .filter(|o| o.space == Some(id))
                .count()
        };
        assert_eq!((count(&doc, sheet), count(&doc, copy)), (1, 1));
        doc.move_layout(copy, 0);
        assert_eq!(doc.layouts()[0].id, copy);
        doc.delete_layout(sheet);
        assert_eq!(doc.layouts().len(), 1);
        assert_eq!(count(&doc, sheet), 0);
    }

    #[test]
    fn a_layout_is_renamed_resized_and_moved_and_other_ids_change_nothing() {
        let mut doc = Document::default();
        let a = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        let b = doc.add_layout("B".to_owned(), paper_size("A4").unwrap(), false);
        let c = doc.add_layout("C".to_owned(), paper_size("ANSI B").unwrap(), false);
        doc.rename_layout(b, "Second".to_owned());
        doc.resize_layout(b, [297.0, 210.0], PaperUnit::Millimetres);
        assert_eq!(doc.layout(b).unwrap().name, "Second");
        assert_eq!(doc.layout(b).unwrap().size, [297.0, 210.0]);
        assert_eq!(doc.layout(b).unwrap().unit, PaperUnit::Millimetres);
        doc.move_layout(c, 0);
        // A place past the end of the order is the end of it.
        doc.move_layout(a, 99);
        let order: Vec<u64> = doc.layouts().iter().map(|l| l.id).collect();
        assert_eq!(order, vec![c, b, a]);
        // An id that is no layout changes nothing.
        doc.rename_layout(999, "Other".to_owned());
        doc.resize_layout(999, [1.0, 1.0], PaperUnit::Inches);
        doc.move_layout(999, 0);
        let names: Vec<&str> = doc.layouts().iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["C", "Second", "A"]);
        assert_eq!(doc.layout(c).unwrap().size, [11.0, 17.0]);
    }

    #[test]
    fn deleting_the_sheet_being_worked_on_returns_to_the_model() {
        let mut doc = Document::default();
        let model = doc.add(line());
        let first = doc.add_layout("First".to_owned(), paper_size("A4").unwrap(), true);
        let second = doc.add_layout("Second".to_owned(), paper_size("A4").unwrap(), true);
        doc.set_space(Some(second));
        doc.add(line());
        // Deleting another sheet leaves the one being worked on.
        doc.delete_layout(first);
        assert_eq!(doc.space(), Some(second));
        doc.delete_layout(second);
        assert_eq!(doc.space(), None);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        assert_eq!(ids, vec![model]);
    }

    #[test]
    fn a_detail_is_found_by_its_frame_and_changed_in_place() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        let frame = doc.add(line());
        let other = doc.add(line());
        let detail = |frame: u64| Detail {
            frame,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        };
        doc.add_detail(sheet, detail(frame));
        doc.add_detail(sheet, detail(other));
        let (on, found) = doc.detail_of(frame).unwrap();
        assert_eq!((on, found.frame), (sheet, frame));
        assert!(doc.detail_of(999).is_none());
        doc.change_detail(frame, |d| {
            d.scale = Some(0.05);
            d.locked = true;
        });
        let changed = doc.detail_of(frame).unwrap().1;
        assert_eq!((changed.scale, changed.locked), (Some(0.05), true));
        let untouched = doc.detail_of(other).unwrap().1;
        assert_eq!((untouched.scale, untouched.locked), (Some(0.02), false));
    }

    #[test]
    fn a_way_of_looking_is_a_unit_direction_with_its_up_square_to_it() {
        assert!(DetailLook::new([0.0; 3], [0.0, 0.0, 1.0], None).is_none());
        assert!(DetailLook::new([0.0, 2.0, 0.0], [0.0, 2.0, 0.0], None).is_none());
        assert!(DetailLook::new([f64::NAN, 0.0, 0.0], [0.0, 0.0, 1.0], None).is_none());
        let look = DetailLook::new([0.0, 5.0, 0.0], [1.0, 1.0, 0.0], Some(35.0)).unwrap();
        assert_eq!(look.direction, [0.0, 1.0, 0.0]);
        assert_eq!(look.up, [1.0, 0.0, 0.0]);
        assert_eq!(look.lens, Some(35.0));
    }

    #[test]
    fn a_detail_looks_as_its_flat_view_or_its_own_way() {
        let detail = |projection: &str, look: Option<DetailLook>| Detail {
            frame: 0,
            projection: projection.to_owned(),
            target: [0.0; 3],
            distance: 1.0,
            scale: None,
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look,
        };
        assert_eq!(
            detail("Top", None).line_of_sight(),
            ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0])
        );
        let look = DetailLook::new([0.0, 5.0, 0.0], [1.0, 1.0, 0.0], None).unwrap();
        assert_eq!(
            detail("Perspective", Some(look)).line_of_sight(),
            (look.direction, look.up)
        );
    }

    #[test]
    fn a_new_perspective_looks_down_with_its_up_square_to_it() {
        let detail = Detail {
            frame: 0,
            projection: "Perspective".to_owned(),
            target: [0.0; 3],
            distance: 1.0,
            scale: None,
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        };
        let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let (direction, up) = detail.line_of_sight();
        assert!((dot(direction, direction) - 1.0).abs() < 1e-12);
        assert!((dot(up, up) - 1.0).abs() < 1e-12);
        assert!(dot(direction, up).abs() < 1e-12);
        assert!(direction[2] < 0.0);
    }

    #[test]
    fn a_paper_unit_has_a_symbol_and_a_size_in_millimetres() {
        assert_eq!(PaperUnit::Millimetres.symbol(), "mm");
        assert_eq!(PaperUnit::Inches.symbol(), "in");
        assert_eq!(PaperUnit::Millimetres.millimetres(), 1.0);
        assert_eq!(PaperUnit::Inches.millimetres(), 25.4);
    }

    #[test]
    fn a_copied_sheet_has_no_number_until_it_is_given_one() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A4").unwrap(), true);
        assert!(doc.set_layout_text(sheet, crate::layout_folders::NUMBER, "A-101"));
        let copy = doc.copy_layout(sheet, "Copy".to_owned()).unwrap();
        let number = |id: u64| {
            doc.layout(id)
                .unwrap()
                .user_text
                .get(crate::layout_folders::NUMBER)
                .cloned()
        };
        assert_eq!(number(sheet), Some("A-101".to_owned()));
        assert_eq!(number(copy), None);
    }
}

#[cfg(test)]
mod flat_view_tests {
    use super::*;

    #[test]
    fn a_detail_is_flat_by_its_scale_once_it_looks_its_own_way() {
        let detail = |projection: &str, scale: Option<f64>, look: Option<DetailLook>| Detail {
            frame: 0,
            projection: projection.to_owned(),
            target: [0.0; 3],
            distance: 1.0,
            scale,
            display: "Shaded".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look,
        };
        let look = DetailLook::new([1.0, 1.0, -1.0], [0.0, 0.0, 1.0], Some(35.0));
        assert!(detail("Top", None, None).is_flat());
        assert!(detail("Perspective", Some(0.01), look).is_flat());
        assert!(!detail("Top", None, look).is_flat());
        assert!(!detail("Perspective", None, None).is_flat());
        assert!(!detail("TwoPoint", None, None).is_flat());
    }

    #[test]
    fn a_way_of_looking_finds_its_flat_view_within_a_degree() {
        // From the owner's files (#478): a Back elevation, a Left one, and one a hair off square.
        assert_eq!(flat_view_looking([0.0, -1.0, 0.0]), Some("Back"));
        assert_eq!(flat_view_looking([2.0, 0.0, 0.0]), Some("Left"));
        assert_eq!(flat_view_looking([-0.0003, 1.0, 0.0]), Some("Front"));
        assert_eq!(flat_view_looking([0.0, 0.0, 1.0]), Some("Bottom"));
        assert_eq!(flat_view_looking([1.0, 1.0, -1.0]), None);
        for (key, way, up) in FLAT_VIEWS {
            assert_eq!(flat_view_axes(key), Some((way, up)));
            assert_eq!(flat_view_looking(way), Some(key));
        }
    }
}

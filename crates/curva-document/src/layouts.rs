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

/// ISO 5457's margins in millimetres, top, right, bottom and left: a 20 mm filing margin on the left, 10 mm elsewhere.
pub const ISO_MARGINS_MM: [f64; 4] = [10.0, 10.0, 10.0, 20.0];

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
    /// The crop of the view it was made from, in millimetres in its view plane: the part of the model
    /// the detail shows. Copied when the detail is made from a view; a linked detail calls
    /// [`Detail::take_view`] again when its view changes (the links are on the layouts branches). `None`
    /// shows the whole frame, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crop: Option<crate::views::ViewCrop>,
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

impl Detail {
    /// Takes a saved view's camera and crop into the detail: its target and distance, its look from its
    /// axes and lens, and its crop. The detail keeps its own frame, scale, display and layers.
    pub fn take_view(&mut self, view: &crate::SavedView) {
        self.target = view.target;
        self.distance = view.distance;
        self.look = view
            .axes
            .and_then(|[direction, _, up]| DetailLook::new(direction, up, view.lens));
        self.crop = view.crop;
    }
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

/// A scale typed into a field: what `parse_scale` reads, or a bare number as a ratio to one (`75` is 1:75).
#[must_use]
pub fn parse_typed_scale(text: &str) -> Option<f64> {
    parse_scale(text).or_else(|| {
        text.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| *n > 0.0)
            .map(|n| 1.0 / n)
    })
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
    /// The margins of sheet `id` in its units, top, right, bottom and left: its own, else the standard ones for its
    /// unit (ISO's in millimetres, and half an inch on an inch sheet, as ANSI's border has).
    #[must_use]
    pub fn sheet_margins(&self, id: u64) -> [f64; 4] {
        if let Some(own) = self.state.sheet_margins.get(&id) {
            return *own;
        }
        match self.layout(id).map(|l| l.unit) {
            Some(PaperUnit::Inches) => [0.5; 4],
            _ => ISO_MARGINS_MM,
        }
    }

    /// Sets the margins of sheet `id`, in its units. False if there is no such sheet, or a margin is negative or not a
    /// number.
    pub fn set_sheet_margins(&mut self, id: u64, margins: [f64; 4]) -> bool {
        if self.layout(id).is_none() || margins.iter().any(|m| !m.is_finite() || *m < 0.0) {
            return false;
        }
        self.state.sheet_margins.insert(id, margins);
        true
    }

    /// The office's own title block that new sheets get, by block name; None for the built-in one.
    #[must_use]
    pub fn default_title_block(&self) -> Option<&str> {
        self.state.default_title_block.as_deref()
    }

    /// Sets the office's title block for new sheets, or None for the built-in one.
    pub fn set_default_title_block(&mut self, name: Option<String>) {
        self.state.default_title_block = name;
    }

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

    /// Why `name` cannot name the layout `id`: empty, or another sheet's. `None` when it can. A
    /// sheet that never had a name, shown by its place as "Layout 2", may go on without.
    #[must_use]
    pub fn layout_name_problem(&self, id: u64, name: &str) -> Option<NameProblem> {
        let name = name.trim();
        if name.is_empty() {
            let named = self.layout(id).is_some_and(|l| !l.name.trim().is_empty());
            return named.then_some(NameProblem::Empty);
        }
        self.state
            .layouts
            .iter()
            .any(|layout| layout.id != id && layout.name.trim() == name)
            .then_some(NameProblem::Used)
    }

    /// The index of the sheet a layout would swap with on a move up or down: the nearest sheet in
    /// the same folder, so a folder keeps its sheets together.
    fn layout_neighbour(&self, id: u64, down: bool) -> Option<usize> {
        let layouts = &self.state.layouts;
        let from = layouts.iter().position(|layout| layout.id == id)?;
        let folder = layouts[from].folder();
        let siblings: Vec<usize> = (0..layouts.len())
            .filter(|&index| layouts[index].folder() == folder)
            .collect();
        let at = siblings.iter().position(|&index| index == from)?;
        if down {
            siblings.get(at + 1).copied()
        } else {
            at.checked_sub(1).map(|before| siblings[before])
        }
    }

    /// Whether a layout has a sheet to swap with on a move up or down.
    #[must_use]
    pub fn can_move_layout(&self, id: u64, down: bool) -> bool {
        self.layout_neighbour(id, down).is_some()
    }

    /// Moves a layout one place up or down among the sheets of its folder. The order is the one
    /// the Layouts panel lists and a print of all sheets follows. False when there is nothing to
    /// swap with.
    pub fn step_layout(&mut self, id: u64, down: bool) -> bool {
        let Some(from) = self.state.layouts.iter().position(|layout| layout.id == id) else {
            return false;
        };
        let Some(to) = self.layout_neighbour(id, down) else {
            return false;
        };
        self.state.layouts.swap(from, to);
        true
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
        // The copy takes the next number, so no two sheets have the same one.
        let number = self.next_sheet_number();
        layout.user_text.remove(crate::layout_folders::NUMBER);
        if !number.is_empty() {
            layout
                .user_text
                .insert(crate::layout_folders::NUMBER.to_owned(), number);
        }
        if let Some(own) = self.state.sheet_margins.get(&id).copied() {
            self.state.sheet_margins.insert(copy, own);
        }
        self.state.layouts.insert(index + 1, layout);
        // A copy starts without its revision clouds: it has not been revised yet.
        let on_it: Vec<Object> = self
            .state
            .objects
            .iter()
            .filter(|o| o.space == Some(id))
            .filter(|o| {
                !o.group
                    .is_some_and(|g| self.state.revision_clouds.contains_key(&g))
            })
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
        self.copy_detail_links(&renamed);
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

    /// Renames a layout to `name`, trimmed. False, and the name kept, when the name is blank or the
    /// layout is not there.
    pub fn rename_layout(&mut self, id: u64, name: String) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        match self.state.layouts.iter_mut().find(|l| l.id == id) {
            Some(layout) => {
                layout.name = name.to_owned();
                true
            }
            None => false,
        }
    }

    /// Whether another sheet already has the number this sheet has.
    #[must_use]
    pub fn number_taken(&self, id: u64) -> bool {
        let Some(number) = self.layout(id).and_then(|l| l.number()) else {
            return false;
        };
        self.state
            .layouts
            .iter()
            .any(|other| other.id != id && other.number() == Some(number))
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
    /// A copy of layout `id` as `copy_layout` makes it, with its title block and annotation, but none of its
    /// details: the copy's frames are removed, so its details are placed anew. Used for new sheets from a
    /// template; a plain copy of a sheet keeps its details (`copy_layout`).
    pub fn duplicate_layout(&mut self, id: u64, name: String) -> Option<u64> {
        let copy = self.copy_layout(id, name)?;
        let frames: Vec<u64> = self
            .state
            .layouts
            .iter()
            .find(|l| l.id == copy)?
            .details
            .iter()
            .map(|d| d.frame)
            .collect();
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == copy) {
            layout.details.clear();
        }
        self.forget_detail_links(&frames);
        self.remove(&frames);
        Some(copy)
    }

    /// Deletes a layout and everything on it. If it was being worked on, the model is again.
    pub fn delete_layout(&mut self, id: u64) {
        // The views stay in the Views panel; the details that showed them go with the sheet, and so
        // do their links, so the views no longer count as placed there.
        let frames: Vec<u64> = self
            .state
            .layouts
            .iter()
            .find(|l| l.id == id)
            .map(|l| l.details.iter().map(|d| d.frame).collect())
            .unwrap_or_default();
        self.forget_detail_links(&frames);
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
            .filter_map(|detail| Some((detail.clone(), self.frame_extent(detail.frame)?)))
            .collect()
    }

    /// The details of `layout` that cannot be drawn: their frame is gone, or has no width or no height.
    /// They are left out of the print, and the rest of the sheet prints.
    #[must_use]
    pub fn details_left_out(&self, layout: u64) -> usize {
        let Some(layout) = self.layout(layout) else {
            return 0;
        };
        layout
            .details
            .iter()
            .filter(|detail| match self.frame_extent(detail.frame) {
                None => true,
                Some([[x0, y0], [x1, y1]]) => x1 <= x0 || y1 <= y0,
            })
            .count()
    }

    /// The low and high corners of a frame object's outline, or `None` when the object is gone or has
    /// no outline.
    fn frame_extent(&self, frame: u64) -> Option<[[f64; 2]; 2]> {
        let frame = self.state.object(frame)?;
        let points = frame.curve()?.sample().ok()?;
        let first = *points.first()?;
        let (low, high) = points.iter().fold((first, first), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        });
        Some([[low[0], low[1]], [high[0], high[1]]])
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
    /// Changes the detail framed by `frame`. A locked detail keeps its view (projection, target,
    /// distance, scale and look), so a change to any of them is refused whole and this returns
    /// false; its display style and lock still change. False too when no detail has the frame.
    pub fn change_detail(&mut self, frame: u64, change: impl FnOnce(&mut Detail)) -> bool {
        for layout in &mut self.state.layouts {
            if let Some(detail) = layout.details.iter_mut().find(|d| d.frame == frame) {
                let mut next = detail.clone();
                change(&mut next);
                let same_view = next.projection == detail.projection
                    && next.target == detail.target
                    && next.distance == detail.distance
                    && next.scale == detail.scale
                    && next.look == detail.look;
                if detail.locked && !same_view {
                    return false;
                }
                *detail = next;
                return true;
            }
        }
        false
    }

    /// Sets the size of the detail framed by `frame` on the sheet to `width` by `height`, keeping its low corner. Its
    /// scale stays, so the model it shows grows or shrinks with the frame. False when `frame` frames no detail, or the
    /// size is not positive.
    pub fn resize_detail(&mut self, frame: u64, width: f64, height: f64) -> bool {
        if !(width > 0.0 && height > 0.0) {
            return false;
        }
        let Some((layout, detail)) = self.detail_of(frame) else {
            return false;
        };
        // A locked detail keeps its size.
        if detail.locked {
            return false;
        }
        let Some((_, [low, _])) = self
            .details_on(layout)
            .into_iter()
            .find(|(detail, _)| detail.frame == frame)
        else {
            return false;
        };
        let high = [low[0] + width, low[1] + height];
        let corners = vec![
            [low[0], low[1], 0.0],
            [high[0], low[1], 0.0],
            [high[0], high[1], 0.0],
            [low[0], high[1], 0.0],
        ];
        let Ok(rectangle) = curva_kernel::Curve::polyline(corners, true) else {
            return false;
        };
        self.replace(frame, rectangle);
        true
    }

    /// Gives the copy `to` of the detail frame `from` a detail of its own, on the sheet that `to` is on: the same view,
    /// scale, lock and hidden layers. False when `from` frames no detail or is gone, or `to` is not on a sheet.
    pub fn carry_detail(&mut self, from: u64, to: u64) -> bool {
        if self.state.object(from).is_none() {
            return false;
        }
        let Some((_, detail)) = self.detail_of(from) else {
            return false;
        };
        let mut copy = detail.clone();
        let Some(sheet) = self.state.object(to).and_then(|o| o.space) else {
            return false;
        };
        copy.frame = to;
        self.add_detail(sheet, copy);
        true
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

/// Why a layout cannot take a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    /// Nothing but spaces.
    Empty,
    /// Another sheet has it.
    Used,
}

mod arrange;
pub use arrange::Alignment;
#[cfg(test)]
mod sheet_links;
mod tests;

#[cfg(test)]
mod flat_view_tests {
    use super::*;

    #[test]
    fn a_detail_is_flat_by_its_scale_once_it_looks_its_own_way() {
        let detail = |projection: &str, scale: Option<f64>, look: Option<DetailLook>| Detail {
            crop: None,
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

#[cfg(test)]
mod crop_file_tests {
    use super::*;

    #[test]
    fn a_detail_saved_before_crops_opens_with_none_and_writes_none_back() {
        let old = r#"{"frame":1,"projection":"Top","target":[0.0,0.0,0.0],"distance":0.0,"scale":0.02,"display":"Shaded","locked":false}"#;
        let detail: Detail = serde_json::from_str(old).unwrap();
        assert_eq!(detail.crop, None);
        let text = serde_json::to_string(&detail).unwrap();
        assert!(
            !text.contains("crop"),
            "a detail with no crop writes none: {text}"
        );
    }

    #[test]
    fn a_detail_with_a_crop_keeps_it_through_a_file() {
        let mut detail: Detail = serde_json::from_str(
            r#"{"frame":1,"projection":"Top","target":[0.0,0.0,0.0],"distance":0.0,"scale":0.02,"display":"Shaded","locked":false}"#,
        )
        .unwrap();
        detail.crop = Some(crate::views::ViewCrop {
            min: [-2000.0, -1350.0],
            max: [2000.0, 1350.0],
        });
        let back: Detail = serde_json::from_str(&serde_json::to_string(&detail).unwrap()).unwrap();
        assert_eq!(back.crop, detail.crop);
    }
}

mod margin_tests {
    use super::*;

    #[test]
    fn a_sheet_has_the_standard_margins_until_it_sets_its_own_and_a_copy_keeps_them() {
        let mut doc = Document::default();
        let id = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        assert_eq!(doc.sheet_margins(id), ISO_MARGINS_MM);
        assert!(doc.set_sheet_margins(id, [15.0, 12.0, 15.0, 25.0]));
        assert_eq!(doc.sheet_margins(id), [15.0, 12.0, 15.0, 25.0]);
        let copy = doc.copy_layout(id, "B".to_owned()).unwrap();
        assert_eq!(doc.sheet_margins(copy), [15.0, 12.0, 15.0, 25.0]);
    }

    #[test]
    fn a_margin_that_is_negative_or_not_a_number_is_refused_and_nothing_changes() {
        let mut doc = Document::default();
        let id = doc.add_layout("A".to_owned(), paper_size("A3").unwrap(), true);
        assert!(!doc.set_sheet_margins(id, [10.0, -1.0, 10.0, 10.0]));
        assert!(!doc.set_sheet_margins(id, [f64::NAN, 10.0, 10.0, 10.0]));
        assert!(!doc.set_sheet_margins(999, [10.0; 4]));
        assert_eq!(doc.sheet_margins(id), ISO_MARGINS_MM);
    }

    #[test]
    fn an_inch_sheet_has_half_an_inch_all_round() {
        let mut doc = Document::default();
        let id = doc.add_layout_sized("ANSI".to_owned(), [17.0, 11.0], PaperUnit::Inches);
        assert_eq!(doc.sheet_margins(id), [0.5; 4]);
    }
}

//! Layouts: paper sheets beside the model, as in Rhino 8 (spec `layouts.md` §1). A layout has a
//! name and a paper size; objects drawn on it carry its id as their space.

use crate::{Document, Object};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

mod drawn;
pub use drawn::DrawnLayout;

/// The shortest and longest a sheet's side may be, in millimetres.
pub const SHEET_SIDE_MM: (f64, f64) = (10.0, 5000.0);

/// Why a sheet of `size` in `unit` is refused, or None when it is fine: each side must be a finite number from 10 mm to
/// 5 m. Inches are counted at 25.4 mm.
#[must_use]
pub fn size_problem(size: [f64; 2], unit: PaperUnit) -> Option<String> {
    let scale = match unit {
        PaperUnit::Millimetres => 1.0,
        PaperUnit::Inches => 25.4,
    };
    let (least, most) = SHEET_SIDE_MM;
    let fine = size
        .iter()
        .all(|side| side.is_finite() && (least..=most).contains(&(side * scale)));
    (!fine).then(|| "A sheet's sides must be between 10 mm and 5 m.".to_owned())
}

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
    /// Its drawing margins in millimetres, as left, top, right and bottom (spec
    /// `layouts-and-views-panels.md` §3); they do not touch the print margin. Absent or all zero
    /// means none, as sheets before margins had; files leave out zeros.
    #[serde(default, skip_serializing_if = "no_margins")]
    pub margins: [f64; 4],
}

/// Whether a sheet has no drawing margins, which files leave out.
fn no_margins(margins: &[f64; 4]) -> bool {
    margins.iter().all(|margin| *margin == 0.0)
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
    /// The id of the saved view it shows (see [`crate::SavedView::id`]); `None` for a detail that
    /// shows no view. Files saved before this was kept have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<u64>,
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

/// The look a saved view gives a detail: its fixed axes when it has them, else the way its yaw and
/// pitch look (the viewport's eye sits at `target + distance * (cos pitch cos yaw, cos pitch sin yaw,
/// sin pitch)`). `None` for a standard flat view with no axes of its own, which a detail takes by its
/// projection. The lens is the view's, for a perspective.
fn view_look(view: &crate::SavedView) -> Option<DetailLook> {
    let lens = (!view.parallel).then_some(view.lens).flatten();
    if let Some([direction, _, up]) = view.axes {
        return DetailLook::new(direction, up, lens);
    }
    if view.parallel && flat_view_axes(&view.kind).is_some() {
        return None;
    }
    let (cos_pitch, sin_pitch) = (view.pitch.cos(), view.pitch.sin());
    let direction = [
        -cos_pitch * view.yaw.cos(),
        -cos_pitch * view.yaw.sin(),
        -sin_pitch,
    ];
    DetailLook::new(direction, [0.0, 0.0, 1.0], lens)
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

/// The standard sheets: ISO A0 to A5, ANSI A to E and Arch A to E (spec `layouts.md` §1).
pub const PAPER_SIZES: [PaperSize; 16] = [
    iso("A4", 210.0, 297.0),
    iso("A3", 297.0, 420.0),
    iso("A2", 420.0, 594.0),
    iso("A1", 594.0, 841.0),
    iso("A0", 841.0, 1189.0),
    iso("A5", 148.0, 210.0),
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
            margins: [0.0; 4],
        });
        // Beside the sheet being worked on.
        let open = self.space.and_then(|open| self.layout(open));
        if let Some(folder) = open.and_then(Layout::folder).map(str::to_owned) {
            self.place_layout(id, Some(&folder), None);
        }
        // A folder with a number series gives its new sheet the next free number of it.
        self.number_new_sheet(id);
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
    /// Resizes a sheet. A size outside the limits is refused, with the reason, and nothing changes.
    pub fn resize_layout(
        &mut self,
        id: u64,
        size: [f64; 2],
        unit: PaperUnit,
    ) -> Result<(), String> {
        if let Some(problem) = size_problem(size, unit) {
            return Err(problem);
        }
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == id) {
            layout.size = size;
            layout.unit = unit;
        }
        Ok(())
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
    /// A copy of layout `id` as `copy_layout` makes it, with its title block and annotation, but none of its details:
    /// the copy's frames are removed, so its details are placed anew.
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
        self.remove(&frames);
        Some(copy)
    }

    /// A copy of layout `id` as `copy_layout` makes it, with its details, and with a copy of each view
    /// those details show: the copy's details show the copies, which have the original's camera, style,
    /// scale and folder, a new id and no lock, so the copy can be changed on its own (spec
    /// `layouts-and-views-panels.md` §3). The originals are not changed. Made as one undo step by the
    /// command that calls it. `None` if no layout has the id.
    pub fn duplicate_layout_with_views(&mut self, id: u64, name: String) -> Option<u64> {
        let copy = self.copy_layout(id, name)?;
        let shown: Vec<(u64, u64)> = self
            .state
            .layouts
            .iter()
            .find(|l| l.id == copy)?
            .details
            .iter()
            .filter_map(|detail| Some((detail.frame, detail.view?)))
            .collect();
        for (frame, view) in shown {
            let Some(original) = self.view_by_id(view).cloned() else {
                continue;
            };
            let name = self.unused_view_name(&original.name);
            let mut made = original;
            made.id = 0;
            made.locked = false;
            made.name.clone_from(&name);
            self.put_view(made);
            let Some(new_view) = self.saved_view(&name).map(|saved| saved.id) else {
                continue;
            };
            if let Some(detail) = self
                .state
                .layouts
                .iter_mut()
                .find(|l| l.id == copy)
                .and_then(|l| l.details.iter_mut().find(|d| d.frame == frame))
            {
                detail.view = Some(new_view);
            }
        }
        Some(copy)
    }

    /// Removes a layout and forgets its id.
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

    /// Whether the detail framed by `frame` cannot move: it is locked, or the saved view it shows is
    /// locked. False if no detail has that frame.
    #[must_use]
    pub fn detail_is_locked(&self, frame: u64) -> bool {
        self.detail_of(frame).is_some_and(|(_, detail)| {
            detail.locked || detail.view.is_some_and(|id| self.view_id_locked(id))
        })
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

    /// Adds a detail on `layout`, framed by the rectangle `frame` already on its sheet. The
    /// layers that are off in new details are hidden in it.
    pub fn add_detail(&mut self, layout: u64, mut detail: Detail) {
        for layer in self.state.layers.iter().filter(|l| l.off_in_new_details) {
            if !detail.hidden_layers.contains(&layer.id) {
                detail.hidden_layers.push(layer.id);
            }
        }
        if let Some(layout) = self.state.layouts.iter_mut().find(|l| l.id == layout) {
            layout.details.push(detail);
        }
    }

    /// Changes the detail framed by `frame`.
    pub fn change_detail(&mut self, frame: u64, change: impl FnOnce(&mut Detail)) {
        self.touch();
        for layout in &mut self.state.layouts {
            if let Some(detail) = layout.details.iter_mut().find(|d| d.frame == frame) {
                change(detail);
                return;
            }
        }
    }

    /// Sets the size of the detail framed by `frame` on the sheet to `width` by `height`, keeping its low corner. Its
    /// scale stays, so the model it shows grows or shrinks with the frame. False when `frame` frames no detail, or the
    /// size is not positive.
    pub fn resize_detail(&mut self, frame: u64, width: f64, height: f64) -> bool {
        if !(width > 0.0 && height > 0.0) {
            return false;
        }
        // A locked layout frame is not resized: the function returns false, and it is counted.
        if self.count_left(&[frame]).is_empty() {
            return false;
        }
        let Some((layout, _)) = self.detail_of(frame) else {
            return false;
        };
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

    /// The saved view that the detail framed by `frame` on sheet `sheet` shows. `None` when that
    /// detail is not on the sheet, shows no view, or its view has been deleted.
    #[must_use]
    pub fn detail_view(&self, sheet: u64, frame: u64) -> Option<&crate::SavedView> {
        let detail = self
            .layout(sheet)?
            .details
            .iter()
            .find(|d| d.frame == frame)?;
        self.view_by_id(detail.view?)
    }

    /// The detail as it draws: a copy whose projection, look (direction and lens), display and hidden
    /// layers come from the saved view it shows, while its frame, target and distance stay its own.
    /// A flat detail with no scale of its own (`scale` unset) follows its view's scale, or the default
    /// when the view has none; a detail with its own scale keeps it. Nothing is stored, so a later
    /// change to the view shows on the sheet. A detail with no view, or whose view is gone, draws as
    /// it is.
    #[must_use]
    pub fn detail_as_drawn(&self, detail: &Detail) -> Detail {
        let Some(view) = detail.view.and_then(|id| self.effective_view(id)) else {
            return detail.clone();
        };
        Detail {
            projection: view.kind.clone(),
            look: view_look(&view),
            display: view.style.clone().unwrap_or_else(|| detail.display.clone()),
            hidden_layers: view.hidden_layers.clone().unwrap_or_default(),
            scale: self.detail_scale(detail),
            ..detail.clone()
        }
    }

    /// The scale a detail draws at, the one place it is decided: its own scale when it has one; else
    /// its view's scale (the default when the view has none) for a flat view; None for a perspective
    /// view with no scale. A detail with no view draws at its own scale, or none.
    #[must_use]
    pub fn detail_scale(&self, detail: &Detail) -> Option<f64> {
        let Some(view) = detail.view.and_then(|id| self.effective_view(id)) else {
            return detail.scale;
        };
        match detail.scale {
            Some(own) => Some(own),
            None if view.kind != "Perspective" => {
                Some(view.scale.unwrap_or(crate::view_placement::DEFAULT_SCALE))
            }
            None => None,
        }
    }

    /// The sheet id and frame id of every detail that shows the saved view `view`, in sheet order.
    #[must_use]
    pub fn details_showing(&self, view: u64) -> Vec<(u64, u64)> {
        self.state
            .layouts
            .iter()
            .flat_map(|layout| {
                layout
                    .details
                    .iter()
                    .filter(move |d| d.view == Some(view))
                    .map(move |d| (layout.id, d.frame))
            })
            .collect()
    }

    /// The distinct sheets with a detail that shows the saved view `view`, in sheet order.
    #[must_use]
    pub fn sheets_showing(&self, view: u64) -> Vec<u64> {
        let mut sheets: Vec<u64> = self
            .details_showing(view)
            .into_iter()
            .map(|(sheet, _)| sheet)
            .collect();
        sheets.dedup();
        sheets
    }

    /// Makes the detail framed by `frame` on sheet `sheet` show the saved view `view`, or no view
    /// when `None`, as one undo step. False, and nothing changes, when that sheet has no detail
    /// framed by `frame`, or `view` names no saved view.
    pub fn link_detail_to_view(&mut self, sheet: u64, frame: u64, view: Option<u64>) -> bool {
        if view.is_some_and(|id| self.view_by_id(id).is_none()) {
            return false;
        }
        let mut linked = false;
        self.styles_edit(|doc| {
            let detail = doc
                .state
                .layouts
                .iter_mut()
                .find(|l| l.id == sheet)
                .and_then(|l| l.details.iter_mut().find(|d| d.frame == frame));
            if let Some(detail) = detail {
                detail.view = view;
                linked = true;
            }
        });
        linked
    }

    /// Where new objects go and what can be picked: `None` for the model, or a layout's id.
    #[must_use]
    pub fn space(&self) -> Option<u64> {
        self.space
    }

    /// Works on the model, or on a layout's sheet. Not saved, and not part of undo.
    pub fn set_space(&mut self, space: Option<u64>) {
        self.touch();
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

#[cfg(test)]
mod tests;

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
            view: None,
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
mod size_tests {
    use super::*;

    #[test]
    fn a_sheet_side_must_be_a_finite_length_from_ten_millimetres_to_five_metres() {
        assert!(size_problem([297.0, 210.0], PaperUnit::Millimetres).is_none());
        assert!(size_problem([11.69, 8.27], PaperUnit::Inches).is_none());
        assert!(size_problem([9.0, 210.0], PaperUnit::Millimetres).is_some());
        assert!(size_problem([5001.0, 210.0], PaperUnit::Millimetres).is_some());
        assert!(size_problem([f64::NAN, 210.0], PaperUnit::Millimetres).is_some());
        assert!(size_problem([f64::INFINITY, 210.0], PaperUnit::Millimetres).is_some());
        assert!(size_problem([200.0, 210.0], PaperUnit::Inches).is_some());
    }

    #[test]
    fn a_refused_resize_changes_nothing() {
        let mut doc = Document::default();
        let id = doc.add_layout_sized("A".to_owned(), [297.0, 210.0], PaperUnit::Millimetres);
        assert!(
            doc.resize_layout(id, [f64::NAN, 1.0], PaperUnit::Millimetres)
                .is_err()
        );
        assert_eq!(doc.layout(id).unwrap().size, [297.0, 210.0]);
        assert!(
            doc.resize_layout(id, [420.0, 297.0], PaperUnit::Millimetres)
                .is_ok()
        );
        assert_eq!(doc.layout(id).unwrap().size, [420.0, 297.0]);
    }
}

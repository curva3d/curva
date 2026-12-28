//! Layouts: paper sheets beside the model, as in Rhino 8 (spec `layouts.md` §1). A layout has a
//! name and a paper size; objects drawn on it carry its id as their space.

use crate::{Document, Object};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};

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

    /// Puts each detail's frame on the sheet the detail is on, for files that kept frames as
    /// model objects. A frame already on a sheet is left as it is; a detail whose frame is missing
    /// is skipped; a rectangle no detail points at, such as one left by a deleted detail, is left
    /// alone, since it is drawn geometry the user made. Returns how many frames were moved.
    pub fn put_frames_on_their_sheets(&mut self) -> usize {
        let pairs: Vec<(u64, u64)> = self
            .state
            .layouts
            .iter()
            .flat_map(|layout| layout.details.iter().map(move |d| (layout.id, d.frame)))
            .collect();
        let mut moved = 0;
        for (sheet, frame) in pairs {
            if let Some(object) = self
                .state
                .objects
                .iter_mut()
                .find(|o| o.id == frame && o.space.is_none())
            {
                std::sync::Arc::make_mut(object).space = Some(sheet);
                moved += 1;
            }
        }
        moved
    }
}

#[cfg(test)]
mod frame_repair_tests {
    use super::*;
    use curva_kernel::Curve;

    fn rectangle() -> Curve {
        Curve::polyline(
            vec![
                [10.0, 10.0, 0.0],
                [100.0, 10.0, 0.0],
                [100.0, 80.0, 0.0],
                [10.0, 80.0, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    fn detail(frame: u64) -> Detail {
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
        }
    }

    #[test]
    fn an_old_frame_on_the_model_moves_to_its_sheet_and_a_second_run_changes_nothing() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        let frame = doc.add(rectangle());
        doc.add_detail(sheet, detail(frame));
        assert_eq!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == frame)
                .unwrap()
                .space,
            None
        );
        assert_eq!(doc.put_frames_on_their_sheets(), 1);
        assert_eq!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == frame)
                .unwrap()
                .space,
            Some(sheet)
        );
        assert_eq!(doc.put_frames_on_their_sheets(), 0);
    }

    #[test]
    fn a_detail_with_no_frame_and_a_rectangle_no_detail_uses_are_left_alone() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        let orphan = doc.add(rectangle());
        doc.add_detail(sheet, detail(9_999));
        assert_eq!(doc.put_frames_on_their_sheets(), 0);
        assert_eq!(
            doc.state()
                .objects
                .iter()
                .find(|o| o.id == orphan)
                .unwrap()
                .space,
            None
        );
    }

    #[test]
    fn a_repaired_frame_is_not_selected_by_select_all_in_the_model() {
        // Select all takes what `selectable` gives: what is on the open space.
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        let frame = doc.add(rectangle());
        doc.add_detail(sheet, detail(frame));
        assert!(doc.selectable().contains(&frame));
        doc.put_frames_on_their_sheets();
        assert!(!doc.selectable().contains(&frame));
        doc.set_space(Some(sheet));
        assert!(doc.selectable().contains(&frame));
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
mod tests {
    use super::*;
    use curva_kernel::Curve;

    /// Three sheets, Plan, Section and Elevation, in that order.
    fn three_sheets() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let paper = || paper_size("A3").unwrap();
        let plan = doc.add_layout("Plan".to_owned(), paper(), true);
        let section = doc.add_layout("Section".to_owned(), paper(), true);
        let elevation = doc.add_layout("Elevation".to_owned(), paper(), true);
        (doc, plan, section, elevation)
    }

    fn order(doc: &Document) -> Vec<u64> {
        doc.layouts().iter().map(|layout| layout.id).collect()
    }

    #[test]
    fn a_sheet_is_renamed_to_a_new_name_but_not_an_empty_or_used_one() {
        let (mut doc, plan, section, _) = three_sheets();
        assert_eq!(
            doc.layout_name_problem(plan, "   "),
            Some(NameProblem::Empty)
        );
        assert_eq!(
            doc.layout_name_problem(plan, " Section "),
            Some(NameProblem::Used)
        );
        assert_eq!(
            doc.layout_name_problem(plan, "Plan"),
            None,
            "a sheet keeps its own name"
        );
        assert_eq!(doc.layout_name_problem(section, "Plan 2"), None);
        let unnamed = doc.add_layout(String::new(), paper_size("A3").unwrap(), true);
        assert_eq!(doc.layout_name_problem(unnamed, ""), None);
        doc.rename_layout(plan, "Ground plan".to_owned());
        assert_eq!(
            doc.layout(plan).map(|l| l.name.as_str()),
            Some("Ground plan")
        );
    }

    #[test]
    fn a_rename_and_a_move_are_undone() {
        let (mut doc, plan, section, elevation) = three_sheets();
        let before = doc.state().clone();
        doc.rename_layout(plan, "Ground plan".to_owned());
        doc.record_change(before);
        assert!(doc.undo());
        assert_eq!(doc.layout(plan).map(|l| l.name.as_str()), Some("Plan"));
        let before = doc.state().clone();
        assert!(doc.step_layout(section, false));
        doc.record_change(before);
        assert_eq!(order(&doc), vec![section, plan, elevation]);
        assert!(doc.undo());
        assert_eq!(order(&doc), vec![plan, section, elevation]);
    }

    #[test]
    fn a_sheet_moves_up_and_down_past_its_neighbour() {
        let (mut doc, plan, section, elevation) = three_sheets();
        assert!(
            !doc.can_move_layout(plan, false),
            "the first has nothing above"
        );
        assert!(doc.step_layout(elevation, false));
        assert_eq!(order(&doc), vec![plan, elevation, section]);
        assert!(doc.step_layout(plan, true));
        assert_eq!(order(&doc), vec![elevation, plan, section]);
        assert!(
            !doc.step_layout(section, true),
            "the last has nothing below"
        );
    }

    #[test]
    fn the_order_is_saved_and_kept_when_the_file_is_reopened() {
        let (mut doc, plan, section, elevation) = three_sheets();
        doc.step_layout(elevation, false);
        let text = serde_json::to_string(doc.state()).unwrap();
        let back: crate::State = serde_json::from_str(&text).unwrap();
        let reopened: Vec<u64> = back.layouts.iter().map(|layout| layout.id).collect();
        assert_eq!(reopened, vec![plan, elevation, section]);
    }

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
    fn a_copied_frame_gets_its_detail_view_on_its_sheet() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let rectangle = |x: f64| {
            Curve::polyline(
                vec![
                    [x, 10.0, 0.0],
                    [x + 90.0, 10.0, 0.0],
                    [x + 90.0, 80.0, 0.0],
                    [x, 80.0, 0.0],
                ],
                true,
            )
            .unwrap()
        };
        let frame = doc.add(rectangle(10.0));
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: "Front".to_owned(),
                target: [1.0, 2.0, 3.0],
                distance: 40.0,
                scale: Some(0.02),
                display: "Shaded".to_owned(),
                locked: true,
                hidden_layers: vec![7],
                look: None,
            },
        );
        let copy = doc.add(rectangle(200.0));
        assert!(doc.carry_detail(frame, copy));
        let (made, _) = doc
            .details_on(sheet)
            .into_iter()
            .find(|(d, _)| d.frame == copy)
            .expect("the copy has a detail");
        assert_eq!(made.projection, "Front");
        assert_eq!(made.display, "Shaded");
        assert_eq!(made.scale, Some(0.02));
        assert!(made.locked);
        assert_eq!(made.hidden_layers, vec![7]);
        // The original keeps its own record.
        assert_eq!(doc.detail_of(frame).map(|(_, d)| d.frame), Some(frame));
        // A copy on the model, or from a frame that is gone, carries nothing.
        doc.set_space(None);
        let loose = doc.add(rectangle(400.0));
        assert!(!doc.carry_detail(frame, loose));
        assert!(!doc.carry_detail(u64::MAX, copy));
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
        assert_eq!(doc.details_left_out(sheet), 1);
    }

    #[test]
    fn a_detail_with_no_height_is_left_out_and_the_others_still_count() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Sheet".to_owned(), paper_size("A3").unwrap(), true);
        doc.set_space(Some(sheet));
        let flat = doc.add(Curve::line([0.0; 3], [100.0, 0.0, 0.0]).unwrap());
        let box_frame = doc.add(
            Curve::polyline(
                vec![
                    [0.0, 10.0, 0.0],
                    [400.0, 10.0, 0.0],
                    [400.0, 80.0, 0.0],
                    [0.0, 80.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        for frame in [flat, box_frame] {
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
        }
        assert_eq!(doc.details_left_out(sheet), 1);
        assert_eq!(doc.details_on(sheet).len(), 2);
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

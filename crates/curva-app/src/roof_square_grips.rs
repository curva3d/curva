//! The grips of a selected roof's square cuts and skylights, built like the rectangle grips: on each side of a cut
//! a grip that pulls that side outward along the roof with the opposite side staying, and one at the middle that
//! slides the whole cut on its face. A side's grip shows the length the drag controls along the slope, in the
//! model's unit, and what is typed during the drag replaces it: digits and a point, Backspace takes one back, and
//! Enter sets the length. A drag shows its grip at the pointer, and the drop writes the change as one undo step. A
//! change that would stop the cut at the roof's edge, on a ridge or in another opening keeps the last good place and
//! says why, and the drag goes on. Esc ends a drag.

use crate::wall_edit::{CornerDrag, nearest};
use crate::*;
use curva_architecture::{roof_square, roofs};
use curva_document::opo::{BOUNDARY, OpoObject};
use curva_kernel::Point;

/// One grip of a cut: a side of it (its index, from corner `side` to the next), or the middle when `side` is `None`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CutGrip {
    /// The input key of the cut on its roof: a square's or a skylight's.
    pub(crate) key: String,
    pub(crate) side: Option<usize>,
}

/// A drag of one cut grip.
#[derive(Clone, Debug)]
pub(crate) struct CutDrag {
    /// The roof the cut is on.
    pub(crate) object: u64,
    pub(crate) grip: CutGrip,
    pub(crate) drag: CornerDrag,
}

fn midpoint(a: Point, b: Point) -> Point {
    [
        (a[0] + b[0]) / 2.0,
        (a[1] + b[1]) / 2.0,
        (a[2] + b[2]) / 2.0,
    ]
}

fn centre(corners: &[Point; 4]) -> Point {
    [0, 1, 2].map(|k| corners.iter().map(|p| p[k]).sum::<f64>() / 4.0)
}

/// The length across a cut from side `side` to the side opposite it, along the slope: the length the side's grip
/// pulls.
fn across(corners: &[Point; 4], side: usize) -> f64 {
    let a = midpoint(corners[side], corners[(side + 1) % 4]);
    let b = midpoint(corners[(side + 2) % 4], corners[(side + 3) % 4]);
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// The square cuts and then the skylights of a roof, each with its input key.
fn roof_cuts(roof: &OpoObject) -> Vec<(String, Vec<Point>)> {
    let squares = (0..).map_while(|n| {
        let key = roof_square::key(n);
        roof.inputs.get(&key).cloned().map(|cut| (key, cut))
    });
    let skylights = (0..).map_while(|n| {
        let key = roof_square::skylight_key(n);
        roof.inputs.get(&key).cloned().map(|cut| (key, cut))
    });
    squares.chain(skylights).collect()
}

impl Curva {
    /// The selected roof, when exactly one roof is selected.
    fn selected_roof(&self) -> Option<(u64, OpoObject)> {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return None;
        };
        let roof = self.doc.opo_object(*id)?;
        (roof.opo_type == roofs::ROOF_TYPE).then(|| (*id, roof.clone()))
    }

    /// Every grip of the selected roof's cuts, with the length its side grip controls (0 for the middle), each at
    /// the place a drag has it when that grip is being dragged.
    fn cut_grip_list(&self) -> Vec<(CutGrip, Point, f64)> {
        let Some((object, roof)) = self.selected_roof() else {
            return Vec::new();
        };
        let held = self.cut_drag.clone().filter(|d| d.object == object);
        let mut grips = Vec::new();
        for (key, corners) in roof_cuts(&roof) {
            let Ok(quad) = <[Point; 4]>::try_from(corners.as_slice()) else {
                continue;
            };
            for side in 0..4 {
                let grip = CutGrip {
                    key: key.clone(),
                    side: Some(side),
                };
                let at = midpoint(quad[side], quad[(side + 1) % 4]);
                grips.push((grip, at, across(&quad, side)));
            }
            grips.push((CutGrip { key, side: None }, centre(&quad), 0.0));
        }
        grips
            .into_iter()
            .map(|(grip, at, length)| match &held {
                Some(h) if h.grip == grip => (grip, h.drag.to, length),
                _ => (grip, at, length),
            })
            .collect()
    }

    /// Paints the grips of the selected roof's cuts: the middle as a corner, each side as an arrow with the length
    /// it controls along the slope, in the model's unit, or the digits typed so far while it is dragged.
    pub(crate) fn paint_cut_grips(
        &self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let camera = self.panes[pane].camera;
        let (mut corners, mut arrows) = (Vec::new(), Vec::new());
        let painter = ui.painter_at(rect);
        let held = self.cut_drag.as_ref();
        for (grip, at, length) in self.cut_grip_list() {
            let Some(s) = camera.project(at, size) else {
                continue;
            };
            match grip.side {
                Some(_) => {
                    arrows.push(s);
                    let dragged = held.is_some_and(|h| h.grip == grip);
                    let label = if dragged && !self.cut_typed.is_empty() {
                        self.cut_typed.clone()
                    } else {
                        format!("{length:.3}")
                    };
                    painter.text(
                        rect.min + egui::vec2(s[0] as f32, s[1] as f32 - 10.0),
                        egui::Align2::CENTER_BOTTOM,
                        label,
                        egui::FontId::proportional(12.0),
                        GRIP_COLOUR,
                    );
                }
                None => corners.push(s),
            }
        }
        Curva::paint_wall_marks(ui, rect, &corners, &arrows);
    }

    /// The cut grip under a screen point, within reach, with its drag started where the grip is.
    fn cut_grip_at(&self, pane: usize, size: [f64; 2], at: [f64; 2]) -> Option<CutDrag> {
        let camera = self.panes[pane].camera;
        let (object, _) = self.selected_roof()?;
        let items = self
            .cut_grip_list()
            .into_iter()
            .filter_map(|(grip, p, length)| {
                camera.project(p, size).map(|s| ((grip, p, length), s))
            });
        let (grip, start, _) = nearest(items, at)?;
        Some(CutDrag {
            object,
            grip,
            drag: CornerDrag::start(start),
        })
    }

    /// Writes a cut's new shape on its roof as one undo step, unless it would stop at the roof's edge, on a ridge or
    /// in another opening: then it keeps its last place and says why. True when it was written.
    fn write_cut(&mut self, object: u64, roof: &OpoObject, key: &str, moved: Vec<Point>) -> bool {
        let unit = self.doc.state().unit.millimetres();
        let Ok(bodies) = roof_square::roof_bodies(roof, unit) else {
            return false;
        };
        let ridges = roofs::ridge_edges(&bodies);
        let Some(eaves) = roof.inputs.get(BOUNDARY).cloned() else {
            return false;
        };
        let others: Vec<Vec<Point>> = roof_cuts(roof)
            .into_iter()
            .filter(|(k, _)| k != key)
            .map(|(_, cut)| cut)
            .collect();
        if let Some(reason) = roof_square::stop_reason(&moved, &eaves, &ridges, &others) {
            let said = match reason {
                "a ridge" => "warn.roof_square.ridge",
                "the roof's edge" => "warn.roof_square.edge",
                _ => "warn.roof_square.opening",
            };
            self.note_cut(said, Vec::new());
            return false;
        }
        let key = key.to_owned();
        self.doc.edit_opo(object, |o| {
            o.inputs.insert(key, moved);
        });
        true
    }

    /// Writes the end of a drag: the cut moves as its grip says, and a refused change says why.
    fn finish_cut_drag(&mut self, held: CutDrag) {
        let Some((object, roof)) = self.selected_roof().filter(|r| r.0 == held.object) else {
            return;
        };
        let Some((_, current)) = roof_cuts(&roof)
            .into_iter()
            .find(|(key, _)| *key == held.grip.key)
        else {
            return;
        };
        let delta = [
            held.drag.to[0] - held.drag.from[0],
            held.drag.to[1] - held.drag.from[1],
        ];
        let moved = match held.grip.side {
            Some(side) => roof_square::pull_by(&current, side, delta),
            None => Some(roof_square::shift(&current, delta)),
        };
        let Some(moved) = moved else {
            self.note_cut("warn.roof_square.too_small", Vec::new());
            return;
        };
        self.write_cut(object, &roof, &held.grip.key, moved);
    }

    /// Takes what is typed during a side drag: digits and a point, Backspace takes one back, and Enter sets the
    /// side's length in the model's unit. A value that cannot be made is refused with its reason and the drag goes
    /// on. True when the typing took the event; a set length ends the drag.
    fn typed_cut_length(&mut self, ui: &egui::Ui, held: &CutDrag) -> bool {
        let Some(side) = held.grip.side else {
            return false;
        };
        let typed: String = ui.input(|i| {
            i.events
                .iter()
                .filter_map(|event| match event {
                    egui::Event::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .flat_map(|text| text.chars().collect::<Vec<char>>())
                .filter(|c| c.is_ascii_digit() || *c == '.')
                .collect()
        });
        self.cut_typed.push_str(&typed);
        if ui.input(|i| i.key_pressed(egui::Key::Backspace)) {
            self.cut_typed.pop();
        }
        if !ui.input(|i| i.key_pressed(egui::Key::Enter)) || self.cut_typed.is_empty() {
            return false;
        }
        let Some((object, roof)) = self.selected_roof().filter(|r| r.0 == held.object) else {
            return false;
        };
        let Some((_, current)) = roof_cuts(&roof)
            .into_iter()
            .find(|(key, _)| *key == held.grip.key)
        else {
            return false;
        };
        let typed_length = self.cut_typed.parse::<f64>();
        self.cut_typed.clear();
        let moved = typed_length
            .ok()
            .and_then(|length| roof_square::pulled(&current, side, length));
        let Some(moved) = moved else {
            self.note_cut("warn.roof_square.too_small", Vec::new());
            self.cut_drag = Some(held.clone());
            return true;
        };
        if !self.write_cut(object, &roof, &held.grip.key, moved) {
            self.cut_drag = Some(held.clone());
        }
        true
    }

    fn note_cut(&mut self, key: &str, args: Vec<String>) {
        let said = self.text.render(&Message::with(key, args));
        self.processor.note(said);
    }

    /// A press on a cut's grip starts its drag, and the drop writes it. Returns true when it took the event.
    pub(crate) fn cut_grip_gesture(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        response: &egui::Response,
        size: [f64; 2],
    ) -> bool {
        if let Some(mut held) = self.cut_drag.take() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.cut_typed.clear();
                return true;
            }
            if self.typed_cut_length(ui, &held) {
                return true;
            }
            if let Some(at) = self.point_under(ui, response, pane, size, &held.drag) {
                held.drag.drag_to(at);
            }
            if response.drag_stopped() {
                self.cut_typed.clear();
                self.finish_cut_drag(held);
            } else {
                self.cut_drag = Some(held);
            }
            return true;
        }
        let press = ui.input(|i| i.pointer.press_origin());
        let local = |p: egui::Pos2| {
            let l = p - response.rect.min;
            [f64::from(l.x), f64::from(l.y)]
        };
        if response.drag_started()
            && let Some(held) = press.and_then(|p| self.cut_grip_at(pane, size, local(p)))
        {
            self.cut_typed.clear();
            self.cut_drag = Some(held);
            return true;
        }
        false
    }
}

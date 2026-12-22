//! Moving a selected column's ends up and down, and a selected beam's ends along it, by one grip
//! at each end of its path.
//!
//! A column stands on its first point and reaches up to its second: the base grip sets the base
//! height and the top grip the top height, each kept at least `MIN_MM` from the other. A beam runs
//! from its first point to its second: each grip slides its end along the beam's own axis, so the
//! beam gets longer or shorter while the other end stays where it is. A drag moves a grip by the
//! pointer's movement along the member; a typed number sets it (height in millimetres for a
//! column, length from the other end for a beam) while the grip is held. Release commits the
//! member as one undo step, and Escape keeps it as it was.

use crate::grip_drag::{self, GripSpot};
use crate::*;
use curva_architecture::members::{BEAM_TYPE, COLUMN_TYPE, PATH};
use curva_document::Document;
use curva_kernel::Point;

#[cfg(test)]
pub(crate) use crate::grip_drag::{dragged_mm, typed_mm};

/// The least a column or beam may be, in millimetres, between its two ends.
pub(crate) const MIN_MM: f64 = 100.0;

/// Which end of the member's path a grip is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum End {
    /// The first point: a column's base, a beam's first end.
    Start,
    /// The second point: a column's top, a beam's second end.
    End,
}

/// A member end being dragged.
pub(crate) type MemberDrag = crate::grip_drag::Drag<End>;

/// A member's two path points, and whether it is a column (its ends move in height) or a beam.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Member {
    column: bool,
    a: Point,
    b: Point,
}

impl Member {
    /// The value of an end as the member has it: a column's height, or a beam's length from the
    /// other end.
    fn value(&self, end: End) -> f64 {
        match (self.column, end) {
            (true, End::Start) => self.a[2],
            (true, End::End) => self.b[2],
            (false, _) => self.length(),
        }
    }

    /// The member with one end moved to a value `mm`, the other end where it was.
    fn moved(&self, end: End, mm: f64) -> Member {
        let to = self.end_at(end, mm);
        Member {
            a: if end == End::Start { to } else { self.a },
            b: if end == End::End { to } else { self.b },
            ..*self
        }
    }

    fn length(&self) -> f64 {
        let d = [
            self.b[0] - self.a[0],
            self.b[1] - self.a[1],
            self.b[2] - self.a[2],
        ];
        d[0].hypot(d[1]).hypot(d[2])
    }

    /// The beam's unit direction from its first point to its second.
    fn axis(&self) -> Point {
        let length = self.length().max(f64::EPSILON);
        [
            (self.b[0] - self.a[0]) / length,
            (self.b[1] - self.a[1]) / length,
            (self.b[2] - self.a[2]) / length,
        ]
    }

    /// Where an end goes for a value `mm`: a column's end at that height, a beam's end at that
    /// length from the other end along the axis.
    fn end_at(&self, end: End, mm: f64) -> Point {
        if self.column {
            let p = if end == End::Start { self.a } else { self.b };
            return [p[0], p[1], mm];
        }
        let u = self.axis();
        match end {
            End::End => [
                self.a[0] + u[0] * mm,
                self.a[1] + u[1] * mm,
                self.a[2] + u[2] * mm,
            ],
            End::Start => [
                self.b[0] - u[0] * mm,
                self.b[1] - u[1] * mm,
                self.b[2] - u[2] * mm,
            ],
        }
    }
}

/// The member of this id, or None for anything that is not a column or beam with two points.
fn member_of(doc: &Document, id: u64) -> Option<Member> {
    let object = doc
        .opo_object(id)
        .filter(|o| o.opo_type == COLUMN_TYPE || o.opo_type == BEAM_TYPE)?;
    let path = object.inputs.get(PATH)?;
    if path.len() != 2 {
        return None;
    }
    let member = Member {
        column: object.opo_type == COLUMN_TYPE,
        a: path[0],
        b: path[1],
    };
    (member.length() > f64::EPSILON).then_some(member)
}

/// Where an end may go, given the other end stays: a column's end keeps `MIN_MM` from the other
/// end's height, and a beam keeps `MIN_MM` of length.
fn clamp_for(member: &Member, end: End, mm: f64) -> f64 {
    if !member.column {
        return mm.max(MIN_MM);
    }
    match end {
        End::Start => mm.min(member.b[2] - MIN_MM),
        End::End => mm.max(member.a[2] + MIN_MM),
    }
}

/// Sets a column's or beam's path, as one undo step. False when `id` is not a column or beam.
fn commit_member(doc: &mut Document, id: u64, member: &Member) -> bool {
    if member_of(doc, id).is_none() {
        return false;
    }
    let path = vec![member.a, member.b];
    doc.edit_opo(id, |o| {
        o.inputs.insert(PATH.to_owned(), path);
    });
    true
}

impl Curva {
    /// Draws the end grips of the one selected column or beam, and runs their drags.
    pub(crate) fn paint_member_grips(
        &mut self,
        ui: &egui::Ui,
        pane: usize,
        rect: egui::Rect,
        size: [f64; 2],
    ) {
        let selected = self.doc.selection();
        let [id] = selected.as_slice() else {
            return;
        };
        let id = *id;
        let Some(member) = member_of(&self.doc, id) else {
            return;
        };
        // Escape ends a drag and keeps the member as it was.
        if ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self
                .frames
                .member_drag
                .as_ref()
                .is_some_and(|d| d.pane == pane && d.object == id)
        {
            self.frames.member_drag = None;
        }
        let camera = &self.panes[pane].camera;
        let screen = |at: Point| {
            camera
                .project(at, size)
                .map(|p| rect.min + egui::vec2(p[0] as f32, p[1] as f32))
        };
        let taken = crate::window_sill_head::taken_points(&self.doc, id, &screen);
        let painter = ui.painter_at(rect);
        for end in [End::Start, End::End] {
            let value = member.value(end);
            let shown = self
                .frames
                .member_drag
                .as_ref()
                .filter(|d| d.is(pane, id, end))
                .map_or(value, |d| d.now);
            let at_mm = |mm: f64| member.end_at(end, mm);
            let (Some(at), Some(up)) = (screen(at_mm(shown)), screen(at_mm(shown + 1000.0))) else {
                continue;
            };
            let spot = GripSpot {
                name: "column or beam end",
                pane,
                object: id,
                key: end,
                drawn: crate::wall_arrows::step_aside(at, &taken),
                per_metre: up - at,
                colour: theme::ACCENT,
                signed: false,
                handle: false,
                label: true,
            };
            let clamp = |mm: f64| clamp_for(&member, end, mm);
            if let Some(now) = grip_drag::run_grip(
                ui,
                &painter,
                &mut self.frames.member_drag,
                &spot,
                value,
                &clamp,
                None,
            ) {
                commit_member(&mut self.doc, id, &member.moved(end, now));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn column(base: f64, top: f64) -> Member {
        Member {
            column: true,
            a: [0.0, 0.0, base],
            b: [0.0, 0.0, top],
        }
    }

    fn beam(length: f64) -> Member {
        Member {
            column: false,
            a: [0.0, 0.0, 3000.0],
            b: [length, 0.0, 3000.0],
        }
    }

    #[test]
    fn a_column_end_moves_in_height_only() {
        let c = column(0.0, 3000.0);
        assert_eq!(c.end_at(End::End, 3500.0), [0.0, 0.0, 3500.0]);
        assert_eq!(c.moved(End::Start, 500.0).a, [0.0, 0.0, 500.0]);
        assert_eq!(c.moved(End::Start, 500.0).b, [0.0, 0.0, 3000.0]);
    }

    #[test]
    fn a_column_end_keeps_its_minimum_from_the_other_end() {
        let c = column(0.0, 3000.0);
        assert_eq!(clamp_for(&c, End::Start, 5000.0), 3000.0 - MIN_MM);
        let up = column(0.0, 0.0);
        assert_eq!(clamp_for(&up, End::End, -50.0), MIN_MM);
    }

    #[test]
    fn a_beam_end_slides_along_the_beam_and_the_other_end_stays() {
        let b = beam(4000.0);
        let moved = b.moved(End::End, 5000.0);
        assert!((moved.b[0] - 5000.0).abs() < 1e-9, "the end moves along x");
        assert_eq!(moved.a, b.a, "the first end stays");
        let first = b.moved(End::Start, 1000.0);
        assert!(
            (first.a[0] - 3000.0).abs() < 1e-9,
            "the first end moves towards the other"
        );
        assert_eq!(first.b, b.b);
    }

    #[test]
    fn a_beam_keeps_its_minimum_length() {
        assert_eq!(clamp_for(&beam(4000.0), End::End, 10.0), MIN_MM);
    }
}

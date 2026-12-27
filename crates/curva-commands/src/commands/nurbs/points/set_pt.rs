//! `SetPt`: lines objects up on one, two or all three coordinates of a point.

use crate::commands::edit::project_to_cplane::flattened_onto;
use crate::commands::{
    ask_objects, curves_of, flip_option, geometry_failed, ghost_results, objects_or_selection,
    option_on, unexpected, yes_no,
};
use crate::{Answer, Command, Kind, Live, Message, Request, Step};
use curva_document::{Document, Grip, Shape};
use curva_kernel::{Curve, KernelError, Point, cross, dot, sub, unit};

/// Copies the objects and lines up the copies, leaving the originals; kept in the document.
const COPY: &str = "Copy";
const COPY_KEY: &str = "setpt.copy";
const SET_X: &str = "SetX";
const SET_Y: &str = "SetY";
const SET_Z: &str = "SetZ";
const AXIS_NAMES: [&str; 3] = ["X", "Y", "Z"];

/// The running command.
pub struct SetPt {
    ids: Option<Vec<u64>>,
    /// Picked control points, which are lined up instead of whole objects, as in Rhino.
    grips: Vec<Grip>,
    /// Which coordinates are set, along the plane's X, Y and normal.
    setting: [bool; 3],
    /// How many times `Copy` has placed copies in this run.
    placed: usize,
}

impl Default for SetPt {
    fn default() -> Self {
        Self {
            ids: None,
            grips: Vec::new(),
            setting: [true; 3],
            placed: 0,
        }
    }
}

impl SetPt {
    fn ask(&self, doc: &Document) -> Step {
        let named: Vec<&str> = AXIS_NAMES
            .iter()
            .zip(self.setting)
            .filter(|(_, on)| *on)
            .map(|(name, _)| *name)
            .collect();
        // Once `Copy` has placed a copy, Enter ends the command, as in Rhino 8.
        let key = if self.placed > 0 {
            "prompt.setpt.point.again"
        } else {
            "prompt.setpt.point"
        };
        Step::Ask(Request {
            allow_empty: self.placed > 0,
            prompt: Message::with(
                key,
                vec![
                    named.join(", "),
                    yes_no(option_on(doc, COPY_KEY)).to_owned(),
                ],
            ),
            options: vec![SET_X, SET_Y, SET_Z, COPY],
            ..Request::new(key, Kind::Point)
        })
    }

    fn set(
        &self,
        doc: &Document,
        ids: &[u64],
        target: Point,
    ) -> Result<Vec<(u64, Curve)>, KernelError> {
        let (_, [x, y]) = doc.work_frame();
        let normal = unit(cross(x, y)).unwrap_or([0.0, 0.0, 1.0]);
        let axes = [x, y, normal];
        if !self.grips.is_empty() {
            let setting = self.setting;
            return doc.grips_changed(&self.grips, |p| {
                let mut moved = p;
                for (axis, on) in axes.iter().zip(setting) {
                    if on {
                        let by = dot(sub(target, p), *axis);
                        moved = [0, 1, 2].map(|k| moved[k] + axis[k] * by);
                    }
                }
                moved
            });
        }
        curves_of(doc, ids)
            .into_iter()
            .map(|(id, mut curve)| {
                for (axis, on) in axes.iter().zip(self.setting) {
                    if on {
                        curve = flattened_onto(&curve, target, *axis)?;
                    }
                }
                Ok((id, curve))
            })
            .collect()
    }
}

/// What the command says when it ends.
fn lined_up(ids: &[u64]) -> Step {
    Step::Done(Some(Message::with(
        "done.setpt",
        vec![ids.len().to_string()],
    )))
}

impl Command for SetPt {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let Some(ids) = self.ids.clone() else {
            let grips = doc.grip_selection();
            if answer.is_none() && !grips.is_empty() {
                self.ids = Some(grips.iter().map(|(id, _)| *id).collect());
                self.grips = grips;
                return self.ask(doc);
            }
            let Some(chosen) = objects_or_selection(doc, answer) else {
                return ask_objects("prompt.setpt.objects");
            };
            self.ids = Some(chosen);
            return self.ask(doc);
        };
        match answer {
            Some(Answer::Option(COPY)) => {
                flip_option(doc, COPY_KEY);
                self.ask(doc)
            }
            Some(Answer::Option(word)) => {
                let index = [SET_X, SET_Y, SET_Z].iter().position(|w| *w == word);
                if let Some(index) = index {
                    let mut next = self.setting;
                    next[index] = !next[index];
                    // At least one coordinate stays set, or the command would do nothing.
                    if next.contains(&true) {
                        self.setting = next;
                    }
                }
                self.ask(doc)
            }
            Some(Answer::Point(target))
                if self.grips.is_empty()
                    && doc.state().objects.iter().any(|object| {
                        ids.contains(&object.id)
                            && matches!(object.shape, Shape::Opo(_) | Shape::Annotation(_))
                    }) =>
            {
                // A wall moves as a whole, so its first point gets the typed coordinate on the
                // chosen axes. Anything else architectural, or a mix with curves, is refused.
                let walls: Vec<u64> = ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        doc.opo_object(*id)
                            .is_some_and(|opo| opo.opo_type.starts_with("IfcWall"))
                    })
                    .collect();
                if walls.len() != ids.len() {
                    return Step::Failed(Message::new("error.setpt_architecture"));
                }
                let (_, [x, y]) = doc.work_frame();
                let normal = unit(cross(x, y)).unwrap_or([0.0, 0.0, 1.0]);
                let axes = [x, y, normal];
                let mut by = [0.0; 3];
                for &wall in &walls {
                    let Some(first) = doc
                        .opo_object(wall)
                        .and_then(|opo| opo.inputs.get(curva_document::opo::PATH))
                        .and_then(|path| path.first().copied())
                    else {
                        continue;
                    };
                    for (axis, on) in axes.iter().zip(self.setting) {
                        if on {
                            let d = dot(sub(target, first), *axis);
                            by = [0, 1, 2].map(|k| by[k] + axis[k] * d);
                        }
                    }
                    doc.translate(&[wall], by);
                    by = [0.0; 3];
                }
                Step::Done(Some(Message::with(
                    "done.setpt",
                    vec![walls.len().to_string()],
                )))
            }
            Some(Answer::Point(target)) => match self.set(doc, &ids, target) {
                Ok(made) => {
                    let copy = option_on(doc, COPY_KEY);
                    for (id, curve) in made {
                        if copy {
                            let layer = doc.layer_of(id);
                            doc.add_shape_on(Shape::Curve(curve), layer);
                        } else {
                            doc.replace(id, curve);
                        }
                    }
                    if copy {
                        // The next location makes another copy of the originals.
                        self.placed += 1;
                        return self.ask(doc);
                    }
                    lined_up(&ids)
                }
                Err(error) => geometry_failed(&error),
            },
            Some(Answer::Empty) if self.placed > 0 => lined_up(&ids),
            _ => unexpected(),
        }
    }

    fn keeps_on_cancel(&self) -> bool {
        self.placed > 0
    }

    fn preview(&self, doc: &Document, live: &Live) -> Vec<Curve> {
        let (Some(ids), Some(cursor)) = (&self.ids, live.cursor) else {
            return Vec::new();
        };
        self.set(doc, ids, cursor)
            .map(ghost_results)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    /// A wall moves as a whole: its first point takes the typed coordinate, and the wall keeps its
    /// shape, so its last point moves by the same amount.
    #[test]
    fn a_wall_moves_so_its_first_point_takes_the_typed_coordinate() {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "height", "2700", "0,0", "5000,0", ""]);
        let wall = doc.state().objects.last().unwrap().id;
        doc.select(&[wall]);
        run(&mut doc, &["setpt", "1000,2000,0"]);
        let path = &doc.opo_object(wall).unwrap().inputs[curva_document::opo::PATH];
        assert!((path[0][0] - 1000.0).abs() < 1e-6, "{path:?}");
        assert!((path[0][1] - 2000.0).abs() < 1e-6, "{path:?}");
        assert!((path.last().unwrap()[0] - 6000.0).abs() < 1e-6, "{path:?}");
    }

    fn selected_line() -> Document {
        let mut doc = Document::default();
        let id = doc.add(Curve::line([0.0, 0.0, 0.0], [2.0, 3.0, 1.0]).unwrap());
        doc.select(&[id]);
        doc
    }

    #[test]
    fn setting_only_x_lines_the_points_up_on_that_x() {
        let mut doc = selected_line();
        run(&mut doc, &["setpt", "SetY", "SetZ", "5,9,9"]);
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap(),
            [[5.0, 0.0, 0.0], [5.0, 3.0, 1.0]]
        );
    }

    #[test]
    fn the_last_coordinate_cannot_be_turned_off() {
        let mut doc = selected_line();
        let processor = run(&mut doc, &["setpt", "SetX", "SetY", "SetZ"]);
        assert!(processor.prompt().unwrap().contains('Z'));
    }

    #[test]
    fn picked_control_points_are_lined_up_instead_of_the_object() {
        let mut doc = Document::default();
        let id = doc
            .add(Curve::polyline(vec![[0.0; 3], [2.0, 1.0, 0.0], [4.0, 3.0, 0.0]], false).unwrap());
        doc.points_on(&[id]);
        doc.select_grips(&[(id, 1), (id, 2)]);
        run(&mut doc, &["setpt", "SetX", "SetZ", "9,0,0"]);
        assert_eq!(
            doc.state().objects[0]
                .curve()
                .unwrap()
                .control_points()
                .unwrap(),
            [[0.0; 3], [2.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
        );
    }

    #[test]
    fn copy_leaves_the_original_and_lines_up_the_copy() {
        let mut doc = selected_line();
        run(&mut doc, &["setpt", "copy", "SetY", "SetZ", "5,9,9"]);
        assert_eq!(doc.state().objects.len(), 2);
        assert_eq!(
            doc.state().objects[0].curve().unwrap().sample().unwrap(),
            [[0.0, 0.0, 0.0], [2.0, 3.0, 1.0]]
        );
        assert_eq!(
            doc.state().objects[1].curve().unwrap().sample().unwrap(),
            [[5.0, 0.0, 0.0], [5.0, 3.0, 1.0]]
        );
    }

    #[test]
    fn copy_repeats_each_location_until_enter_as_rhino_does() {
        let mut doc = selected_line();
        let processor = run(
            &mut doc,
            &["setpt", "copy", "SetY", "SetZ", "5,9,9", "8,9,9", ""],
        );
        assert!(!processor.is_running());
        assert_eq!(doc.state().objects.len(), 3);
        assert_eq!(
            doc.state().objects[2].curve().unwrap().sample().unwrap(),
            [[8.0, 0.0, 0.0], [8.0, 3.0, 1.0]]
        );
        assert!(doc.undo());
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn setting_z_moves_a_flat_curve_without_rebuilding_it() {
        let mut doc = Document::default();
        let id = doc.add(Curve::circle([0.0; 3], 1.0).unwrap());
        doc.select(&[id]);
        run(&mut doc, &["setpt", "SetX", "SetY", "0,0,4"]);
        assert_eq!(
            *doc.state().objects[0].curve().unwrap(),
            Curve::circle([0.0, 0.0, 4.0], 1.0).unwrap()
        );
    }
}

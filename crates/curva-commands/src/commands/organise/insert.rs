//! The `Insert` command.

use crate::Live;
use crate::commands::unexpected;
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_document::blocks::{followed_by, moved_by, shape_placed};
use curva_document::{Document, Placement, Shape};
use curva_kernel::{Body, Curve, Point};

/// `Insert`: places an instance of a block definition, or of a `.curva` file as a new
/// definition (with `Linked`, it follows the file): the name or file, the insertion point, the
/// scale and the rotation.
#[derive(Default)]
pub struct Insert {
    definition: Option<u64>,
    linked: bool,
    at: Option<Point>,
    scale: Option<f64>,
    /// Where the pointer is, for the preview until the insertion point is given.
    cursor: Option<Point>,
    /// The preview's shapes, with the definition and placement they were built for: the preview is
    /// asked every frame, and is rebuilt only when one of those changes.
    shown: std::sync::Mutex<Option<(u64, Placement, Vec<Shape>)>>,
}

/// The placement of a block at `at`, scaled and turned about Z by `angle_degrees`.
fn placed(scale: f64, angle_degrees: f64, at: Point) -> Placement {
    let (c, n) = (
        angle_degrees.to_radians().cos(),
        angle_degrees.to_radians().sin(),
    );
    let turn_and_scale: Placement = [
        [scale * c, scale * n, 0.0, 0.0],
        [-scale * n, scale * c, 0.0, 0.0],
        [0.0, 0.0, scale, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    followed_by(&turn_and_scale, &moved_by(at))
}

impl Insert {
    fn ask_name(&self) -> Step {
        Step::Ask(Request {
            options: vec!["Linked"],
            ..Request::new(
                if self.linked {
                    "prompt.insert.linked"
                } else {
                    "prompt.insert.name"
                },
                Kind::Path,
            )
        })
    }

    /// The angle in degrees, from the insertion point to `at`, in the plane: how a rotation picked
    /// on screen is read, as Rhino's Insert does.
    fn angle_to(&self, at: Point) -> f64 {
        let from = self.at.unwrap_or([0.0; 3]);
        (at[1] - from[1]).atan2(at[0] - from[0]).to_degrees()
    }

    fn placement(&self, angle_degrees: f64) -> Placement {
        placed(
            self.scale.unwrap_or(1.0),
            angle_degrees,
            self.at.unwrap_or([0.0; 3]),
        )
    }

    /// The placement the preview shows: at the insertion point, or at the pointer until the
    /// insertion point is given. Once the scale is set, the pointer also turns it, as the
    /// rotation pick will.
    fn preview_placement(&self) -> Option<Placement> {
        let at = self.at.or(self.cursor)?;
        let turned = match (self.at, self.scale, self.cursor) {
            (Some(_), Some(_), Some(cursor)) => self.angle_to(cursor),
            _ => 0.0,
        };
        Some(placed(self.scale.unwrap_or(1.0), turned, at))
    }

    /// The shapes of the chosen definition, placed as the preview shows them.
    fn preview_shapes(&self, doc: &Document) -> Vec<Shape> {
        let (Some(definition), Some(placement)) = (self.definition, self.preview_placement())
        else {
            return Vec::new();
        };
        if let Ok(shown) = self.shown.lock()
            && let Some((id, at, shapes)) = shown.as_ref()
            && *id == definition
            && *at == placement
        {
            return shapes.clone();
        }
        let shapes: Vec<Shape> = doc
            .definitions()
            .iter()
            .find(|block| block.id == definition)
            .map_or_else(Vec::new, |block| {
                block
                    .objects
                    .iter()
                    .filter_map(|object| shape_placed(&object.shape, &placement))
                    .collect()
            });
        if let Ok(mut shown) = self.shown.lock() {
            *shown = Some((definition, placement, shapes.clone()));
        }
        shapes
    }
}

/// The objects of a `.curva` file, to become a definition.
fn objects_of_file(path: &str) -> Result<Vec<curva_document::Object>, Message> {
    let opened = Document::open(std::path::Path::new(path))
        .map_err(|e| Message::with("error.insert_file", vec![path.to_owned(), e.0]))?;
    Ok(opened
        .state()
        .objects
        .iter()
        .map(|o| curva_document::Object::clone(o))
        .collect())
}

impl Command for Insert {
    /// The block's curves, placed where the preview shows them. Changes nothing.
    fn preview(&self, doc: &Document, _live: &Live) -> Vec<Curve> {
        self.preview_shapes(doc)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Curve(curve) => Some(curve),
                _ => None,
            })
            .collect()
    }

    /// The block's solids and surfaces, ghosted where the preview shows them. Changes nothing.
    fn preview_bodies(&self, doc: &Document, _live: &Live) -> Vec<Body> {
        self.preview_shapes(doc)
            .into_iter()
            .filter_map(|shape| match shape {
                Shape::Body(body) => Some(body),
                _ => None,
            })
            .collect()
    }

    fn note_cursor(&mut self, cursor: Option<Point>) {
        self.cursor = cursor;
    }

    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match answer {
            None => self.ask_name(),
            Some(Answer::Option("Linked")) => {
                self.linked = !self.linked;
                self.ask_name()
            }
            Some(Answer::Path(text)) if self.definition.is_none() => {
                let text = text.trim().trim_matches('"').to_owned();
                if let Some(found) = doc.definition_named(&text) {
                    self.definition = Some(found.id);
                } else if text.to_lowercase().ends_with(".curva") {
                    let objects = match objects_of_file(&text) {
                        Ok(objects) => objects,
                        Err(message) => return Step::Failed(message),
                    };
                    let name = std::path::Path::new(&text)
                        .file_stem()
                        .map_or_else(|| text.clone(), |s| s.to_string_lossy().into_owned());
                    let linked = self.linked.then(|| text.clone());
                    self.definition = Some(doc.add_definition(name, objects, linked));
                } else {
                    return Step::Failed(Message::with("error.no_block", vec![text]));
                }
                // Placing a block into the one being edited, or into one that uses it, would make
                // it draw itself.
                if let (Some(definition), Some(edit)) = (self.definition, doc.block_editing())
                    && doc.block_contains(definition, edit.definition)
                {
                    self.definition = None;
                    return Step::Failed(Message::new("error.block_contains_itself"));
                }
                Step::Ask(Request::new("prompt.insert.point", Kind::Point))
            }
            Some(Answer::Point(p)) if self.at.is_none() => {
                self.at = Some(p);
                // The scale may be typed, or picked: a click gives its distance from the point.
                Step::Ask(Request {
                    allow_empty: true,
                    from: self.at,
                    ..Request::new("prompt.insert.scale", Kind::Number)
                })
            }
            Some(Answer::Number(_) | Answer::Empty) if self.scale.is_none() => {
                let scale = match answer {
                    Some(Answer::Number(n)) if n > 0.0 => n,
                    _ => 1.0,
                };
                self.scale = Some(scale);
                // The rotation may be typed as an angle or picked: a point is read from the
                // insertion point, with the rubber line from there to the pointer.
                Step::Ask(Request {
                    allow_empty: true,
                    preview: self.at.into_iter().collect(),
                    ..Request::new("prompt.insert.rotation", Kind::PointOrNumber)
                })
            }
            Some(Answer::Number(_) | Answer::Point(_) | Answer::Empty) => {
                let angle = match answer {
                    Some(Answer::Number(n)) => n,
                    Some(Answer::Point(at)) => self.angle_to(at),
                    _ => 0.0,
                };
                let Some(definition) = self.definition else {
                    return unexpected();
                };
                let id = doc.insert_block(definition, self.placement(angle));
                doc.select(&[id]);
                Step::Done(Some(Message::new("done.insert")))
            }
            _ => unexpected(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Insert;
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    #[test]
    fn a_rotation_picked_from_the_insertion_point_turns_the_instance() {
        use curva_document::Shape;
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["block", "0,0,0", "Stick"]);
        // Insert at (5, 0), scale 2, rotation picked at (0, 5): 135 degrees from the point.
        run(&mut doc, &["insert", "Stick", "5,0,0", "2", "0,5,0"]);
        let Some(Shape::Instance(instance)) = doc.state().objects.last().map(|o| o.shape.clone())
        else {
            panic!("an instance was placed");
        };
        let root = 2.0_f64.sqrt();
        assert!(
            (instance.placement[0][0] + root).abs() < 1e-9,
            "{:?}",
            instance.placement
        );
        assert!(
            (instance.placement[0][1] - root).abs() < 1e-9,
            "{:?}",
            instance.placement
        );
    }

    #[test]
    fn a_quarter_turn_picked_above_the_insertion_point_turns_the_block_about_that_point() {
        use curva_document::Shape;
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["block", "0,0,0", "Stick"]);
        // Insert at (5, 0) with scale 2; the rotation is picked at (5, 5), straight above the point: 90 degrees.
        run(&mut doc, &["insert", "Stick", "5,0,0", "2", "5,5,0"]);
        let Some(Shape::Instance(instance)) = doc.state().objects.last().map(|o| o.shape.clone())
        else {
            panic!("an instance was placed");
        };
        // The block's x axis, scaled by 2, now points along +y; its origin stays at the insertion point.
        let x_axis = instance.placement[0];
        assert!(
            x_axis[0].abs() < 1e-9 && (x_axis[1] - 2.0).abs() < 1e-9,
            "{x_axis:?}"
        );
        let origin = instance.placement[3];
        assert!(
            (origin[0] - 5.0).abs() < 1e-9 && origin[1].abs() < 1e-9,
            "{origin:?}"
        );
    }

    #[test]
    fn the_preview_sits_at_the_pointer_until_the_point_is_given() {
        let mut insert = Insert {
            cursor: Some([3.0, 4.0, 0.0]),
            ..Insert::default()
        };
        let placed = insert.preview_placement().unwrap();
        assert!((placed[3][0] - 3.0).abs() < 1e-9 && (placed[3][1] - 4.0).abs() < 1e-9);
        insert.at = Some([1.0, 1.0, 0.0]);
        let placed = insert.preview_placement().unwrap();
        assert!(
            (placed[3][0] - 1.0).abs() < 1e-9,
            "the point wins once given"
        );
    }

    #[test]
    fn a_block_cannot_be_inserted_into_itself_while_it_is_edited() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["block", "0,0,0", "Stick"]);
        let instance = doc.state().objects[0].id;
        doc.select(&[instance]);
        run(&mut doc, &["blockedit"]);
        assert!(doc.block_editing().is_some());
        let before = doc.state().objects.len();
        run(&mut doc, &["insert", "Stick", "5,0,0", "", ""]);
        assert_eq!(doc.state().objects.len(), before, "nothing was placed");
        assert_eq!(doc.definitions().len(), 1);
    }

    #[test]
    fn insert_reads_a_curva_file_as_a_block() {
        let folder = std::env::temp_dir().join(format!("curva-insert-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("part.curva");
        let mut part = Document::default();
        part.add(Curve::line([0.0; 3], [3.0, 0.0, 0.0]).unwrap());
        part.save(&path).unwrap();
        let mut doc = Document::default();
        run(
            &mut doc,
            &["insert", "Linked", path.to_str().unwrap(), "0,0,0", "", ""],
        );
        assert_eq!(doc.definitions().len(), 1);
        assert_eq!(doc.definitions()[0].linked.as_deref(), path.to_str());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}

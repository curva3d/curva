//! `Explode`, as in Rhino: breaks joined curves and polylines back into separate curves, a
//! polysurface into its faces (#850), and a
//! mesh into its pieces that share no point (#414). An OPO object (a wall, slab, door or window)
//! becomes plain solids, one per part of its built copy; a wall takes its hosted doors and windows
//! along, since they cannot stand without it.

use crate::Message;
use crate::recipe::{Context, Derived, Edit, Made, Recipe, StepDef, Value};
use curva_architecture::walls::WALL_TYPE;
use curva_document::{Document, Shape};

/// The recipe.
#[derive(Default)]
pub struct Explode;

impl Recipe for Explode {
    const NAME: &'static str = "explode";

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.explode.objects")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(chosen)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let mut made = Made::default();
        let mut opo_count = 0;
        let mut missing = 0;
        for object in &cx.doc.state().objects {
            if !chosen.contains(&object.id) || made.remove.contains(&object.id) {
                continue;
            }
            // An OPO object opens into the plain solids of its built copy, placed as it stands. A
            // wall takes its hosted openings along, unless they were opened already.
            if let Shape::Opo(opo) = &object.shape {
                if opo_apart(cx.doc, object.id, &mut made) {
                    opo_count += 1;
                    if opo.opo_type == WALL_TYPE {
                        for opening in cx.doc.hosted_by(object.id) {
                            if !made.remove.contains(&opening)
                                && opo_apart(cx.doc, opening, &mut made)
                            {
                                opo_count += 1;
                            }
                        }
                    }
                }
                continue;
            }
            // An instance opens into its definition's objects, placed (one level), as in Rhino.
            if let Some(instance) = object.shape.as_instance() {
                let Some(definition) = cx
                    .doc
                    .definitions()
                    .iter()
                    .find(|d| d.id == instance.definition)
                else {
                    // A block with no definition stays as it is, and is counted.
                    missing += 1;
                    continue;
                };
                made.remove.push(object.id);
                for part in &definition.objects {
                    if let Some(shape) =
                        curva_document::blocks::shape_placed(&part.shape, &instance.placement)
                    {
                        made.derived.push(Derived {
                            shape,
                            from: object.id,
                            history: None,
                        });
                    }
                }
                continue;
            }
            // A mesh comes apart into its pieces that share no point; one of a single piece
            // stays as it is, as in Rhino (#414).
            if let Shape::Mesh(mesh) = &object.shape {
                let pieces = mesh.pieces();
                if pieces.len() > 1 {
                    made.remove.push(object.id);
                    made.derived.extend(pieces.into_iter().map(|piece| Derived {
                        shape: Shape::Mesh(piece),
                        from: object.id,
                        history: None,
                    }));
                }
                continue;
            }
            if let Shape::Body(body) = &object.shape {
                faces_apart(object.id, body, &mut made)?;
                continue;
            }
            let Some(parts) = object.curve().and_then(curva_kernel::Curve::exploded) else {
                continue;
            };
            made.remove.push(object.id);
            made.derived.extend(parts.into_iter().map(|part| Derived {
                shape: Shape::Curve(part),
                from: object.id,
                history: None,
            }));
        }
        if made.remove.is_empty() {
            return Err(Message::new("error.nothing_to_explode"));
        }
        made.edits.push(Edit::SelectPieces);
        made.message = Some(if missing > 0 {
            Message::with(
                "done.explode_missing",
                vec![made.derived.len().to_string(), missing.to_string()],
            )
        } else if opo_count > 0 {
            Message::with(
                "done.explode.solids",
                vec![opo_count.to_string(), made.derived.len().to_string()],
            )
            )
        } else {
            Message::with("done.explode", vec![made.derived.len().to_string()])
        });
        Ok(made)
    }
}

/// Takes an OPO object apart into the plain solids of its built copy, one per part, each placed as
/// the object stands. Returns false when the object has no built copy yet, so nothing is taken.
fn opo_apart(doc: &Document, id: u64, made: &mut Made) -> bool {
    let Some(object) = doc.opo_object(id) else {
        return false;
    };
    let Some(built) = object.built else {
        return false;
    };
    let Some(definition) = doc.definitions().iter().find(|d| d.id == built) else {
        return false;
    };
    made.remove.push(id);
    for part in &definition.objects {
        if let Some(shape) = curva_document::blocks::shape_placed(&part.shape, &object.placement) {
            made.derived.push(Derived {
                shape,
                from: id,
                history: None,
            });
        }
    }
    true
}

/// A polysurface apart into its faces, each a surface of its own; a surface of one face stays
/// as it is, as in Rhino (#850).
fn faces_apart(id: u64, body: &curva_kernel::Body, made: &mut Made) -> Result<(), Message> {
    // A face count that cannot be read is an error, not a polysurface left whole without a word.
    let count = body
        .face_count()
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    if count < 2 {
        return Ok(());
    }
    let faces = (0..count)
        .map(|face| body.faces_only(&[face]))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
    made.remove.push(id);
    made.derived.extend(faces.into_iter().map(|face| Derived {
        shape: Shape::Body(face),
        from: id,
        history: None,
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::Curve;

    fn selected(curve: Curve) -> Document {
        let mut doc = Document::default();
        let id = doc.add(curve);
        doc.select(&[id]);
        doc
    }

    #[test]
    fn a_polyline_becomes_separate_lines() {
        let points = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
        let mut doc = selected(Curve::polyline(points, false).unwrap());
        run(&mut doc, &["explode"]);
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn it_is_one_undo_step() {
        let points = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
        let mut doc = selected(Curve::polyline(points, false).unwrap());
        run(&mut doc, &["explode", "undo"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    /// The ids of the objects in the model and of those selected, each sorted.
    fn model_and_selection(doc: &Document) -> (Vec<u64>, Vec<u64>) {
        let mut all: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut chosen = doc.selection();
        all.sort_unstable();
        chosen.sort_unstable();
        (all, chosen)
    }

    #[test]
    fn a_polylines_pieces_are_left_selected_as_in_rhino() {
        // Measured in Rhino 8 (curva3d/curva#869, #1295): Explode leaves its pieces selected.
        let points = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
        let mut doc = selected(Curve::polyline(points, false).unwrap());
        run(&mut doc, &["explode"]);
        let (all, chosen) = model_and_selection(&doc);
        assert_eq!(all.len(), 2);
        assert_eq!(chosen, all);
    }

    #[test]
    fn a_polysurfaces_faces_are_left_selected() {
        let mut doc = Document::default();
        let cube = curva_kernel::Body::cuboid([0.0; 3], [2.0, 3.0, 4.0]).unwrap();
        let id = doc.add_shape(curva_document::Shape::Body(cube));
        doc.select(&[id]);
        run(&mut doc, &["explode"]);
        let (all, chosen) = model_and_selection(&doc);
        assert_eq!(all.len(), 6);
        assert_eq!(chosen, all);
    }

    #[test]
    fn pieces_of_an_object_picked_in_the_command_are_left_selected_and_others_are_not() {
        let mut doc = Document::default();
        let points = vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]];
        let id = doc.add(Curve::polyline(points, false).unwrap());
        let other = doc.add(Curve::line([5.0, 0.0, 0.0], [6.0, 0.0, 0.0]).unwrap());
        let mut processor = run(&mut doc, &["explode"]);
        doc.select(&[id]);
        processor.submit(&mut doc, "");
        assert!(!processor.is_running());
        let (all, chosen) = model_and_selection(&doc);
        assert_eq!(all.len(), 3);
        let pieces: Vec<u64> = all.into_iter().filter(|o| *o != other).collect();
        assert_eq!(chosen, pieces);
    }

    #[test]
    fn a_single_curve_stays_as_it_is() {
        let mut doc = selected(Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let processor = run(&mut doc, &["explode"]);
        assert_eq!(doc.state().objects.len(), 1);
        assert!(!processor.is_running());
    }
}

#[cfg(test)]
mod opo_tests {
    use crate::commands::run;
    use curva_architecture::doors::DOOR_TYPE;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::{Document, Shape, Unit};

    /// A wall of length `end` from the origin, with one door at `door`, both in the document's
    /// unit; the wall is selected. Returns the document and the wall's id.
    fn wall_with_door(unit: Unit, end: &str, door: &str) -> (Document, u64) {
        let mut doc = Document::default();
        doc.set_unit(unit, false);
        run(&mut doc, &["wall", "0,0", end, ""]);
        let wall = doc
            .state()
            .objects
            .iter()
            .find(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == WALL_TYPE))
            .map(|o| o.id)
            .expect("a wall");
        run(&mut doc, &["door", door]);
        doc.select(&[wall]);
        (doc, wall)
    }

    fn is_opo(shape: &Shape) -> bool {
        matches!(shape, Shape::Opo(_))
    }

    /// Exploding a wall with a door leaves plain solids only, none of them on another layer or
    /// with another name or colour than the wall had, in either unit.
    fn explode_keeps_the_look(unit: Unit, end: &str, door: &str) {
        let (mut doc, wall) = wall_with_door(unit, end, door);
        let (layer, name, colour) = {
            let w = doc
                .state()
                .objects
                .iter()
                .find(|o| o.id == wall)
                .expect("the wall");
            (w.layer, w.name.clone(), w.colour)
        };
        run(&mut doc, &["explode"]);
        assert!(
            doc.state().objects.iter().all(|o| !is_opo(&o.shape)),
            "no OPO object is left"
        );
        let solids: Vec<_> = doc.state().objects.iter().collect();
        assert!(!solids.is_empty(), "the wall became solids");
        for o in solids {
            assert_eq!(o.layer, layer, "solid on the wall's layer");
            assert_eq!(o.name, name, "solid keeps the wall's name");
            assert_eq!(o.colour, colour, "solid keeps the wall's colour");
        }
    }

    #[test]
    fn exploding_a_wall_with_a_door_keeps_the_look_in_millimetres() {
        explode_keeps_the_look(Unit::Millimetres, "4000,0", "1500,0");
    }

    #[test]
    fn exploding_a_wall_with_a_door_keeps_the_look_in_metres() {
        explode_keeps_the_look(Unit::Metres, "4,0", "1.5,0");
    }

    #[test]
    fn exploding_a_wall_with_a_door_is_one_undo_step() {
        let (mut doc, _wall) = wall_with_door(Unit::Millimetres, "4000,0", "1500,0");
        let before = doc.state().objects.len();
        run(&mut doc, &["explode", "undo"]);
        assert_eq!(
            doc.state().objects.len(),
            before,
            "one undo brings the wall and door back"
        );
        assert_eq!(
            doc.state()
                .objects
                .iter()
                .filter(|o| is_opo(&o.shape))
                .count(),
            2,
            "the wall and the door are both OPO objects again"
        );
    }
}

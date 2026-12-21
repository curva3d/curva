//! Commands that change objects already in the model (VisualARQ's `vaWallReverse`, `vaFlip`,
//! `vaSlabAdd`, `vaSlabSubtract`). Spec `docs/specs/architecture-editing.md`.

use super::slab::ring;
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::doors::is_opening;
use curva_architecture::editing::{Floor, add_boundary, floor_of, subtract_boundary};
use curva_architecture::slabs::{self, SLAB_TYPE};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;

/// `WallReverse`: the picked walls run the other way, their sides swapping; doors and windows stay
/// where they are in the building.
#[derive(Default)]
pub struct WallReverse;

impl Recipe for WallReverse {
    const NAME: &'static str = "wallreverse";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.wallreverse.walls").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let walls: Vec<u64> = objects(cx, 0)
            .iter()
            .copied()
            .filter(|&id| {
                cx.doc
                    .opo_object(id)
                    .is_some_and(|o| o.opo_type == WALL_TYPE)
            })
            .collect();
        if walls.is_empty() {
            return Err(Message::new("error.wallreverse.not_wall"));
        }
        let count = walls.len().to_string();
        Ok(Made {
            edits: walls.into_iter().map(Edit::WallReverse).collect(),
            message: Some(Message::with("done.wallreverse", vec![count])),
            ..Made::default()
        })
    }
}

/// `Flip`: walls reverse as `WallReverse` does; doors and windows open to their wall's other side.
#[derive(Default)]
pub struct Flip;

impl Recipe for Flip {
    const NAME: &'static str = "flip";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.flip.objects").at_least(1)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut edits = Vec::new();
        for &id in objects(cx, 0) {
            let Some(object) = cx.doc.opo_object(id) else {
                continue;
            };
            if object.opo_type == WALL_TYPE {
                edits.push(Edit::WallReverse(id));
            } else if is_opening(&object.opo_type) && object.host.is_some() {
                edits.push(Edit::FlipOpening(id));
            }
        }
        if edits.is_empty() {
            return Err(Message::new("error.flip.nothing"));
        }
        let count = edits.len().to_string();
        Ok(Made {
            edits,
            message: Some(Message::with("done.flip", vec![count])),
            ..Made::default()
        })
    }
}

/// `SlabAdd`: pick slabs, then closed polylines; each slab takes the polylines into its outline.
#[derive(Default)]
pub struct SlabAdd;

/// `SlabSubtract`: pick slabs, then closed polylines; each slab loses what they cover, seen from
/// above. A polyline inside a slab is a hole.
#[derive(Default)]
pub struct SlabSubtract;

impl Recipe for SlabAdd {
    const NAME: &'static str = "slabadd";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        slab_steps("prompt.slabadd.slabs", "prompt.slabadd.curves")
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        reshape(cx, true)
    }
}

impl Recipe for SlabSubtract {
    const NAME: &'static str = "slabsubtract";
    const OPTIONS: &'static [OptionDef] = &[];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        slab_steps("prompt.slabsubtract.slabs", "prompt.slabsubtract.curves")
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        reshape(cx, false)
    }
}

fn slab_steps(slabs: &'static str, curves: &'static str) -> Vec<StepDef> {
    vec![
        StepDef::objects(slabs).at_least(1),
        StepDef::objects(curves).curves().at_least(1),
    ]
}

/// Applies each boundary in turn to each picked slab; the first floor left stays the slab, any
/// others are new slabs like it, and a slab with nothing left is removed.
fn reshape(cx: &Context<'_>, add: bool) -> Result<Made, Message> {
    let slab_ids: Vec<u64> = objects(cx, 0)
        .iter()
        .copied()
        .filter(|&id| {
            cx.doc
                .opo_object(id)
                .is_some_and(|o| o.opo_type == SLAB_TYPE)
        })
        .collect();
    if slab_ids.is_empty() {
        return Err(Message::new("error.slabedit.not_slab"));
    }
    let mut rings = Vec::new();
    for &id in objects(cx, 1) {
        let ring = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .and_then(ring);
        rings.push(ring.ok_or_else(|| Message::new("error.slab.closed"))?);
    }
    let mut made = Made::default();
    for id in slab_ids {
        let Some(base) = cx.doc.opo_object(id) else {
            continue;
        };
        let Some(start) = floor_of(cx.doc, id) else {
            continue;
        };
        let mut floors: Vec<Floor> = vec![start];
        for boundary in &rings {
            floors = floors
                .iter()
                .flat_map(|floor| {
                    if add {
                        add_boundary(floor, boundary)
                    } else {
                        subtract_boundary(floor, boundary)
                    }
                })
                .collect();
        }
        let Some((first, rest)) = floors.split_first() else {
            made.remove.push(id);
            continue;
        };
        for (n, floor) in std::iter::once(first).chain(rest).enumerate() {
            let mut object = base.clone();
            object.inputs.retain(|key, _| !key.starts_with("hole "));
            object
                .inputs
                .insert(slabs::BOUNDARY.to_owned(), floor.0.clone());
            for (h, hole) in floor.1.iter().enumerate() {
                object.inputs.insert(slabs::hole(h), hole.clone());
            }
            if n == 0 {
                made.replace.push((id, Shape::Opo(object)));
            } else {
                object.built = None;
                made.add.push(Shape::Opo(object));
            }
        }
    }
    made.message = Some(Message::new("done.slabedit"));
    Ok(made)
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::walls::WALL_TYPE;
    use curva_document::Document;
    use curva_document::opo::{Host, OpoObject, PATH};
    use curva_kernel::Curve;

    fn wall(doc: &mut Document) -> u64 {
        doc.add_opo(
            OpoObject::new(WALL_TYPE).with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]),
        )
    }

    fn pick(doc: &mut Document, command: &str, first: &[u64], second: &[u64]) {
        let mut processor = crate::Processor::default();
        processor.submit(doc, command);
        doc.select(first);
        processor.submit(doc, "");
        if !second.is_empty() {
            doc.select(second);
            processor.submit(doc, "");
        }
    }

    #[test]
    fn wall_reverse_turns_the_path_and_keeps_doors_in_place() {
        let mut doc = Document::default();
        let wall = wall(&mut doc);
        let mut door = OpoObject::new(curva_architecture::doors::DOOR_TYPE);
        door.host = Some(Host::new(wall, 1000.0));
        let door = doc.add_opo(door);
        pick(&mut doc, "wallreverse", &[wall], &[]);
        let path = doc.opo_object(wall).unwrap().inputs[PATH].clone();
        assert_eq!(path, vec![[5000.0, 0.0, 0.0], [0.0, 0.0, 0.0]]);
        let host = doc.opo_object(door).unwrap().host.unwrap();
        assert_eq!(host.distance, 4000.0);
        assert!(host.hinge_flipped && host.swing_flipped);
        pick(&mut doc, "wallreverse", &[wall], &[]);
        let host = doc.opo_object(door).unwrap().host.unwrap();
        assert_eq!(host.distance, 1000.0);
        assert!(!host.hinge_flipped && !host.swing_flipped);
    }

    #[test]
    fn flip_turns_a_door_to_its_other_side() {
        let mut doc = Document::default();
        let wall = wall(&mut doc);
        let mut door = OpoObject::new(curva_architecture::doors::DOOR_TYPE);
        door.host = Some(Host::new(wall, 1000.0));
        let door = doc.add_opo(door);
        pick(&mut doc, "flip", &[door], &[]);
        assert!(doc.opo_object(door).unwrap().host.unwrap().swing_flipped);
    }

    fn rect(doc: &mut Document, a: &str, b: &str) -> u64 {
        run(doc, &["rectangle", a, b]);
        doc.state().objects.last().unwrap().id
    }

    fn slab(doc: &mut Document) -> u64 {
        run(doc, &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""]);
        doc.state().objects.last().unwrap().id
    }

    #[test]
    fn slab_subtract_inside_makes_a_hole_and_add_grows_the_outline() {
        let mut doc = Document::default();
        let slab = slab(&mut doc);
        let hole = rect(&mut doc, "1000,1000", "2000,2000");
        pick(&mut doc, "slabsubtract", &[slab], &[hole]);
        let object = doc.opo_object(slab).unwrap();
        assert_eq!(object.inputs["hole 0"].len(), 4);
        assert!(doc.opo_object(slab).is_some());
        let more = rect(&mut doc, "5000,0", "8000,4000");
        pick(&mut doc, "slabadd", &[slab], &[more]);
        let object = doc.opo_object(slab).unwrap();
        let xs: Vec<f64> = object.inputs["boundary"].iter().map(|p| p[0]).collect();
        assert!(xs.iter().any(|&x| x == 8000.0));
    }

    #[test]
    fn a_curve_that_is_no_closed_polyline_is_refused() {
        let mut doc = Document::default();
        let slab = slab(&mut doc);
        let line = doc.add(Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [1.0, 0.0, 0.0],
        });
        pick(&mut doc, "slabadd", &[slab], &[line]);
        assert_eq!(doc.opo_object(slab).unwrap().inputs["boundary"].len(), 4);
    }
}

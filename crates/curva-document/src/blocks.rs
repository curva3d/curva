//! Blocks (spec `docs/specs/blocks.md`): named definitions of objects, and instances that place a
//! definition with a placement. A definition is embedded in the model, or linked to another file
//! that the application reads.

use crate::{Document, Object, Shape};
use curva_kernel::{Point, Similarity};
use serde::{Deserialize, Serialize};

/// A placement: rows are the images of x, y and z, then the move (the engine's convention).
pub type Placement = [[f64; 4]; 4];

/// The placement that changes nothing.
pub const PLACED_AS_IS: Placement = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// A placed copy of a block definition.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instance {
    /// The definition it draws.
    pub definition: u64,
    /// Where and how it is placed.
    pub placement: Placement,
}

/// A named group of objects placed by instances.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockDefinition {
    /// Identifies it.
    pub id: u64,
    /// Its name.
    pub name: String,
    /// Its objects, with their base point at the origin.
    pub objects: Vec<Object>,
    /// The file it is read from, for a linked definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked: Option<String>,
    /// For a built copy of OPO objects (`opo`): the key it is kept under. Such definitions are
    /// the document's own, left out of the block lists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opo: Option<String>,
    /// Its description, as a drawing or a 3dm file keeps it; empty when there is none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The plan data of a built copy of OPO objects (#987), saved with it. Older files have none
    /// and get it at their first rebuild.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::plan::PlanData>,
}

/// A point placed.
#[must_use]
pub fn placed(p: Point, m: &Placement) -> Point {
    std::array::from_fn(|j| p[0] * m[0][j] + p[1] * m[1][j] + p[2] * m[2][j] + m[3][j])
}

/// `first` then `then`.
#[must_use]
pub fn followed_by(first: &Placement, then: &Placement) -> Placement {
    let mut out = [[0.0; 4]; 4];
    for (i, row) in out.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| first[i][k] * then[k][j]).sum();
        }
    }
    out
}

/// A placement that moves by `by`.
#[must_use]
pub fn moved_by(by: Point) -> Placement {
    let mut m = PLACED_AS_IS;
    m[3] = [by[0], by[1], by[2], 1.0];
    m
}

/// A placement that stretches by `factor` along `axis` (of length 1) from `origin`, as Scale1D
/// does: what lies on the plane through `origin` across `axis` stays put.
#[must_use]
pub fn stretched_by(origin: Point, axis: Point, factor: f64) -> Placement {
    let mut m = PLACED_AS_IS;
    for (i, row) in m.iter_mut().take(3).enumerate() {
        for (j, cell) in row.iter_mut().take(3).enumerate() {
            *cell += (factor - 1.0) * axis[i] * axis[j];
        }
    }
    let shift = (1.0 - factor) * (0..3).map(|k| origin[k] * axis[k]).sum::<f64>();
    m[3] = [shift * axis[0], shift * axis[1], shift * axis[2], 1.0];
    m
}

/// A placement from a turn, mirror or resize.
#[must_use]
pub fn of_similarity(change: &Similarity) -> Placement {
    let origin = change.point([0.0; 3]);
    let image = |axis: Point| -> [f64; 4] {
        let p = change.point(axis);
        [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2], 0.0]
    };
    [
        image([1.0, 0.0, 0.0]),
        image([0.0, 1.0, 0.0]),
        image([0.0, 0.0, 1.0]),
        [origin[0], origin[1], origin[2], 1.0],
    ]
}

/// The inverse of an affine placement, if it has one.
#[must_use]
pub fn inverse(m: &Placement) -> Option<Placement> {
    let a = [
        [m[0][0], m[0][1], m[0][2]],
        [m[1][0], m[1][1], m[1][2]],
        [m[2][0], m[2][1], m[2][2]],
    ];
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-15 {
        return None;
    }
    let c =
        |r1: usize, c1: usize, r2: usize, c2: usize| a[r1][c1] * a[r2][c2] - a[r1][c2] * a[r2][c1];
    let inv = [
        [
            c(1, 1, 2, 2) / det,
            -c(0, 1, 2, 2) / det,
            c(0, 1, 1, 2) / det,
        ],
        [
            -c(1, 0, 2, 2) / det,
            c(0, 0, 2, 2) / det,
            -c(0, 0, 1, 2) / det,
        ],
        [
            c(1, 0, 2, 1) / det,
            -c(0, 0, 2, 1) / det,
            c(0, 0, 1, 1) / det,
        ],
    ];
    let t = [m[3][0], m[3][1], m[3][2]];
    let it: [f64; 3] =
        std::array::from_fn(|j| -(t[0] * inv[0][j] + t[1] * inv[1][j] + t[2] * inv[2][j]));
    Some([
        [inv[0][0], inv[0][1], inv[0][2], 0.0],
        [inv[1][0], inv[1][1], inv[1][2], 0.0],
        [inv[2][0], inv[2][1], inv[2][2], 0.0],
        [it[0], it[1], it[2], 1.0],
    ])
}

/// A shape placed by an affine placement. A curve keeps its kind where Rhino keeps it (see
/// `Curve::mapped_affine_keeping_kind`).
#[must_use]
pub fn shape_placed(shape: &Shape, m: &Placement) -> Option<Shape> {
    Some(match shape {
        Shape::Curve(c) => Shape::Curve(c.mapped_affine_keeping_kind(*m).ok()?),
        Shape::Body(b) => Shape::Body(b.transformed(*m).ok()?),
        Shape::Instance(i) => Shape::Instance(Instance {
            definition: i.definition,
            placement: followed_by(&i.placement, m),
        }),
        Shape::Annotation(annotation) => Shape::Annotation(annotation.placed(m)),
        Shape::Mesh(mesh) => Shape::Mesh(mesh.transformed(*m)),
        Shape::SubD(subd) => Shape::SubD(subd.transformed(*m)),
        Shape::Opo(opo) => Shape::Opo(opo.placed(m)),
    })
}

/// How deep instances may nest before drawing stops, in case of a loop.
const DEEPEST: usize = 16;

impl Document {
    /// The block definitions.
    #[must_use]
    pub fn definitions(&self) -> &[BlockDefinition] {
        &self.state.blocks
    }

    /// The blocks to list: every definition but the built copies of OPO objects, which are the
    /// document's own.
    pub fn listed_definitions(&self) -> impl Iterator<Item = &BlockDefinition> {
        self.state.blocks.iter().filter(|d| d.opo.is_none())
    }

    /// The definition with this name, ignoring case.
    #[must_use]
    pub fn definition_named(&self, name: &str) -> Option<&BlockDefinition> {
        self.state
            .blocks
            .iter()
            .find(|d| d.opo.is_none() && d.name.eq_ignore_ascii_case(name))
    }

    /// The instances of a definition, at the top of the model.
    #[must_use]
    pub fn instances_of(&self, definition: u64) -> Vec<u64> {
        self.state
            .objects
            .iter()
            .filter(|o| matches!(&o.shape, Shape::Instance(i) if i.definition == definition))
            .map(|o| o.id)
            .collect()
    }

    /// Makes a definition from objects, with `base` as its base point: the objects leave the
    /// model and one instance takes their place. Returns the definition's and the instance's ids.
    pub fn define_block(&mut self, name: String, base: Point, ids: &[u64]) -> (u64, u64) {
        let to_origin = moved_by([-base[0], -base[1], -base[2]]);
        let mut objects: Vec<Object> = self
            .state
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .map(|o| Object::clone(o))
            .collect();
        for object in &mut objects {
            if let Some(shape) = shape_placed(&object.shape, &to_origin) {
                object.shape = shape;
            }
            object.group = None;
        }
        let layer = objects
            .first()
            .map_or(self.state.current_layer, |o| o.layer);
        self.remove(ids);
        let id = self.state.next_block;
        self.state.next_block += 1;
        self.state.blocks.push(BlockDefinition {
            id,
            name,
            objects,
            linked: None,
            opo: None,
            description: String::new(),
            plan: None,
        });
        let instance = self.add_shape_on(
            Shape::Instance(Instance {
                definition: id,
                placement: moved_by(base),
            }),
            Some(layer),
        );
        (id, instance)
    }

    /// Adds a definition from objects already at their base (a file read for Insert).
    pub fn add_definition(
        &mut self,
        name: String,
        objects: Vec<Object>,
        linked: Option<String>,
    ) -> u64 {
        let id = self.state.next_block;
        self.state.next_block += 1;
        self.state.blocks.push(BlockDefinition {
            id,
            name,
            objects,
            linked,
            opo: None,
            description: String::new(),
            plan: None,
        });
        id
    }

    /// Sets the description a definition keeps (empty for none).
    pub fn set_block_description(&mut self, definition: u64, description: String) {
        if let Some(block) = self.state.blocks.iter_mut().find(|b| b.id == definition) {
            block.description = description;
        }
    }

    /// Places an instance of a definition.
    pub fn insert_block(&mut self, definition: u64, placement: Placement) -> u64 {
        self.add_shape(Shape::Instance(Instance {
            definition,
            placement,
        }))
    }

    /// Whether `inner` is `outer` or used inside it, at any depth: placing `inner` in `outer`
    /// would then draw it inside itself.
    #[must_use]
    pub fn block_contains(&self, outer: u64, inner: u64) -> bool {
        fn visit(doc: &Document, at: u64, wanted: u64, depth: usize) -> bool {
            if at == wanted {
                return true;
            }
            if depth > DEEPEST {
                return true;
            }
            doc.state
                .blocks
                .iter()
                .find(|d| d.id == at)
                .is_some_and(|d| {
                    d.objects.iter().any(|o| match &o.shape {
                        Shape::Instance(i) => visit(doc, i.definition, wanted, depth + 1),
                        _ => false,
                    })
                })
        }
        visit(self, outer, inner, 0)
    }

    /// The plain shapes an instance draws, placed, nested instances opened, each with the layer
    /// of the definition object it comes from.
    #[must_use]
    pub fn instance_shapes(&self, instance: &Instance) -> Vec<(Shape, u64)> {
        self.state.instance_shapes(instance)
    }
}

impl crate::State {
    /// The plain shapes an instance draws, placed, nested instances opened, each with the layer
    /// of the definition object it comes from.
    #[must_use]
    pub fn instance_shapes(&self, instance: &Instance) -> Vec<(Shape, u64)> {
        fn open(
            state: &crate::State,
            instance: &Instance,
            depth: usize,
            out: &mut Vec<(Shape, u64)>,
        ) {
            if depth > DEEPEST {
                return;
            }
            let Some(definition) = state.blocks.iter().find(|d| d.id == instance.definition) else {
                return;
            };
            for object in &definition.objects {
                match &object.shape {
                    Shape::Instance(inner) => {
                        let placed = Instance {
                            definition: inner.definition,
                            placement: followed_by(&inner.placement, &instance.placement),
                        };
                        open(state, &placed, depth + 1, out);
                    }
                    Shape::Opo(inner) => {
                        if let Some(inner) = inner.instance() {
                            let placed = Instance {
                                definition: inner.definition,
                                placement: followed_by(&inner.placement, &instance.placement),
                            };
                            open(state, &placed, depth + 1, out);
                        }
                    }
                    shape => {
                        if let Some(placed) = shape_placed(shape, &instance.placement) {
                            out.push((placed, object.layer));
                        }
                    }
                }
            }
        }
        let mut out = Vec::new();
        open(self, instance, 0, &mut out);
        out
    }
}

impl Document {
    /// Replaces instances by the objects of their definitions, placed (one level). Returns the
    /// new objects.
    pub fn explode_instances(&mut self, ids: &[u64]) -> Vec<u64> {
        let found: Vec<(u64, Instance, u64)> = self
            .state
            .objects
            .iter()
            .filter(|o| ids.contains(&o.id))
            .filter_map(|o| match &o.shape {
                Shape::Instance(i) => Some((o.id, *i, o.layer)),
                // An OPO object explodes into its built copy's plain solids and curves.
                Shape::Opo(opo) => opo.instance().map(|i| (o.id, i, o.layer)),
                _ => None,
            })
            .collect();
        let mut added = Vec::new();
        for (id, instance, layer) in found {
            let Some(definition) = self
                .state
                .blocks
                .iter()
                .find(|d| d.id == instance.definition)
                .cloned()
            else {
                continue;
            };
            // An instance with a part that cannot be placed stays as it is, rather than losing the
            // part; the command counts only the instances that were exploded.
            let placed: Option<Vec<(Shape, u64)>> = definition
                .objects
                .iter()
                .map(|o| shape_placed(&o.shape, &instance.placement).map(|s| (s, o.layer)))
                .collect();
            let Some(placed) = placed else {
                continue;
            };
            self.remove(&[id]);
            for (shape, part_layer) in placed {
                added.push(self.add_shape_on(shape, Some(part_layer).or(Some(layer))));
            }
        }
        added
    }

    /// Points instances at another definition.
    pub fn replace_definition(&mut self, ids: &[u64], definition: u64) -> usize {
        let mut count = 0;
        for object in &mut self.state.objects {
            if ids.contains(&object.id)
                && let Shape::Instance(i) = &mut std::sync::Arc::make_mut(object).shape
            {
                i.definition = definition;
                count += 1;
            }
        }
        count
    }

    /// Renames a definition.
    pub fn rename_definition(&mut self, definition: u64, name: String) {
        if let Some(d) = self.state.blocks.iter_mut().find(|d| d.id == definition) {
            d.name = name;
        }
    }

    /// Deletes a definition no instance uses (anywhere); returns whether it went.
    pub fn delete_definition(&mut self, definition: u64) -> bool {
        let used = !self.instances_of(definition).is_empty()
            || self.state.blocks.iter().any(|d| {
                d.objects
                    .iter()
                    .any(|o| matches!(&o.shape, Shape::Instance(i) if i.definition == definition))
            });
        if used {
            return false;
        }
        self.state.blocks.retain(|d| d.id != definition);
        true
    }

    /// A definition's objects replaced, as when its linked file changed.
    pub fn set_definition_objects(&mut self, definition: u64, objects: Vec<Object>) {
        if let Some(d) = self.state.blocks.iter_mut().find(|d| d.id == definition) {
            d.objects = objects;
        }
    }

    /// A linked definition made embedded: it keeps its objects and forgets its file.
    pub fn embed_definition(&mut self, definition: u64) {
        if let Some(d) = self.state.blocks.iter_mut().find(|d| d.id == definition) {
            d.linked = None;
        }
    }

    /// Opens a definition for editing in place: its objects come into the model, placed as
    /// `instance` places them, and its instances hide. Returns the objects to edit. Refused, with
    /// the message key, when the instance or its definition is missing, or a part cannot be
    /// placed; nothing changes then, since saving the edit would otherwise drop the part from the
    /// definition.
    pub fn start_block_edit(&mut self, instance: u64) -> Result<Vec<u64>, &'static str> {
        let (definition, placement) = self
            .state
            .objects
            .iter()
            .find(|o| o.id == instance)
            .and_then(|o| match &o.shape {
                Shape::Instance(i) => Some((i.definition, i.placement)),
                _ => None,
            })
            .ok_or("error.not_instance")?;
        let objects = self
            .state
            .blocks
            .iter()
            .find(|d| d.id == definition)
            .ok_or("error.not_instance")?
            .objects
            .clone();
        let placed: Vec<(Shape, u64)> = objects
            .iter()
            .map(|o| shape_placed(&o.shape, &placement).map(|s| (s, o.layer)))
            .collect::<Option<_>>()
            .ok_or("error.blockedit.unplaced")?;
        let instances = self.instances_of(definition);
        // Instances the user had hidden stay hidden when the edit ends.
        let already_hidden: Vec<u64> = self
            .state
            .objects
            .iter()
            .filter(|o| instances.contains(&o.id) && o.hidden)
            .map(|o| o.id)
            .collect();
        for object in &mut self.state.objects {
            if instances.contains(&object.id) {
                std::sync::Arc::make_mut(object).hidden = true;
            }
        }
        let added: Vec<u64> = placed
            .into_iter()
            .map(|(shape, layer)| self.add_shape_on(shape, Some(layer)))
            .collect();
        self.state.block_edit = Some(BlockEdit {
            definition,
            placement,
            objects: added.clone(),
            already_hidden,
        });
        Ok(added)
    }

    /// Saves the definition being edited from the objects being edited (and any added to the
    /// edit since), and shows its instances again.
    pub fn finish_block_edit(&mut self) -> Option<u64> {
        let edit = self.state.block_edit.take()?;
        // Until every object is placed back, nothing changes: a part that cannot be placed keeps
        // the edit open, rather than being dropped from the definition.
        let Some(back) = inverse(&edit.placement) else {
            self.state.block_edit = Some(edit);
            return None;
        };
        let mut objects: Vec<Object> = Vec::new();
        for o in self
            .state
            .objects
            .iter()
            .filter(|o| edit.objects.contains(&o.id))
        {
            let mut placed = Object::clone(o);
            let Some(shape) = shape_placed(&o.shape, &back) else {
                self.state.block_edit = Some(edit.clone());
                return None;
            };
            placed.shape = shape;
            objects.push(placed);
        }
        self.remove(&edit.objects);
        self.set_definition_objects(edit.definition, objects);
        let instances = self.instances_of(edit.definition);
        for object in &mut self.state.objects {
            if instances.contains(&object.id) && !edit.already_hidden.contains(&object.id) {
                std::sync::Arc::make_mut(object).hidden = false;
            }
        }
        Some(edit.definition)
    }

    /// Whether a block is being edited in place.
    #[must_use]
    pub fn block_editing(&self) -> Option<&BlockEdit> {
        self.state.block_edit.as_ref()
    }

    /// Whether the block being edited would, once saved, contain itself: one of its objects is
    /// an instance of a definition that is, or uses, the one being edited. Saving then would
    /// make the block draw itself, so the edit must stay open.
    #[must_use]
    pub fn block_edit_would_contain_itself(&self) -> bool {
        let Some(edit) = self.state.block_edit.as_ref() else {
            return false;
        };
        self.state.objects.iter().any(|o| {
            edit.objects.contains(&o.id)
                && matches!(&o.shape, Shape::Instance(i) if self.block_contains(i.definition, edit.definition))
        })
    }
}

/// A definition being edited in place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockEdit {
    /// The definition.
    pub definition: u64,
    /// The placement of the instance it is edited through.
    pub placement: Placement,
    /// The objects standing in for its own while it is edited.
    pub objects: Vec<u64>,
    /// The instances that were hidden before the edit began: they stay hidden after it.
    pub already_hidden: Vec<u64>,
}

#[cfg(test)]
mod tests {
    use super::{PLACED_AS_IS, Placement, moved_by};
    use crate::{Document, Shape};
    use curva_kernel::{Body, Curve};

    fn chair() -> (Document, Vec<u64>) {
        let mut doc = Document::default();
        let seat = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 0.2]).unwrap());
        let leg = doc.add(Curve::line([0.0; 3], [0.0, 0.0, -1.0]).unwrap());
        (doc, vec![seat, leg])
    }

    #[test]
    fn a_block_is_made_placed_and_exploded() {
        let (mut doc, ids) = chair();
        let (definition, first) = doc.define_block("Chair".to_owned(), [0.0; 3], &ids);
        assert_eq!(doc.state().objects.len(), 1);
        let second = doc.insert_block(definition, moved_by([5.0, 0.0, 0.0]));
        assert_eq!(doc.instances_of(definition), vec![first, second]);
        let Shape::Instance(i) = &doc.state().objects[1].shape else {
            panic!()
        };
        let shapes = doc.instance_shapes(i);
        assert_eq!(shapes.len(), 2);
        let (low, _) = shapes[0].0.body().unwrap().bounds().unwrap();
        assert!((low[0] - 5.0).abs() < 1e-9);
        let parts = doc.explode_instances(&[second]);
        assert_eq!(parts.len(), 2);
        assert!(
            !doc.delete_definition(definition),
            "still used by the first instance"
        );
    }

    #[test]
    fn editing_a_definition_changes_every_instance() {
        let (mut doc, ids) = chair();
        let (definition, first) = doc.define_block("Chair".to_owned(), [0.0; 3], &ids);
        let second = doc.insert_block(definition, moved_by([5.0, 0.0, 0.0]));
        let editing = doc.start_block_edit(second).unwrap();
        assert_eq!(editing.len(), 2);
        // Take the leg away while editing.
        let leg = editing
            .iter()
            .copied()
            .find(|id| {
                doc.state()
                    .objects
                    .iter()
                    .find(|o| o.id == *id)
                    .unwrap()
                    .curve()
                    .is_some()
            })
            .unwrap();
        doc.remove(&[leg]);
        doc.finish_block_edit();
        let Shape::Instance(i) = &doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == first)
            .unwrap()
            .shape
        else {
            panic!()
        };
        assert_eq!(doc.instance_shapes(i).len(), 1);
    }

    /// The kind of a shape, by name.
    fn kind(shape: &Shape) -> &'static str {
        match shape {
            Shape::Curve(Curve::Line { .. }) => "line",
            Shape::Curve(Curve::Polyline { .. }) => "polyline",
            Shape::Curve(Curve::Arc { .. }) => "arc",
            Shape::Curve(Curve::Circle { .. }) => "circle",
            Shape::Curve(Curve::Compound { .. }) => "joined",
            Shape::Curve(Curve::Nurbs { .. }) => "nurbs",
            _ => "other",
        }
    }

    fn shape_of(doc: &Document, id: u64) -> &Shape {
        &doc.state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .unwrap()
            .shape
    }

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= 1e-9 * y.abs().max(1.0))
    }

    /// A line, an open polyline, a quarter arc, a circle and a joined line and arc, placed far
    /// from the origin.
    fn five_kinds() -> (Document, Vec<u64>) {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([100.0, 100.0, 0.0], [102.0, 100.0, 0.0]).unwrap());
        let poly = doc.add(
            Curve::polyline(
                vec![
                    [100.0, 100.0, 0.0],
                    [103.0, 100.0, 0.0],
                    [103.0, 104.0, 0.0],
                ],
                false,
            )
            .unwrap(),
        );
        let arc = doc.add(
            Curve::arc(
                [100.0, 102.0, 0.0],
                [102.0, 102.0, 0.0],
                [100.0, 104.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
        );
        let circle = doc.add(Curve::circle([110.0, 100.0, 0.0], 3.0).unwrap());
        let joined = doc.add(
            Curve::compound(vec![
                Curve::line([120.0, 100.0, 0.0], [122.0, 100.0, 0.0]).unwrap(),
                Curve::arc(
                    [122.0, 102.0, 0.0],
                    [122.0, 100.0, 0.0],
                    [124.0, 102.0, 0.0],
                    [0.0, -1.0, 0.0],
                    [1.0, 0.0, 0.0],
                )
                .unwrap(),
            ])
            .unwrap(),
        );
        (doc, vec![line, poly, arc, circle, joined])
    }

    /// A quarter turn, a uniform scale by 2 and a move far from the origin: a similarity.
    const TURNED: Placement = [
        [0.0, 2.0, 0.0, 0.0],
        [-2.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 2.0, 0.0],
        [500.0, -300.0, 0.0, 1.0],
    ];

    /// A mirror across the XZ plane and a move.
    const MIRRORED: Placement = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, -1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [10.0, 20.0, 0.0, 1.0],
    ];

    #[test]
    fn a_block_keeps_the_kinds_of_its_curves_when_placed_and_exploded() {
        let (mut doc, ids) = five_kinds();
        let (definition, _) = doc.define_block("Five".to_owned(), [100.0, 100.0, 0.0], &ids);
        for placement in [TURNED, MIRRORED] {
            let instance = doc.insert_block(definition, placement);
            let Shape::Instance(i) = shape_of(&doc, instance) else {
                panic!("not an instance")
            };
            let mut names: Vec<&str> = doc
                .instance_shapes(i)
                .iter()
                .map(|(s, _)| kind(s))
                .collect();
            names.sort_unstable();
            assert_eq!(names, ["arc", "circle", "joined", "line", "polyline"]);
        }
        let turned = doc.instances_of(definition)[1];
        let parts = doc.explode_instances(&[turned]);
        let mut names: Vec<&str> = parts.iter().map(|id| kind(shape_of(&doc, *id))).collect();
        names.sort_unstable();
        assert_eq!(names, ["arc", "circle", "joined", "line", "polyline"]);
        let line = parts
            .iter()
            .map(|id| shape_of(&doc, *id))
            .find(|s| kind(s) == "line")
            .unwrap();
        let Shape::Curve(Curve::Line { start, end }) = line else {
            panic!("not a line")
        };
        assert!(close(*start, [500.0, -300.0, 0.0]));
        assert!(close(*end, [500.0, -296.0, 0.0]));
        let circle = parts
            .iter()
            .map(|id| shape_of(&doc, *id))
            .find(|s| kind(s) == "circle")
            .unwrap();
        let Shape::Curve(Curve::Circle { centre, radius, .. }) = circle else {
            panic!("not a circle")
        };
        assert!(close(*centre, [500.0, -280.0, 0.0]));
        assert!((radius - 6.0).abs() <= 1e-9 * 6.0);
    }

    #[test]
    fn a_block_edit_keeps_the_kinds_of_its_curves() {
        let (mut doc, ids) = five_kinds();
        let (definition, _) = doc.define_block("Five".to_owned(), [100.0, 100.0, 0.0], &ids);
        let turned = doc.insert_block(definition, TURNED);
        assert_eq!(doc.start_block_edit(turned).unwrap().len(), 5);
        assert!(doc.finish_block_edit().is_some());
        let mut names: Vec<&str> = doc
            .definition_named("Five")
            .unwrap()
            .objects
            .iter()
            .map(|o| kind(&o.shape))
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["arc", "circle", "joined", "line", "polyline"]);
    }

    #[test]
    fn a_block_cannot_contain_itself() {
        let (mut doc, ids) = chair();
        let (definition, instance) = doc.define_block("Chair".to_owned(), [0.0; 3], &ids);
        let (outer, _) = doc.define_block("Table".to_owned(), [0.0; 3], &[instance]);
        assert!(doc.block_contains(outer, definition));
        assert!(!doc.block_contains(definition, outer));
        let _ = PLACED_AS_IS;
    }

    #[test]
    fn a_mesh_in_a_stretched_placement_is_stretched() {
        use curva_mesh::{Frame, Mesh};
        let mesh = Shape::Mesh(Mesh::mesh_box(&Frame::world(), [1.0; 3], [1, 1, 1]));
        // Twice as long in x, then moved 10 along y.
        let placement = [
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 10.0, 0.0, 1.0],
        ];
        let placed = super::shape_placed(&mesh, &placement).unwrap();
        assert_eq!(placed.bounds(), Some(([0.0, 10.0, 0.0], [2.0, 11.0, 1.0])));
    }
}

/// One plain part of an instance, as it is drawn inside it: its shape, the layer of the object it
/// comes from (hidden and locked layers still apply to it), and the colour, linetype and width it
/// resolves to. A part by parent takes these from its instance, and a nested instance passes its own
/// values down to its parts, one level at a time.
#[derive(Clone, Debug)]
pub struct Part {
    /// The shape, placed.
    pub shape: Shape,
    /// The layer of the object it comes from.
    pub layer: u64,
    /// The colour it is drawn in.
    pub colour: [f32; 3],
    /// The linetype it is drawn with.
    pub linetype: crate::Linetype,
    /// The print width it is drawn at, in millimetres; `None` for the default line.
    pub width: Option<f64>,
}

/// The values an object is drawn with, passed down into the instance it makes.
#[derive(Clone, Debug)]
struct Drawn {
    colour: [f32; 3],
    linetype: crate::Linetype,
    width: Option<f64>,
}

impl crate::State {
    /// The linetype an object is drawn with, with its parent's taken into account, one step up.
    #[must_use]
    pub fn object_linetype(&self, object: &Object) -> crate::Linetype {
        let layer = self
            .layer(object.layer)
            .map_or(crate::Linetype::Continuous, |l| l.linetype.clone());
        let parent = self.parent_of(object).map(|parent| {
            let parent_layer = self
                .layer(parent.layer)
                .map_or(crate::Linetype::Continuous, |l| l.linetype.clone());
            parent.drawn_linetype(parent_layer, None)
        });
        object.drawn_linetype(layer, parent)
    }

    /// The plain parts an instance draws, placed, each with the colour, linetype and width it resolves
    /// to inside the instance. The same parts as [`State::instance_shapes`] gives, which stays until
    /// every reader has moved to this.
    #[must_use]
    pub fn instance_parts(&self, instance_object: &Object) -> Vec<Part> {
        let Some(instance) = instance_object.shape.as_instance() else {
            return Vec::new();
        };
        let drawn = Drawn {
            colour: self.object_colour(instance_object),
            linetype: self.object_linetype(instance_object),
            width: self.object_width(instance_object),
        };
        let mut out = Vec::new();
        self.open_parts(&instance, &drawn, 0, &mut out);
        out
    }

    fn open_parts(&self, instance: &Instance, drawn: &Drawn, depth: usize, out: &mut Vec<Part>) {
        if depth > DEEPEST {
            return;
        }
        let Some(definition) = self.blocks.iter().find(|d| d.id == instance.definition) else {
            return;
        };
        for object in &definition.objects {
            let layer = self.layer(object.layer);
            let member = Drawn {
                colour: object.drawn_colour(
                    layer.map_or(crate::STANDARD_COLOUR, |l| l.colour),
                    Some(drawn.colour),
                ),
                linetype: object.drawn_linetype(
                    layer.map_or(crate::Linetype::Continuous, |l| l.linetype.clone()),
                    Some(drawn.linetype.clone()),
                ),
                width: object.drawn_print_width(layer, Some(drawn.width)),
            };
            match &object.shape {
                Shape::Instance(inner) => {
                    let placed = Instance {
                        definition: inner.definition,
                        placement: followed_by(&inner.placement, &instance.placement),
                    };
                    self.open_parts(&placed, &member, depth + 1, out);
                }
                Shape::Opo(inner) => {
                    if let Some(inner) = inner.instance() {
                        let placed = Instance {
                            definition: inner.definition,
                            placement: followed_by(&inner.placement, &instance.placement),
                        };
                        self.open_parts(&placed, &member, depth + 1, out);
                    }
                }
                shape => {
                    if let Some(placed) = shape_placed(shape, &instance.placement) {
                        out.push(Part {
                            shape: placed,
                            layer: object.layer,
                            colour: member.colour,
                            linetype: member.linetype,
                            width: member.width,
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod nested_parts_tests {
    use super::*;
    use crate::Document;
    use crate::attribute_source::AttributeSource;

    fn copy_of(doc: &Document, id: u64) -> Object {
        (**doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the object is there"))
        .clone()
    }

    #[test]
    fn a_part_by_parent_takes_its_instances_colour_through_a_block_in_a_block() {
        let mut doc = Document::default();
        let line = doc.add(curva_kernel::Curve::line([0.0; 3], [10.0, 0.0, 0.0]).unwrap());
        let mut part = copy_of(&doc, line);
        part.colour_source = AttributeSource::Parent;
        let inner = doc.add_definition("Inner".to_owned(), vec![part], None);
        let nested = doc.insert_block(inner, moved_by([0.0; 3]));
        let mut nested_member = copy_of(&doc, nested);
        nested_member.colour_source = AttributeSource::Parent;
        let outer = doc.add_definition("Outer".to_owned(), vec![nested_member], None);
        let top = doc.insert_block(outer, moved_by([0.0; 3]));
        doc.set_colour(&[top], Some([0.0, 0.0, 1.0]));
        let state = doc.state();
        let parts = state.instance_parts(&copy_of(&doc, top));
        assert_eq!(parts.len(), 1);
        assert_eq!(
            parts[0].colour,
            [0.0, 0.0, 1.0],
            "the colour passes down both levels"
        );
    }
}

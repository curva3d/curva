//! Drawing a space's objects: an object that has not changed keeps what it drew, the others are
//! drawn again, those that need nothing held between objects on all the processor's threads at
//! once.

use std::sync::Arc;

use curva_document::{Layer, Object, Shape, State};
use rayon::prelude::*;

use super::{MeshCache, Outlines, block_has_fields, has_fields, same_context};

impl Outlines {
    /// The objects in one space: the model's (`None`) or a layout's sheet (spec `layouts.md`).
    ///
    /// Curves, solids and surfaces, meshes, and instances of blocks holding only those, are
    /// drawn first, on all the processor's threads, as each needs nothing held between objects
    /// but the meshes its copies share, made before ([`MeshCache::refresh`]): the *Large*
    /// scene's 10,000 splines took 7 seconds one after another, its 10,000 solids' exact edges
    /// 5, and the *meshes* scene's 16 rings 17. Each run of them asks a geometry engine of its
    /// own, or the solids would wait for the process's one. Then every other object in turn,
    /// sharing what is held. What each draws as is added in the model's order either way.
    #[must_use]
    pub fn of_space(state: &State, space: Option<u64>, cache: &mut MeshCache) -> Self {
        cache.refresh(state);
        // Turns are worked out again per drawing, so meshes that have gone are not kept.
        cache.turns.clear();
        // What blocks draw from besides themselves; while unchanged, so is an unchanged instance.
        let context_same = cache
            .context
            .as_ref()
            .is_some_and(|held| same_context(held, state));
        let mut earlier = std::mem::take(&mut cache.drawn);
        let objects: Vec<&Arc<Object>> =
            state.objects.iter().filter(|o| o.space == space).collect();
        // Each object's layer and the layer's parents, whose being off or locked rules it too,
        // and what it drew as before where that holds. Text with fields, scale bars and tables
        // read other things, which can change without them, so those are always drawn again;
        // other annotation and instances too when the settings they read changed, or an
        // instance's blocks hold such shapes; any other object only when it or its layers
        // changed.
        let kept: Vec<(Vec<Layer>, Option<Outlines>)> = objects
            .iter()
            .map(|object| {
                let chain: Vec<Layer> = state
                    .layer_chain(object.layer)
                    .into_iter()
                    .cloned()
                    .collect();
                let part = match earlier.remove(&object.id) {
                    Some((was, was_chain, part))
                        if Arc::ptr_eq(&was, object)
                            && was_chain == chain
                            && !has_fields(&object.shape)
                            && match &object.shape {
                                Shape::Instance(instance) => {
                                    context_same && !block_has_fields(state, instance.definition, 0)
                                }
                                Shape::Annotation(_) => context_same,
                                // A section line's marks and a mark's text carry sheet numbers and view
                                // names, which the context holds, so they are drawn again when it changes.
                                Shape::Curve(_) => {
                                    context_same
                                        || (!state.mark_labels.contains_key(&object.id)
                                            && !state
                                                .section_lines
                                                .iter()
                                                .any(|line| line.object == object.id))
                                }
                                _ => true,
                            } =>
                    {
                        Some(part)
                    }
                    _ => None,
                };
                (chain, part)
            })
            .collect();
        let layer_of = |object: &Object| state.layers.iter().find(|l| l.id == object.layer);
        let at_once = drawn_at_once(state, &objects, &kept);
        let mut outlines = Self::default();
        for ((object, (chain, part)), drawn) in objects.into_iter().zip(kept).zip(at_once) {
            let part = part
                .or(drawn)
                .unwrap_or_else(|| Self::of_object(state, object, layer_of(object), cache));
            outlines.append(&part);
            cache
                .drawn
                .insert(object.id, (Arc::clone(object), chain, part));
        }
        if !context_same {
            cache.context = Some(State {
                objects: Vec::new(),
                ..state.clone()
            });
        }
        outlines
    }
}

/// What each of `objects` not `kept` draws as, for those that can be drawn on any thread
/// ([`on_any_thread`]). The objects go in runs, each on a thread with a cache of its own, which
/// goes when it is done (a body's mesh is shared with its copies already, so taking it again
/// costs nothing), and a geometry engine of its own: on the process's one engine the solids'
/// exact edges wait for one another.
fn drawn_at_once(
    state: &State,
    objects: &[&Arc<Object>],
    kept: &[(Vec<Layer>, Option<Outlines>)],
) -> Vec<Option<Outlines>> {
    let layer_of = |object: &Object| state.layers.iter().find(|l| l.id == object.layer);
    let runs: Vec<Vec<Option<Outlines>>> = runs_of(objects)
        .into_par_iter()
        .map(|run| {
            curva_kernel::parallel::on_own_engine(|| {
                let mut own = MeshCache::default();
                let mut drawn = Vec::with_capacity(run.len());
                for (object, (_, part)) in objects[run.clone()].iter().zip(&kept[run]) {
                    drawn.push(
                        (part.is_none() && on_any_thread(state, &object.shape, 0)).then(|| {
                            Outlines::of_object(state, object, layer_of(object), &mut own)
                        }),
                    );
                }
                drawn
            })
        })
        .collect();
    runs.into_iter().flatten().collect()
}

/// `objects` split into runs of about the same work, in order: four for each of the processor's
/// threads, though none of fewer than 64 objects, which would ask for more geometry engines than
/// the work is worth. A mesh counts as one object for each thousand faces, so the *meshes*
/// scene's 16 big rings go on threads of their own rather than all in one run.
fn runs_of(objects: &[&Arc<Object>]) -> Vec<std::ops::Range<usize>> {
    let work = |object: &Object| match &object.shape {
        Shape::Mesh(mesh) => 1 + mesh.face_count() / 1000,
        _ => 1,
    };
    let all: usize = objects.iter().map(|o| work(o)).sum();
    let each = all.div_ceil(4 * rayon::current_num_threads()).max(64);
    let mut runs = Vec::new();
    let (mut start, mut so_far) = (0, 0);
    for (i, object) in objects.iter().enumerate() {
        so_far += work(object);
        if so_far >= each {
            runs.push(start..i + 1);
            (start, so_far) = (i + 1, 0);
        }
    }
    if start < objects.len() {
        runs.push(start..objects.len());
    }
    runs
}

/// Whether a shape draws from nothing held between objects, so it can be drawn on any thread: a
/// curve, a solid or surface (its mesh is shared with its copies), a mesh, or an instance of a
/// block holding only those, at any depth. Annotation's filled letters are held between
/// drawings, as is a SubD's live surface (#334): those draw in turn.
fn on_any_thread(state: &State, shape: &Shape, depth: usize) -> bool {
    match shape {
        Shape::Curve(_) | Shape::Body(_) | Shape::Mesh(_) => true,
        Shape::Instance(_) | Shape::Opo(_) => shape.as_instance().is_none_or(|instance| {
            depth <= 16
                && state
                    .blocks
                    .iter()
                    .find(|d| d.id == instance.definition)
                    .is_some_and(|d| {
                        d.objects
                            .iter()
                            .all(|o| on_any_thread(state, &o.shape, depth + 1))
                    })
        }),
        Shape::Annotation(_) | Shape::SubD(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::{Body, Curve};

    /// The model drawn one object after another with one cache, as before curves were drawn at
    /// once.
    fn drawn_in_turn(state: &State) -> Outlines {
        let mut cache = MeshCache::default();
        let mut outlines = Outlines::default();
        for object in state.objects.iter().filter(|o| o.space.is_none()) {
            let layer = state.layers.iter().find(|l| l.id == object.layer);
            outlines.append(&Outlines::of_object(state, object, layer, &mut cache));
        }
        outlines
    }

    /// Curves drawn all at once, among solids, a hidden curve and curves on a layer turned off,
    /// draw exactly as drawn one after another, in the model's order.
    #[test]
    fn curves_drawn_at_once_draw_as_drawn_in_turn() {
        let mut doc = curva_document::Document::default();
        let off = doc.add_layer("Off".to_owned());
        let mut hidden = Vec::new();
        for i in 0..120 {
            let x = f64::from(i) * 10.0;
            let wave = vec![[x, 0.0, 0.0], [x + 2.0, 3.0, 0.0], [x + 4.0, -1.0, 0.0]];
            let id = match i % 6 {
                0 => doc.add(Curve::line([x, 0.0, 0.0], [x + 5.0, 3.0, 0.0]).unwrap()),
                1 => doc.add(Curve::circle([x, 0.0, 0.0], 2.0).unwrap()),
                2 => doc.add(Curve::interpolated(wave, false).unwrap()),
                3 => doc.add_body(Body::cuboid([x, 0.0, 0.0], [x + 2.0, 2.0, 2.0]).unwrap()),
                4 => doc.add_on(Curve::polyline(wave, false).unwrap(), Some(off)),
                _ => doc.add(Curve::polyline(wave, true).unwrap()),
            };
            if i % 7 == 0 {
                hidden.push(id);
            }
        }
        doc.hide(&hidden);
        doc.set_layer_visible(off, false);
        let drawn = Outlines::of(doc.state());
        assert_eq!(drawn, drawn_in_turn(doc.state()));
        assert!(drawn.objects.len() > 100, "{}", drawn.objects.len());
    }

    /// Big meshes go in runs of their own, so they are drawn on different threads, while small
    /// objects share runs; the runs cover every object once, in order.
    #[test]
    fn big_meshes_go_in_runs_of_their_own() {
        use curva_mesh::{Frame, Mesh};
        let mut doc = curva_document::Document::default();
        for i in 0..4 {
            for j in 0..20 {
                let x = f64::from(i * 20 + j);
                doc.add(Curve::line([x, 0.0, 0.0], [x, 1.0, 0.0]).unwrap());
            }
            let ring = Mesh::mesh_torus(&Frame::world(), 8.0, 2.0, (256, 256));
            assert!(ring.face_count() >= 64_000, "{}", ring.face_count());
            doc.add_shape(Shape::Mesh(ring));
        }
        let objects: Vec<&Arc<Object>> = doc.state().objects.iter().collect();
        let runs = runs_of(&objects);
        let covered: Vec<usize> = runs.iter().flat_map(Clone::clone).collect();
        assert_eq!(covered, (0..objects.len()).collect::<Vec<_>>());
        let with_ring = |run: &std::ops::Range<usize>| {
            objects[run.clone()]
                .iter()
                .filter(|o| matches!(o.shape, Shape::Mesh(_)))
                .count()
        };
        assert!(runs.iter().all(|run| with_ring(run) <= 1), "{runs:?}");
        assert!(runs.iter().any(|run| run.len() > 1), "{runs:?}");
    }

    /// Meshes drawn all at once, boxes with unwelded edges and curved rings among solids and
    /// curves, with hidden ones and some on a layer turned off, draw exactly as drawn one after
    /// another.
    #[test]
    fn meshes_drawn_at_once_draw_as_drawn_in_turn() {
        use curva_mesh::{Frame, Mesh};
        let mut doc = curva_document::Document::default();
        let off = doc.add_layer("Off".to_owned());
        let mut hidden = Vec::new();
        for i in 0..40 {
            let x = f64::from(i) * 30.0;
            let frame = Frame {
                origin: [x, 0.0, 0.0],
                ..Frame::world()
            };
            let id = match i % 4 {
                0 => doc.add_shape(Shape::Mesh(Mesh::mesh_box(&frame, [8.0; 3], [3; 3]))),
                1 => doc.add_shape(Shape::Mesh(Mesh::mesh_torus(&frame, 8.0, 2.0, (8, 16)))),
                2 => doc.add_body(Body::sphere([x, 0.0, 0.0], 3.0).unwrap()),
                _ => doc.add(Curve::circle([x, 0.0, 0.0], 2.0).unwrap()),
            };
            if i % 7 == 0 {
                hidden.push(id);
            }
            if i % 9 == 1 {
                doc.move_to_layer(&[id], off);
            }
        }
        doc.hide(&hidden);
        doc.set_layer_visible(off, false);
        let state = doc.state();
        assert!(
            state
                .objects
                .iter()
                .all(|o| on_any_thread(state, &o.shape, 0))
        );
        let drawn = Outlines::of(state);
        assert_eq!(drawn, drawn_in_turn(state));
        assert!(drawn.faces.len() > 15, "{}", drawn.faces.len());
    }

    /// Solids, copies of one solid, and instances of a block of a solid and a line and of a
    /// block holding that block, drawn all at once, among instances of a block holding a text,
    /// which draw in turn, and hidden objects, draw exactly as drawn one after another.
    #[test]
    fn solids_and_blocks_drawn_at_once_draw_as_drawn_in_turn() {
        use curva_document::annotation::{Annotation, Text, TextAlign};
        use curva_document::blocks::moved_by;
        let mut doc = curva_document::Document::default();
        let leg = doc.add(Curve::line([0.0; 3], [0.0, 0.0, 1.0]).unwrap());
        let seat = doc.add_body(Body::cuboid([0.0; 3], [1.0, 1.0, 0.2]).unwrap());
        let (chair, first) = doc.define_block("Chair".to_owned(), [0.0; 3], &[leg, seat]);
        let (pair, _) = doc.define_block("Pair".to_owned(), [0.0; 3], &[first]);
        let label = doc.add_annotation(Annotation::Text(Text {
            content: "A".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.0,
            font: None,
            align: TextAlign::Left,
            style: 0,
        }));
        let (sign, _) = doc.define_block("Sign".to_owned(), [0.0; 3], &[label]);
        let post = Body::cuboid([0.0; 3], [1.0, 1.0, 3.0]).unwrap();
        let mut hidden = Vec::new();
        for i in 0..60 {
            let x = f64::from(i) * 10.0;
            let id = match i % 5 {
                0 => doc.add_body(post.translated([x, 0.0, 0.0])),
                1 => doc.add_body(Body::sphere([x, 0.0, 0.0], 1.5).unwrap()),
                2 => doc.insert_block(chair, moved_by([x, 0.0, 0.0])),
                3 => doc.insert_block(pair, moved_by([x, 0.0, 0.0])),
                _ => doc.insert_block(sign, moved_by([x, 0.0, 0.0])),
            };
            if i % 7 == 0 {
                hidden.push(id);
            }
        }
        doc.hide(&hidden);
        let state = doc.state();
        // Every object but the instances holding a text is drawn at once.
        for object in &state.objects {
            let holds_text = matches!(&object.shape, Shape::Instance(i) if i.definition == sign);
            assert_eq!(on_any_thread(state, &object.shape, 0), !holds_text);
        }
        let drawn = Outlines::of(state);
        assert_eq!(drawn, drawn_in_turn(state));
        assert!(drawn.objects.len() > 50, "{}", drawn.objects.len());
    }
}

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
        Self::of_space_in_view(state, space, None, false, cache)
    }

    /// The same drawing as seen from a view (`None` is the model itself): annotation that belongs
    /// to another view is left out, by the one rule `State::annotation_shows` (spec
    /// `layouts-and-views-panels.md` §2.2a).
    #[must_use]
    pub fn of_space_in_view(
        state: &State,
        space: Option<u64>,
        view: Option<u64>,
        plan: bool,
        cache: &mut MeshCache,
    ) -> Self {
        cache.refresh(state);
        // Turns are worked out again per drawing, so meshes that have gone are not kept.
        cache.turns.clear();
        // What blocks draw from besides themselves; while unchanged, so is an unchanged instance.
        let context_same = cache
            .context
            .as_ref()
            .is_some_and(|held| same_context(held, state));
        let mut earlier = std::mem::take(&mut cache.drawn);
        let objects: Vec<&Arc<Object>> = state
            .objects
            .iter()
            .filter(|o| o.space == space && state.annotation_shows_in(o.id, view, plan))
            .collect();
        // Each object's layer and the layer's parents, whose being off or locked rules it too,
        // and its part as drawn before where that holds. Nothing is kept unless the context
        // (see [`same_context`]) is as it was. Text with fields, scale bars and tables read other
        // things, which can change without them, so those are always drawn again; an instance
        // whose blocks hold such shapes too. A kept object keeps its layer chain as it was, so no
        // chain is copied for it.
        let kept: Vec<(Vec<Layer>, Option<Arc<Outlines>>)> = objects
            .iter()
            .map(|object| {
                let now = state.layer_chain(object.layer);
                match earlier.remove(&object.id) {
                    Some((was, was_chain, part))
                        if context_same
                            && Arc::ptr_eq(&was, object)
                            && was_chain.iter().eq(now.iter().copied())
                            && !has_fields(&object.shape)
                            && match &object.shape {
                                Shape::Instance(instance) => {
                                    !block_has_fields(state, instance.definition, 0)
                                }
                                _ => true,
                            } =>
                    {
                        (was_chain, Some(part))
                    }
                    _ => (now.into_iter().cloned().collect(), None),
                }
            })
            .collect();
        let layer_of = |object: &Object| state.layers.iter().find(|l| l.id == object.layer);
        let at_once = drawn_at_once(state, &objects, &kept);
        let mut parts: Vec<Arc<Outlines>> = Vec::with_capacity(objects.len());
        for ((object, (chain, part)), drawn) in objects.into_iter().zip(kept).zip(at_once) {
            let part = match part {
                Some(part) => part,
                None => Arc::new(match drawn {
                    Some(drawn) => drawn,
                    None => Self::of_object(state, object, layer_of(object), cache),
                }),
            };
            cache
                .drawn
                .insert(object.id, (Arc::clone(object), chain, Arc::clone(&part)));
            parts.push(part);
        }
        if !context_same {
            cache.context = Some(State {
                objects: Vec::new(),
                ..state.clone()
            });
        }
        Self::combined(&parts)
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
    kept: &[(Vec<Layer>, Option<Arc<Outlines>>)],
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

    /// A small deterministic generator, so the random edits below are the same on every run.
    struct Lcg(u64);

    impl Lcg {
        fn pick(&mut self, below: usize) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(self.0 >> 33).unwrap() % below
        }
    }

    /// After each of many random edits to curves, bodies, layers and their settings (hiding,
    /// showing, moving between layers, colours, visibility, locks, print widths, new curves), the
    /// drawing from the cache that was kept is exactly the drawing of a full walk.
    #[test]
    fn random_edits_draw_as_a_full_walk() {
        let mut doc = curva_document::Document::default();
        let layers = [
            doc.add_layer("Red".to_owned()),
            doc.add_layer("Blue".to_owned()),
        ];
        for i in 0..40 {
            let x = f64::from(i) * 5.0;
            match i % 3 {
                0 => doc.add_on(
                    Curve::line([x, 0.0, 0.0], [x + 2.0, 1.0, 0.0]).unwrap(),
                    Some(layers[0]),
                ),
                1 => doc.add_body(Body::cuboid([x, 0.0, 0.0], [x + 2.0, 2.0, 2.0]).unwrap()),
                _ => doc.add(Curve::circle([x, 0.0, 0.0], 1.5).unwrap()),
            };
        }
        let mut rng = Lcg(7);
        let mut cache = MeshCache::default();
        let _ = Outlines::of_space(doc.state(), None, &mut cache);
        for step in 0..150 {
            let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
            let object = ids[rng.pick(ids.len())];
            let layer = layers[rng.pick(layers.len())];
            match rng.pick(9) {
                0 => doc.hide(&[object]),
                1 => {
                    doc.show(&[object]);
                }
                2 => doc.move_to_layer(&[object], layer),
                3 => {
                    let shade = f32::from(u16::try_from(rng.pick(256)).unwrap()) / 255.0;
                    doc.set_layer_colour(layer, [shade, 0.2, 0.4]);
                }
                4 => doc.set_layer_visible(layer, rng.pick(2) == 0),
                5 => doc.set_layer_locked(layer, rng.pick(2) == 0),
                6 => doc.set_layer_print_width(
                    layer,
                    Some(0.1 + f64::from(u8::try_from(rng.pick(4)).unwrap()) * 0.1),
                ),
                _ => {
                    let y = f64::from(u32::try_from(step).unwrap());
                    doc.add_on(
                        Curve::line([0.0, 0.0, 0.0], [1.0, y, 0.0]).unwrap(),
                        Some(layer),
                    );
                }
            }
            let kept = Outlines::of_space(doc.state(), None, &mut cache);
            let full = Outlines::of(doc.state());
            assert_eq!(kept, full, "after edit {step}");
        }
    }

    /// An edit to one object keeps every other object's part as it was: the same allocation, not a
    /// copy, so an unchanged object costs nothing beyond its pointer.
    #[test]
    fn unchanged_objects_keep_their_parts() {
        let mut doc = curva_document::Document::default();
        let mut ids = Vec::new();
        for i in 0..30 {
            let x = f64::from(i) * 5.0;
            ids.push(doc.add(Curve::line([x, 0.0, 0.0], [x + 2.0, 1.0, 0.0]).unwrap()));
        }
        let mut cache = MeshCache::default();
        let _ = Outlines::of_space(doc.state(), None, &mut cache);
        let before: std::collections::HashMap<u64, Arc<Outlines>> = cache
            .drawn
            .iter()
            .map(|(id, (_, _, part))| (*id, Arc::clone(part)))
            .collect();
        doc.hide(&ids[..1]);
        let changed = Outlines::of_space(doc.state(), None, &mut cache);
        assert_eq!(changed, Outlines::of(doc.state()));
        for id in &ids[1..] {
            assert!(
                Arc::ptr_eq(&cache.drawn[id].2, &before[id]),
                "{id} was drawn again"
            );
        }
        assert!(!Arc::ptr_eq(&cache.drawn[&ids[0]].2, &before[&ids[0]]));
    }
}

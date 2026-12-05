//! Drawing a space's objects: an object that has not changed keeps what it drew, the others are
//! drawn again, curves on all the processor's threads at once.

use std::sync::Arc;

use curva_document::{Layer, Object, Shape, State};
use rayon::prelude::*;

use super::{MeshCache, Outlines, block_has_fields, has_fields, same_context};

impl Outlines {
    /// The objects in one space: the model's (`None`) or a layout's sheet (spec `layouts.md`).
    ///
    /// Curves drawn again are drawn first, on all the processor's threads, as each needs nothing
    /// but itself (the *Large* scene's 10,000 splines took 7 seconds one after another); then
    /// every other object in turn, sharing the meshes made so far. What each draws as is added in
    /// the model's order either way.
    #[must_use]
    pub fn of_space(state: &State, space: Option<u64>, cache: &mut MeshCache) -> Self {
        cache.refresh(state);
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
        // Curves drawn again use nothing from the cache, so each thread has an empty one.
        let curves: Vec<Option<Outlines>> = objects
            .par_iter()
            .zip(kept.par_iter())
            .map_init(MeshCache::default, |unused, (object, (_, part))| {
                (part.is_none() && matches!(object.shape, Shape::Curve(_)))
                    .then(|| Self::of_object(state, object, layer_of(object), unused))
            })
            .collect();
        let mut outlines = Self::default();
        for ((object, (chain, part)), curve) in objects.into_iter().zip(kept).zip(curves) {
            let part = part
                .or(curve)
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
}

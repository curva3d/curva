//! Drawing a space's objects: an object that has not changed keeps what it drew, the others are
//! drawn again.

use curva_document::{Layer, Shape, State};

use super::{MeshCache, Outlines, block_has_fields, has_fields, same_context};

impl Outlines {
    /// The objects in one space: the model's (`None`) or a layout's sheet (spec `layouts.md`).
    #[must_use]
    pub fn of_space(state: &State, space: Option<u64>, cache: &mut MeshCache) -> Self {
        cache.refresh(state);
        // What blocks draw from besides themselves; while unchanged, so is an unchanged instance.
        let context_same = cache
            .context
            .as_ref()
            .is_some_and(|held| same_context(held, state));
        let mut outlines = Self::default();
        let mut earlier = std::mem::take(&mut cache.drawn);
        for object in state.objects.iter().filter(|o| o.space == space) {
            let layer = state.layers.iter().find(|l| l.id == object.layer);
            // Its layer and the layer's parents, whose being off or locked rules it too.
            let chain: Vec<Layer> = state
                .layer_chain(object.layer)
                .into_iter()
                .cloned()
                .collect();
            // Text with fields, scale bars and tables read other things, which can change without
            // them, so those are always drawn again; other annotation and instances too when the
            // settings they read changed, or an instance's blocks hold such shapes; any other
            // object only when it or its layers changed.
            let part = match earlier.remove(&object.id) {
                Some((was, was_chain, part))
                    if std::sync::Arc::ptr_eq(&was, object)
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
                    part
                }
                _ => Self::of_object(state, object, layer, cache),
            };
            outlines.append(&part);
            cache
                .drawn
                .insert(object.id, (std::sync::Arc::clone(object), chain, part));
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

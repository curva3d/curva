//! What is made from an object: the other way round from the recipe each object keeps (`history`).

use crate::Document;
use crate::history::{LoftInput, Recipe};

impl Document {
    /// The objects made from object `id`, which follow it, in order of making.
    #[must_use]
    pub fn made_with(&self, id: u64) -> Vec<u64> {
        let uses = |recipe: &Recipe| recipe.inputs().contains(&LoftInput::Linked(id));
        let objects = self.state.objects.iter();
        objects
            .filter(|object| object.recipe.as_ref().is_some_and(uses))
            .map(|object| object.id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    #[test]
    fn an_object_is_used_by_what_is_made_from_it() {
        let mut doc = Document::default();
        let line = Curve::polyline(vec![[0.0; 3], [1.0, 0.0, 0.0]], false).expect("a line");
        let ids = [0, 1, 2].map(|_| doc.add(line.clone()));
        doc.set_recording_history(true);
        doc.record_recipe(ids[2], Recipe::planar(&ids[..1]));
        assert_eq!(doc.made_with(ids[0]), [ids[2]]);
        assert!(doc.made_with(ids[1]).is_empty());
    }
}

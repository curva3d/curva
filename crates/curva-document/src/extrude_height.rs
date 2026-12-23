//! Extrusions remake from their record when their distance is typed, and show their height as a
//! size row. The record (`history.rs`) keeps the options and the curves; this file reads and
//! changes them.

use crate::history::{
    EXTRUDE, ExtrudeOptions, LoftInput, Made, Recipe, input_shapes, resolve_inputs,
};
use crate::{Document, Shape};
use curva_kernel::Point;

impl Recipe {
    /// The distance an extrusion's record goes, in the model's units; `None` for another maker.
    #[must_use]
    pub fn extrude_distance(&self) -> Option<f64> {
        if self.maker() != EXTRUDE {
            return None;
        }
        self.options_as::<ExtrudeOptions>().map(|o| o.distance)
    }

    /// The same record with an extrusion's distance set to `distance` (model units); `None` for
    /// another maker.
    #[must_use]
    pub fn with_extrude_distance(&self, distance: f64) -> Option<Self> {
        if self.maker() != EXTRUDE {
            return None;
        }
        let mut options: ExtrudeOptions = self.options_as()?;
        options.distance = distance;
        self.with_options(serde_json::to_value(options).ok()?)
    }

    /// The same record with its options replaced by `options` (as data), for the same maker.
    /// Goes through the record's own serialised form, so this file needs no access to its fields.
    fn with_options(&self, options: serde_json::Value) -> Option<Self> {
        let mut value = serde_json::to_value(self).ok()?;
        value["options"] = options;
        serde_json::from_value(value).ok()
    }
}

impl Document {
    /// Remakes an extrusion from its own curves with its distance set to `distance` (model units),
    /// as one remade record. False when the object has no extrusion record, or its curves are gone.
    /// The caller records the change for undo.
    pub fn set_extrude_distance(&mut self, id: u64, distance: f64) -> bool {
        let Some(index) = self.state.objects.iter().position(|o| o.id == id) else {
            return false;
        };
        let Some(recipe) = self.state.objects[index].recipe.clone() else {
            return false;
        };
        let Some(changed) = recipe.with_extrude_distance(distance) else {
            return false;
        };
        let kept = self
            .history_made
            .get(&id)
            .map(|made| made.inputs.clone())
            .unwrap_or_default();
        let Some((inputs, held, _)) = resolve_inputs(&self.state, &changed, &kept) else {
            return false;
        };
        let made_recipe = changed.with_inputs(inputs);
        let Some(shapes) = input_shapes(&made_recipe, &held) else {
            return false;
        };
        let refs: Vec<&Shape> = shapes.iter().collect();
        let Some(made) = made_recipe.make(&refs) else {
            return false;
        };
        let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
        object.shape = made;
        object.recipe = Some(made_recipe);
        let result = std::sync::Arc::downgrade(&self.state.objects[index]);
        self.history_made.insert(
            id,
            Made {
                inputs: held,
                result,
            },
        );
        true
    }

    /// The line an extrusion's height is drawn along: from the first point of its first curve
    /// along its direction, for its distance. Returns the two ends and the height in millimetres.
    /// `None` for an object that is not an extrusion, or whose curve is gone.
    #[must_use]
    pub fn extrusion_height_line(&self, id: u64) -> Option<(Point, Point, f64)> {
        let recipe = self.recipe_of(id)?;
        let distance = recipe.extrude_distance()?;
        let options: ExtrudeOptions = recipe.options_as()?;
        let LoftInput::Linked(first) = recipe.inputs().first()? else {
            return None;
        };
        let start = self
            .state
            .objects
            .iter()
            .find(|o| o.id == *first)?
            .shape
            .curve()?
            .sample()
            .ok()?
            .first()
            .copied()?;
        let norm = options.direction.iter().map(|d| d * d).sum::<f64>().sqrt();
        if norm <= f64::EPSILON {
            return None;
        }
        let unit: Point = options.direction.map(|d| d / norm);
        let end: Point = std::array::from_fn(|k| start[k] + unit[k] * distance);
        let mm = distance * self.state.unit.millimetres();
        Some((start, end, mm))
    }
}

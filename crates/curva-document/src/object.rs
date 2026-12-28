//! One object in the model, and how it is saved.

#[allow(clippy::wildcard_imports)]
use crate::attribute_source::AttributeSource;
use crate::*;
#[allow(unused_imports)]
use serde::{Deserialize, Serialize};

/// One object in the model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredObject", into = "StoredObject")]
pub struct Object {
    /// Identifies the object for as long as the document lasts.
    pub id: u64,
    /// Its geometry.
    pub shape: Shape,
    /// The layer it is on. Files from before layers put everything on the first.
    #[serde(default)]
    pub layer: u64,
    /// Whether it is out of sight until `Show`.
    #[serde(default)]
    pub hidden: bool,
    /// Its name, empty if it has none.
    #[serde(default)]
    pub name: String,
    /// How it was made from another object, if it follows one.
    #[serde(default)]
    pub recipe: Option<Recipe>,
    /// How thick its lines are drawn and printed (spec `line-weights.md`).
    pub print_width: PrintWidth,
    /// Whether it shows but cannot be picked or changed, until `Unlock`.
    pub locked: bool,
    /// The group it belongs to, if any: picking one member picks them all.
    pub group: Option<u64>,
    /// For a live boolean's result: how it is made and from what.
    pub live: Option<crate::live::LiveBoolean>,
    /// For an input kept by a live boolean: the result it belongs to.
    pub input_of: Option<u64>,
    /// Its own colour, red, green and blue from 0 to 1; `None` takes its layer's.
    pub colour: Option<[f32; 3]>,
    /// Where its colour comes from: its layer, its own (`colour`), or its parent (the host wall of a
    /// door or window, or the block instance of a block member). Files saved before read as layer.
    pub colour_source: AttributeSource,
    /// Where its linetype comes from, as `colour_source`.
    pub linetype_source: AttributeSource,
    /// Where its print width comes from, as `colour_source`.
    pub print_width_source: AttributeSource,
    /// How its lines are drawn: continuous, dashed and so on, or as its layer says.
    pub linetype: Linetype,
    /// Key–value text kept with it (`SetUserText`).
    pub user_text: std::collections::BTreeMap<String, String>,
    /// The layout whose sheet it is drawn on; `None` for the model (spec `layouts.md` §1).
    pub space: Option<u64>,
    /// Its own section style, for where clipping planes cut it; `None` takes its layer's
    /// (spec `layouts.md` §3).
    pub section: Option<crate::section::SectionStyle>,
    /// For a dimension, where each of its points is tied, in the order `tie::tied_points` gives
    /// them; empty when none is (spec `annotation.md` §3, decision 0035).
    pub ties: Vec<Option<crate::tie::Tie>>,
    /// Why its recipe could not be followed the last time its inputs changed, `None` when it
    /// is up to date. The recipe stays; the shape is the last one made (saved with the file).
    #[serde(default)]
    pub out_of_date: Option<OutOfDate>,
}

/// Why a remembered object is out of date (its recipe is kept).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutOfDate {
    /// One of its inputs is gone, so it cannot be made.
    InputMissing,
    /// Its inputs are there, but the recipe cannot make a shape from them.
    CannotRemake,
}

impl Object {
    /// A plain object: shown, unnamed, on `layer`, everything else by its layer.
    #[must_use]
    pub fn plain(id: u64, shape: Shape, layer: u64) -> Self {
        Self {
            id,
            shape,
            layer,
            hidden: false,
            name: String::new(),
            recipe: None,
            print_width: PrintWidth::ByLayer,
            locked: false,
            group: None,
            live: None,
            input_of: None,
            colour: None,
            colour_source: AttributeSource::Layer,
            linetype_source: AttributeSource::Layer,
            print_width_source: AttributeSource::Layer,
            linetype: Linetype::ByLayer,
            user_text: std::collections::BTreeMap::new(),
            space: None,
            section: None,
            ties: Vec::new(),
            out_of_date: None,
        }
    }

    /// The curve, if this object is one.
    #[must_use]
    pub fn curve(&self) -> Option<&Curve> {
        self.shape.curve()
    }
}

/// An object as a file holds it: a curve or a body under its own name, so that files from
/// before bodies, which have only `curve`, still open.
#[derive(Serialize, Deserialize)]
struct StoredObject {
    id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    curve: Option<Curve>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    body: Option<Body>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    instance: Option<crate::blocks::Instance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    annotation: Option<annotation::Annotation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mesh: Option<curva_mesh::Mesh>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    subd: Option<curva_mesh::SubD>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opo: Option<crate::opo::OpoObject>,
    #[serde(default)]
    layer: u64,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    name: String,
    #[serde(default)]
    recipe: Option<Recipe>,
    #[serde(default, skip_serializing_if = "PrintWidth::is_by_layer")]
    print_width: PrintWidth,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    live: Option<crate::live::LiveBoolean>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    input_of: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    colour: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "AttributeSource::is_layer")]
    colour_source: AttributeSource,
    #[serde(default, skip_serializing_if = "AttributeSource::is_layer")]
    linetype_source: AttributeSource,
    #[serde(default, skip_serializing_if = "AttributeSource::is_layer")]
    print_width_source: AttributeSource,
    #[serde(default, skip_serializing_if = "Linetype::is_by_layer")]
    linetype: Linetype,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    user_text: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    space: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    section: Option<crate::section::SectionStyle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ties: Vec<Option<crate::tie::Tie>>,
    #[serde(default)]
    out_of_date: Option<OutOfDate>,
}

impl TryFrom<StoredObject> for Object {
    type Error = String;

    fn try_from(stored: StoredObject) -> Result<Self, String> {
        // A curve read from a file gets the same checks as a new one (audit F-04): a damaged
        // file is refused here, not left to crash when the curve is drawn or measured.
        if let Some(curve) = &stored.curve {
            curve
                .check()
                .map_err(|e| format!("object {}: {e}", stored.id))?;
        }
        // Exactly one of the shapes.
        let shapes: Vec<Shape> = [
            stored.curve.map(Shape::Curve),
            stored.body.map(Shape::Body),
            stored.instance.map(Shape::Instance),
            stored.annotation.map(Shape::Annotation),
            stored.mesh.map(Shape::Mesh),
            stored.subd.map(Shape::SubD),
            stored.opo.map(Shape::Opo),
        ]
        .into_iter()
        .flatten()
        .collect();
        let shape = match <[Shape; 1]>::try_from(shapes) {
            Ok([shape]) => shape,
            Err(_) => return Err(format!("object {} needs a curve or a body", stored.id)),
        };
        Ok(Self {
            id: stored.id,
            shape,
            layer: stored.layer,
            hidden: stored.hidden,
            name: stored.name,
            recipe: stored.recipe,
            print_width: stored.print_width,
            locked: stored.locked,
            group: stored.group,
            live: stored.live,
            input_of: stored.input_of,
            colour: stored.colour,
            colour_source: stored.colour_source,
            linetype_source: stored.linetype_source,
            print_width_source: stored.print_width_source,
            linetype: stored.linetype,
            user_text: stored.user_text,
            space: stored.space,
            section: stored.section,
            ties: stored.ties,
            out_of_date: stored.out_of_date,
        })
    }
}

impl From<Object> for StoredObject {
    fn from(object: Object) -> Self {
        let mut stored = Self {
            id: object.id,
            curve: None,
            body: None,
            instance: None,
            annotation: None,
            mesh: None,
            subd: None,
            opo: None,
            layer: object.layer,
            hidden: object.hidden,
            name: object.name,
            recipe: object.recipe,
            print_width: object.print_width,
            locked: object.locked,
            group: object.group,
            live: object.live,
            input_of: object.input_of,
            colour: object.colour,
            colour_source: object.colour_source,
            linetype_source: object.linetype_source,
            print_width_source: object.print_width_source,
            linetype: object.linetype,
            user_text: object.user_text,
            space: object.space,
            section: object.section,
            ties: object.ties,
            out_of_date: object.out_of_date,
        };
        match object.shape {
            Shape::Curve(curve) => stored.curve = Some(curve),
            Shape::Body(body) => stored.body = Some(body),
            Shape::Instance(instance) => stored.instance = Some(instance),
            Shape::Annotation(annotation) => stored.annotation = Some(annotation),
            Shape::Mesh(mesh) => stored.mesh = Some(mesh),
            Shape::SubD(subd) => stored.subd = Some(subd),
            Shape::Opo(opo) => stored.opo = Some(opo),
        }
        stored
    }
}

/// The colour of a new layer, red, green and blue from 0 to 1.
pub const STANDARD_COLOUR: [f32; 3] = [0.92, 0.92, 0.95];

impl Document {
    /// Marks the object at `index` out of date with `reason` (or current with `None`). A new
    /// mark is queued for [`Self::take_out_of_date`], so the command bar says it once.
    pub(crate) fn set_out_of_date(&mut self, index: usize, reason: Option<OutOfDate>) {
        let object = &self.state.objects[index];
        if object.out_of_date == reason {
            return;
        }
        let id = object.id;
        std::sync::Arc::make_mut(&mut self.state.objects[index]).out_of_date = reason;
        if let Some(reason) = reason {
            self.out_of_date_new.push((id, reason));
        }
    }
}

impl Object {
    /// The colour it is drawn in: its parent's when it takes it from its parent, else its own, else
    /// its layer's. `parent` is the colour its parent is drawn in, if it has one.
    #[must_use]
    pub fn drawn_colour(&self, layer: [f32; 3], parent: Option<[f32; 3]>) -> [f32; 3] {
        match (self.colour_source, parent) {
            (AttributeSource::Parent, Some(parent)) => parent,
            _ => self.colour.unwrap_or(layer),
        }
    }
}

#[cfg(test)]
mod drawn_colour_tests {
    use super::*;

    fn object() -> Object {
        let mut doc = crate::Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        (**doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("the object is there"))
        .clone()
    }

    #[test]
    fn an_object_with_no_colour_of_its_own_takes_its_layers() {
        let object = object();
        assert_eq!(object.drawn_colour([0.2, 0.4, 0.6], None), [0.2, 0.4, 0.6]);
    }

    #[test]
    fn its_own_colour_wins_over_its_layers() {
        let mut object = object();
        object.colour = Some([1.0, 0.0, 0.0]);
        assert_eq!(object.drawn_colour([0.2, 0.4, 0.6], None), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn one_that_takes_its_parents_colour_takes_it_over_its_own() {
        let mut object = object();
        object.colour = Some([1.0, 0.0, 0.0]);
        object.colour_source = AttributeSource::Parent;
        assert_eq!(
            object.drawn_colour([0.2, 0.4, 0.6], Some([0.0, 1.0, 0.0])),
            [0.0, 1.0, 0.0]
        );
    }

    #[test]
    fn with_no_parent_to_take_from_it_falls_back_to_its_own_colour() {
        let mut object = object();
        object.colour = Some([1.0, 0.0, 0.0]);
        object.colour_source = AttributeSource::Parent;
        assert_eq!(object.drawn_colour([0.2, 0.4, 0.6], None), [1.0, 0.0, 0.0]);
    }
}

impl Object {
    /// The linetype it is drawn with: its parent's when it takes it from its parent, else its own
    /// when it has one, else its layer's. `parent` is the linetype its parent is drawn with, if any.
    #[must_use]
    pub fn drawn_linetype(&self, layer: Linetype, parent: Option<Linetype>) -> Linetype {
        match (self.linetype_source, parent) {
            (AttributeSource::Parent, Some(parent)) => parent,
            _ if self.linetype.is_by_layer() => layer,
            _ => self.linetype.clone(),
        }
    }
}

#[cfg(test)]
mod drawn_linetype_tests {
    use super::*;

    #[test]
    fn a_parent_source_takes_the_parents_linetype() {
        let mut doc = crate::Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        let mut object = (**doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("there"))
        .clone();
        object.linetype = Linetype::Continuous;
        object.linetype_source = AttributeSource::Parent;
        assert_eq!(
            object.drawn_linetype(Linetype::ByLayer, Some(Linetype::Continuous)),
            Linetype::Continuous
        );
        assert_eq!(
            object.drawn_linetype(Linetype::Continuous, None),
            Linetype::Continuous
        );
    }
}

impl Object {
    /// The print width it is drawn at, in millimetres, or `None` for the default line: its parent's
    /// when it takes it from its parent, else its own, else its layer's. `parent` is the width its
    /// parent is drawn at, if it has a parent.
    #[must_use]
    pub fn drawn_print_width(
        &self,
        layer: Option<&crate::Layer>,
        parent: Option<Option<f64>>,
    ) -> Option<f64> {
        match (self.print_width_source, parent) {
            (AttributeSource::Parent, Some(parent)) => parent,
            _ => self.print_width.resolved(layer),
        }
    }
}

#[cfg(test)]
mod drawn_print_width_tests {
    use super::*;

    fn object() -> Object {
        let mut doc = crate::Document::default();
        let id = doc.add(curva_kernel::Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap());
        (**doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .expect("there"))
        .clone()
    }

    #[test]
    fn a_colour_from_an_old_file_is_still_drawn_though_its_source_is_layer() {
        let mut object = object();
        object.colour = Some([1.0, 0.0, 0.0]);
        assert_eq!(object.colour_source, AttributeSource::Layer);
        assert_eq!(object.drawn_colour([0.2, 0.4, 0.6], None), [1.0, 0.0, 0.0]);
    }

    #[test]
    fn a_width_from_a_parent_is_taken_over_its_own() {
        let mut object = object();
        object.print_width = PrintWidth::Millimetres(0.5);
        object.print_width_source = AttributeSource::Parent;
        assert_eq!(object.drawn_print_width(None, Some(Some(0.9))), Some(0.9));
        assert_eq!(object.drawn_print_width(None, None), Some(0.5));
    }
}

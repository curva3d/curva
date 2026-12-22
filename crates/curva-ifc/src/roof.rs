//! A roof (IfcRoof): its type with the layer set of its build-up, and its solids as faceted breps,
//! one for each layer's body, each styled with its material's colour and named for it.

use crate::brep::{Face, faceted_brep};
use crate::contexts::Contexts;
use crate::layers::layer_set;
use crate::step::{Arg, Writer};
use crate::{Ids, Layer, axis3, local_placement, product_definition, relate_by_type, type_object};

/// A roof, its bodies in millimetres, relative to its storey.
#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    /// The roof's name.
    pub name: String,
    /// The roof type's name; roofs with the same name share one IFCROOFTYPE.
    pub type_name: String,
    /// Its form: `shed`, `gable` or `hip`; anything else is written as not defined.
    pub form: String,
    /// Its layers, from the top down, with their thicknesses; empty writes no layer set.
    pub layers: Vec<Layer>,
    /// Its bodies, one for each layer.
    pub bodies: Vec<RoofBody>,
}

/// One body of a roof: a layer's solid, as the faces of a closed solid.
#[derive(Clone, Debug, PartialEq)]
pub struct RoofBody {
    /// The layer's material's name, which names the body.
    pub material: String,
    /// The material's colour, each channel from 0 to 1; `None` writes no style.
    pub colour: Option<[f64; 3]>,
    /// The body's faces, as [`crate::faceted_brep`] takes them.
    pub faces: Vec<Face>,
}

impl Roof {
    /// Lowers the roof by `by` millimetres, so its heights are measured from a storey that is that
    /// far above the model's zero.
    pub fn lower(&mut self, by: f64) {
        for face in self.bodies.iter_mut().flat_map(|b| b.faces.iter_mut()) {
            for corner in face.outer.iter_mut().chain(face.holes.iter_mut().flatten()) {
                corner[2] -= by;
            }
        }
    }
}

/// Writes the roofs of one storey and returns them, for the storey to contain.
pub(crate) fn write_roofs(
    w: &mut Writer,
    ids: &mut Ids,
    roofs: &[Roof],
    contexts: Contexts,
    storey_placement: u32,
) -> Vec<u32> {
    let mut written = Vec::new();
    for roof in roofs {
        let (typ, id) = write_roof(w, ids, roof, contexts, storey_placement);
        relate_by_type(w, ids, &[id], typ);
        written.push(id);
    }
    written
}

/// The roof's type, with its layer set, and the roof itself. Returns both.
fn write_roof(
    w: &mut Writer,
    ids: &mut Ids,
    roof: &Roof,
    contexts: Contexts,
    storey_placement: u32,
) -> (u32, u32) {
    let predefined_arg = [Arg::Enum(predefined(&roof.form))];
    let typ = type_object(w, ids, "IFCROOFTYPE", &roof.type_name, &predefined_arg);
    if !roof.layers.is_empty() {
        layer_set(w, ids, &roof.type_name, typ, &roof.layers);
    }
    let frame = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let mut items = Vec::new();
    let mut styled = Vec::new();
    for body in &roof.bodies {
        if let Some(brep) = faceted_brep(w, &body.faces) {
            items.push(Arg::Ref(brep));
            if let Some(colour) = body.colour {
                styled.push((brep, body.material.as_str(), colour));
            }
        }
    }
    for (brep, material, colour) in styled {
        styled_item(w, brep, material, colour);
    }
    let body = w.add(
        "IFCSHAPEREPRESENTATION",
        &[
            Arg::Ref(contexts.body),
            Arg::Text("Body".into()),
            Arg::Text("Brep".into()),
            Arg::List(items),
        ],
    );
    let shape = product_definition(w, &[body]);
    let g = ids.next();
    let id = w.add(
        "IFCROOF",
        &[
            Arg::Text(g),
            Arg::Nil,
            Arg::Text(roof.name.clone()),
            Arg::Nil,
            Arg::Nil,
            Arg::Ref(placement),
            Arg::Ref(shape),
            Arg::Nil,
            Arg::Enum(predefined(&roof.form)),
        ],
    );
    (typ, id)
}

/// Styles a body with its colour, and names it for its material (IFCSTYLEDITEM).
fn styled_item(w: &mut Writer, brep: u32, material: &str, colour: [f64; 3]) {
    let rgb = w.add(
        "IFCCOLOURRGB",
        &[
            Arg::Nil,
            Arg::Real(colour[0]),
            Arg::Real(colour[1]),
            Arg::Real(colour[2]),
        ],
    );
    let rendering = w.add(
        "IFCSURFACESTYLERENDERING",
        &[
            Arg::Ref(rgb),
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Nil,
            Arg::Enum("FLAT"),
        ],
    );
    let surface = w.add(
        "IFCSURFACESTYLE",
        &[
            Arg::Nil,
            Arg::Enum("BOTH"),
            Arg::List(vec![Arg::Ref(rendering)]),
        ],
    );
    let assignment = w.add(
        "IFCPRESENTATIONSTYLEASSIGNMENT",
        &[Arg::List(vec![Arg::Ref(surface)])],
    );
    w.add(
        "IFCSTYLEDITEM",
        &[
            Arg::Ref(brep),
            Arg::List(vec![Arg::Ref(assignment)]),
            Arg::Text(material.to_owned()),
        ],
    );
}

/// IFC's own name for a roof's form; anything else is not defined.
fn predefined(form: &str) -> &'static str {
    match form.to_ascii_lowercase().as_str() {
        "shed" => "SHED_ROOF",
        "gable" => "GABLE_ROOF",
        "hip" => "HIP_ROOF",
        _ => "NOTDEFINED",
    }
}

#[cfg(test)]
mod tests {
    use super::predefined;

    #[test]
    fn a_roof_form_is_its_ifc_predefined_type() {
        assert_eq!(predefined("shed"), "SHED_ROOF");
        assert_eq!(predefined("Gable"), "GABLE_ROOF");
        assert_eq!(predefined("hip"), "HIP_ROOF");
        assert_eq!(predefined("mansard"), "NOTDEFINED");
    }
}

//! A roof (IfcRoof): its solids as faceted breps, one for each body the roof is made of, in one
//! shape representation, on its storey, and its predefined type from its form.

use crate::brep::{Face, faceted_brep};
use crate::contexts::Contexts;
use crate::step::{Arg, Writer};
use crate::{Ids, axis3, local_placement, product_definition};

/// A roof, its solids given as planar faces in millimetres, relative to its storey.
#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    /// The roof's name.
    pub name: String,
    /// Its form: `shed`, `gable` or `hip`; anything else is written as not defined.
    pub form: String,
    /// Its solids: each a closed solid's faces, as [`crate::faceted_brep`] takes them.
    pub solids: Vec<Vec<Face>>,
}

impl Roof {
    /// Lowers the roof by `by` millimetres, so its heights are measured from a storey that is that
    /// far above the model's zero.
    pub fn lower(&mut self, by: f64) {
        for face in self.solids.iter_mut().flatten() {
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
    roofs
        .iter()
        .map(|roof| write_roof(w, ids, roof, contexts, storey_placement))
        .collect()
}

fn write_roof(
    w: &mut Writer,
    ids: &mut Ids,
    roof: &Roof,
    contexts: Contexts,
    storey_placement: u32,
) -> u32 {
    let frame = axis3(w, [0.0; 3], [1.0, 0.0, 0.0]);
    let placement = local_placement(w, Some(storey_placement), frame);
    let items: Vec<Arg> = roof
        .solids
        .iter()
        .filter_map(|faces| faceted_brep(w, faces))
        .map(Arg::Ref)
        .collect();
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
    w.add(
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
    )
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

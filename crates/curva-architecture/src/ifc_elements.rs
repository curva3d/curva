//! The document's railings and curtain walls as IFC (spec `docs/specs/railings.md`): the solids
//! OPO builds, meshed, as the shape of an IFCRAILING, or under an IFCCURTAINWALL.

use crate::railings::{self, Infill, PATH};
use crate::walls::{WallError, failed};
use curva_document::opo::OpoObject;
use curva_ifc::{Element, ElementClass, Mesh};
use curva_kernel::Body;

/// Every solid as one mesh, in millimetres. `unit_mm` is the model's unit.
pub(crate) fn merged(solids: &[Body], unit_mm: f64) -> Result<Mesh, WallError> {
    let mut mesh = Mesh::default();
    for body in solids {
        let made = body.mesh().map_err(failed)?;
        let first = u32::try_from(mesh.points.len()).map_err(failed)?;
        mesh.points
            .extend(made.positions.iter().map(|p| p.map(|c| c * unit_mm)));
        mesh.triangles
            .extend(made.triangles.iter().map(|t| t.map(|i| i + first)));
    }
    Ok(mesh)
}

/// The railing `object` as IFC writes it, `number` counting railings from 1. Heights are measured
/// from the model's zero.
pub(crate) fn railing(
    object: &OpoObject,
    unit_mm: f64,
    number: usize,
) -> Result<Element, WallError> {
    let path = object
        .inputs
        .get(PATH)
        .filter(|path| path.len() >= 2)
        .ok_or_else(|| WallError("it has no path".into()))?;
    let solids = railings::solids(path, &object.values, unit_mm)?;
    let mesh = merged(&solids, unit_mm)?;
    let predefined = match Infill::from_values(&object.values) {
        Infill::Handrail => "HANDRAIL",
        Infill::Glass => "BALUSTRADE",
        _ => "GUARDRAIL",
    };
    Ok(Element {
        class: ElementClass::Railing,
        name: format!("Railing {number}"),
        predefined: predefined.into(),
        object_type: None,
        body: vec![mesh],
        parts: Vec::new(),
        is_external: object
            .values
            .get("is_external")
            .and_then(serde_json::Value::as_bool),
    })
}

/// The element lifted by `by` millimetres.
pub(crate) fn lifted(element: &mut Element, by: f64) {
    let meshes = element
        .body
        .iter_mut()
        .chain(element.parts.iter_mut().map(|p| &mut p.mesh));
    for mesh in meshes {
        for p in &mut mesh.points {
            p[2] += by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::opo::OpoObject;

    #[test]
    #[ignore = "blocked on opo-format/library#211: OPO has no exact geometry for the railing top rail and panel steps yet"]
    fn a_railing_is_one_mesh_of_its_solids() {
        let path = vec![[0.0, 0.0, 500.0], [3000.0, 0.0, 500.0]];
        let object = OpoObject::new(railings::RAILING_TYPE).with_input(PATH, path);
        let element = railing(&object, 1.0, 1).expect("exports");
        assert_eq!(element.predefined, "GUARDRAIL");
        let mesh = &element.body[0];
        assert!(mesh.triangles.len() > 100, "{}", mesh.triangles.len());
        let top = mesh.points.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
        assert!((top - 1500.0).abs() < 30.0, "{top}");
        let mut lifted_element = element.clone();
        lifted(&mut lifted_element, -500.0);
        let low = lifted_element.body[0]
            .points
            .iter()
            .map(|p| p[2])
            .fold(f64::MAX, f64::min);
        assert!(low.abs() < 1.0, "{low}");
    }
}

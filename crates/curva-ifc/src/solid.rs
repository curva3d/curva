//! Any solid's faces written as an IFC shape: a triangulated face set (IfcTriangulatedFaceSet),
//! closed when the body is closed. Lengths are in millimetres, the unit the file declares, so a
//! model in other units is scaled by the caller's factor.

use std::collections::BTreeMap;

use crate::contexts::{Contexts, representation, sub_contexts};
use crate::step::{Arg, Writer};
use crate::storeys::{Storey, spatial_tree};
use crate::{Ids, axis3, local_placement, product_definition, relate_contained};
use curva_kernel::Body;

/// Writes the faces of `body` as an IfcTriangulatedFaceSet, with coordinates multiplied by `to_mm`
/// (millimetres per model unit), and returns the id of the IfcShapeRepresentation that holds it.
/// The body is written in its own coordinates: the element that uses the shape places it with its
/// ObjectPlacement (see [`product_placement`]).
///
/// # Errors
/// When the body cannot be meshed.
pub(crate) fn solid_shape(
    w: &mut Writer,
    contexts: Contexts,
    body: &Body,
    to_mm: f64,
) -> Result<u32, String> {
    let mesh = body.mesh().map_err(|e| e.0)?;
    let face_set = triangulated_face_set(w, &mesh.positions, &mesh.triangles, to_mm);
    Ok(representation(
        w,
        contexts.body,
        "Body",
        "Tessellation",
        face_set,
    ))
}

/// The placement of an element at `origin` (millimetres) in the frame of `relative_to`, for its
/// ObjectPlacement.
pub(crate) fn product_placement(w: &mut Writer, relative_to: u32, origin: [f64; 3]) -> u32 {
    let frame = axis3(w, origin, [1.0, 0.0, 0.0]);
    local_placement(w, Some(relative_to), frame)
}

/// The triangles of a mesh as an IFCTRIANGULATEDFACESET, closed when every edge is shared by
/// exactly two triangles (edges taken between positions, not between the copies a face's corners
/// make).
pub(crate) fn triangulated_face_set(
    w: &mut Writer,
    points: &[[f64; 3]],
    triangles: &[[u32; 3]],
    to_mm: f64,
) -> u32 {
    let args: Vec<Arg> = points
        .iter()
        .map(|p| Arg::List(p.iter().map(|v| Arg::Real(v * to_mm)).collect::<Vec<_>>()))
        .collect();
    let coords = w.add("IFCCARTESIANPOINTLIST3D", &[Arg::List(args)]);
    let indices: Vec<Arg> = triangles
        .iter()
        .map(|t| {
            Arg::List(
                t.iter()
                    .map(|&i| Arg::Int(i64::from(i) + 1))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let closed = is_closed(points, triangles);
    w.add(
        "IFCTRIANGULATEDFACESET",
        &[
            Arg::Ref(coords),
            Arg::Nil,
            // Closed is a plain logical (.T. or .F.) in IFC 4.3, not a typed IFCBOOLEAN(.T.).
            Arg::Enum(if closed { "T" } else { "F" }),
            Arg::List(indices),
            Arg::Nil,
        ],
    )
}

/// Whether every edge between two positions is shared by exactly two triangles.
fn is_closed(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> bool {
    // Positions that are the same point share one number, however many faces meet there.
    let mut same: BTreeMap<[u64; 3], usize> = BTreeMap::new();
    let key: Vec<usize> = points
        .iter()
        .map(|p| {
            let k = p.map(f64::to_bits);
            let next = same.len();
            *same.entry(k).or_insert(next)
        })
        .collect();
    let mut uses: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for t in triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let (a, b) = (key[a as usize], key[b as usize]);
            if a == b {
                return false;
            }
            *uses.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    !uses.is_empty() && uses.values().all(|&n| n == 2)
}

/// A solid written in a building file as an IfcBuildingElementProxy: its name, its description (the
/// layer it is on), and its body in model units; `to_mm` is millimetres per model unit.
#[derive(Clone)]
pub struct Proxy {
    /// The object's name, as the file shows it.
    pub name: String,
    /// What the object is on, such as its layer's path.
    pub description: String,
    /// The IFC class the solid is written as: `IFCSLAB` for a slab whose shape is kept, otherwise a
    /// building element proxy.
    pub class: &'static str,
    /// The solid.
    pub body: Body,
    /// Millimetres per model unit.
    pub to_mm: f64,
}

/// Writes each proxy into a storey at `placement` and returns the ids of those written. A body
/// that cannot be meshed is left out here; the caller has said so before.
pub(crate) fn write_proxies(
    w: &mut Writer,
    ids: &mut Ids,
    contexts: Contexts,
    placement: u32,
    proxies: &[Proxy],
) -> Vec<u32> {
    let mut written = Vec::with_capacity(proxies.len());
    for proxy in proxies {
        let Ok(rep) = solid_shape(w, contexts, &proxy.body, proxy.to_mm) else {
            continue;
        };
        let at = product_placement(w, placement, [0.0; 3]);
        let shape = product_definition(w, &[rep]);
        let g = ids.next();
        let id = w.add(
            proxy.class,
            &[
                Arg::Text(g),
                Arg::Nil,
                Arg::Text(proxy.name.clone()),
                Arg::Text(proxy.description.clone()),
                Arg::Nil,
                Arg::Ref(at),
                Arg::Ref(shape),
                Arg::Nil,
                Arg::Nil,
            ],
        );
        written.push(id);
    }
    written
}

/// A file of solids, one IfcBuildingElementProxy each with its name, in one storey, for the
/// faces-only writer. `parts` are the bodies in model units, named; `to_mm` is millimetres per
/// model unit.
///
/// # Errors
/// When a body cannot be meshed.
pub fn solids_view(
    name: &str,
    time_stamp: &str,
    parts: &[(&str, &Body)],
    to_mm: f64,
) -> Result<String, String> {
    let mut w = Writer::default();
    let mut ids = Ids::default();
    let world = axis3(&mut w, [0.0; 3], [1.0, 0.0, 0.0]);
    let context = w.add(
        "IFCGEOMETRICREPRESENTATIONCONTEXT",
        &[
            Arg::Nil,
            Arg::Text("Model".into()),
            Arg::Int(3),
            Arg::Real(1e-5),
            Arg::Ref(world),
            Arg::Nil,
        ],
    );
    let units = crate::units(&mut w);
    let storey = Storey {
        name: "Ground floor",
        elevation: 0.0,
        walls: &[],
    };
    let written = spatial_tree(&mut w, &mut ids, name, &[storey], context, world, units);
    let contexts = sub_contexts(&mut w, context);
    let (placement, storey_id) = written[0];
    let mut contained = Vec::with_capacity(parts.len());
    for (part_name, body) in parts {
        let at = product_placement(&mut w, placement, [0.0; 3]);
        let rep = solid_shape(&mut w, contexts, body, to_mm)?;
        let shape = product_definition(&mut w, &[rep]);
        let g = ids.next();
        let id = w.add(
            "IFCBUILDINGELEMENTPROXY",
            &[
                Arg::Text(g),
                Arg::Nil,
                Arg::Text((*part_name).to_owned()),
                Arg::Nil,
                Arg::Nil,
                Arg::Ref(at),
                Arg::Ref(shape),
                Arg::Nil,
                Arg::Nil,
            ],
        );
        contained.push(id);
    }
    relate_contained(&mut w, &mut ids, storey_id, &contained);
    Ok(w.file(&crate::header(time_stamp)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The coordinates and triangles of the first face set in a file, in the file's millimetres.
    fn face_set_of(text: &str) -> (Vec<[f64; 3]>, Vec<[usize; 3]>, bool) {
        let numbers = |s: &str| -> Vec<f64> {
            s.split(|c: char| !(c.is_ascii_digit() || "+-.eE".contains(c)))
                .filter_map(|t| t.parse::<f64>().ok())
                .collect()
        };
        let list = text
            .lines()
            .find(|l| l.contains("IFCCARTESIANPOINTLIST3D"))
            .expect("a point list");
        let body = &list[list.find("((").expect("points") + 1..list.rfind("))").expect("end")];
        let flat = numbers(body);
        let points: Vec<[f64; 3]> = flat.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
        let face = text
            .lines()
            .find(|l| l.contains("IFCTRIANGULATEDFACESET"))
            .expect("a face set");
        let closed = face.contains(",.T.,");
        let start = face
            .find(",((")
            .map(|i| i + 2)
            .or_else(|| face.find(",(("))
            .expect("indices");
        let indices = &face[start..face.rfind("),$)").unwrap_or(face.len())];
        let triangles: Vec<[usize; 3]> = indices
            .split("),(")
            .map(|t| {
                let v: Vec<usize> = t
                    .split(|c: char| !c.is_ascii_digit())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                [v[0] - 1, v[1] - 1, v[2] - 1]
            })
            .collect();
        (points, triangles, closed)
    }

    fn volume(points: &[[f64; 3]], triangles: &[[usize; 3]]) -> f64 {
        triangles
            .iter()
            .map(|t| {
                let (a, b, c) = (points[t[0]], points[t[1]], points[t[2]]);
                let cross = [
                    b[1] * c[2] - b[2] * c[1],
                    b[2] * c[0] - b[0] * c[2],
                    b[0] * c[1] - b[1] * c[0],
                ];
                (a[0] * cross[0] + a[1] * cross[1] + a[2] * cross[2]) / 6.0
            })
            .sum()
    }

    #[test]
    fn a_closed_solid_in_millimetres_reads_back_with_its_volume_and_position() {
        let cube = Body::cuboid([10.0, 0.0, 0.0], [10.0; 3]).unwrap();
        let text = solids_view("Model", "2026-12-23T00:00:00", &[("Cube", &cube)], 1.0).unwrap();
        let (points, triangles, closed) = face_set_of(&text);
        assert!(closed, "a cube is closed");
        let expected = cube.volume().unwrap();
        let got = volume(&points, &triangles);
        assert!(
            (got - expected).abs() / expected < 1e-6,
            "{got} vs {expected}"
        );
        let min_x = points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        assert!(
            (min_x - 10.0).abs() < 1e-9,
            "the cube starts at x = 10 mm: {min_x}"
        );
        assert!(text.contains("FILE_SCHEMA(('IFC4X3_ADD2'));"));
        assert!(text.contains("'Cube'"));
        // Closed is a plain logical, .T. (the validator rejects it typed as IFCBOOLEAN(.T.)).
        let face = text
            .lines()
            .find(|l| l.contains("IFCTRIANGULATEDFACESET"))
            .expect("a face set");
        assert!(face.contains(",.T.,"), "{face}");
        assert!(!face.contains("IFCBOOLEAN"), "{face}");
    }

    #[test]
    fn a_model_in_metres_is_written_in_millimetres() {
        // A 2 m cube, its corner 3 m along x: in the file, 2000 mm with its corner at 3000 mm.
        let cube = Body::cuboid([3.0, 0.0, 0.0], [2.0; 3]).unwrap();
        let text = solids_view("Model", "2026-12-23T00:00:00", &[("Cube", &cube)], 1000.0).unwrap();
        let (points, triangles, closed) = face_set_of(&text);
        assert!(closed);
        let expected = 8.0e9; // 8 m^3 in mm^3
        let got = volume(&points, &triangles);
        assert!(
            (got - expected).abs() / expected < 1e-6,
            "{got} vs {expected}"
        );
        let min_x = points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        assert!((min_x - 3000.0).abs() < 1e-6, "{min_x}");
    }

    #[test]
    fn a_sphere_reads_back_close_to_its_volume() {
        let ball = Body::sphere([0.0; 3], 500.0).unwrap();
        let text = solids_view("Model", "2026-12-23T00:00:00", &[("Ball", &ball)], 1.0).unwrap();
        let (points, triangles, closed) = face_set_of(&text);
        assert!(closed);
        let expected = ball.volume().unwrap();
        let got = volume(&points, &triangles);
        assert!(
            (got - expected).abs() / expected < 0.02,
            "{got} vs {expected}"
        );
    }
}

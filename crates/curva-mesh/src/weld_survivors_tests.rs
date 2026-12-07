//! Which copy of each point Rhino 8's Weld keeps, as measured on 5 and 6 December 2026: a 2 × 2
//! grid with every face apart, in two face orders, and parts of a hexagonal prism with every face
//! apart (the full prism's bottom cap still differs; see the module notes).

use crate::{Mesh, Point};
use std::collections::BTreeMap;

/// Each group of joined points and the one kept, as "a/b/c->k", groups in order of their first
/// point: the form the Rhino measurements were written in.
fn survivors(mesh: &Mesh, angle: f64) -> String {
    let (mut welding, _) = mesh.welding(angle);
    let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for v in 0..mesh.vertex_count() as u32 {
        groups.entry(welding.root(v)).or_default().push(v);
    }
    let mut joined: Vec<(Vec<u32>, u32)> = groups
        .into_iter()
        .filter(|(_, g)| g.len() > 1)
        .map(|(kept, g)| (g, kept))
        .collect();
    joined.sort();
    let shown: Vec<String> = joined
        .iter()
        .map(|(g, kept)| {
            let g: Vec<String> = g.iter().map(u32::to_string).collect();
            format!("{}->{kept}", g.join("/"))
        })
        .collect();
    shown.join(" ")
}

/// Faces of their own points each, in the order given.
fn apart(faces: &[Vec<Point>]) -> Mesh {
    let mut points = Vec::new();
    let mut corners = Vec::new();
    for face in faces {
        let first = points.len() as u32;
        points.extend(face.iter().copied());
        corners.push((first..points.len() as u32).collect::<Vec<u32>>());
    }
    Mesh::new(points, &corners).unwrap()
}

fn grid(corners: [(f64, f64); 4]) -> Mesh {
    let squares: Vec<Vec<Point>> = corners
        .iter()
        .map(|&(x, y)| {
            vec![
                [x, y, 0.0],
                [x + 1.0, y, 0.0],
                [x + 1.0, y + 1.0, 0.0],
                [x, y + 1.0, 0.0],
            ]
        })
        .collect();
    apart(&squares)
}

#[test]
fn a_grid_apart_keeps_rhinos_copies() {
    // Rhino 8's Weld at 180°, and WeldVertices at the middle point, gave these.
    let forward = grid([(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
    assert_eq!(
        survivors(&forward, 180.0),
        "1/4->4 2/7/9/12->7 3/8->8 6/13->6 10/15->15"
    );
    let backward = grid([(1.0, 1.0), (0.0, 1.0), (1.0, 0.0), (0.0, 0.0)]);
    assert_eq!(
        survivors(&backward, 180.0),
        "0/5/11/14->11 1/10->10 3/6->3 4/15->4 8/13->8"
    );
}

/// The prism's faces by name (`Q` sides, `T` top, `B` bottom, numbered round), with all 60 of
/// its points kept, as in the measurements.
fn prism_parts() -> (Vec<String>, Vec<Vec<Point>>) {
    let ring: Vec<(f64, f64)> = (0..6)
        .map(|k| {
            let a = f64::from(k) * std::f64::consts::PI / 3.0;
            (a.cos(), a.sin())
        })
        .collect();
    let mut names = Vec::new();
    let mut faces = Vec::new();
    for k in 0..6 {
        let (a, b) = (ring[k], ring[(k + 1) % 6]);
        names.extend([format!("Q{k}"), format!("T{k}"), format!("B{k}")]);
        faces.push(vec![
            [a.0, a.1, 0.0],
            [b.0, b.1, 0.0],
            [b.0, b.1, 2.0],
            [a.0, a.1, 2.0],
        ]);
        faces.push(vec![[0.0, 0.0, 2.0], [a.0, a.1, 2.0], [b.0, b.1, 2.0]]);
        faces.push(vec![[0.0, 0.0, 0.0], [b.0, b.1, 0.0], [a.0, a.1, 0.0]]);
    }
    (names, faces)
}

#[test]
fn parts_of_a_prism_apart_keep_rhinos_copies() {
    let (names, faces) = prism_parts();
    let whole = apart(&faces);
    let picked = |list: &str| {
        let corners: Vec<Vec<u32>> = list
            .split(' ')
            .map(|n| {
                whole
                    .faces()
                    .nth(names.iter().position(|x| x == n).unwrap())
                    .unwrap()
                    .to_vec()
            })
            .collect();
        Mesh::new(whole.vertices().to_vec(), &corners).unwrap()
    };
    let mut backward: Vec<Vec<u32>> = whole.faces().map(<[u32]>::to_vec).collect();
    backward.reverse();
    assert_eq!(
        survivors(
            &Mesh::new(whole.vertices().to_vec(), &backward).unwrap(),
            10.0
        ),
        "4/14/24/34/44/54->14 5/56->5 6/15->15 7/17/27/37/47/57->57 8/19->8 9/58->58 16/25->16 \
         18/29->29 26/35->26 28/39->39 36/45->36 38/49->49 46/55->46 48/59->59"
    );
    for (list, rhino) in [
        ("B0 B5", "7/57->7 9/58->9"),
        ("B5 B0", "7/57->7 9/58->9"),
        ("B0 B1", "7/17->17 8/19->19"),
        ("B1 B0", "7/17->17 8/19->19"),
        ("B0 B1 B5", "7/17/57->17 8/19->19 9/58->9"),
        ("B0 B5 B1", "7/17/57->17 8/19->19 9/58->9"),
        ("B1 B0 B5", "7/17/57->17 8/19->19 9/58->9"),
        (
            "B0 B1 B2 B3 B4 B5",
            "7/17/27/37/47/57->17 8/19->19 9/58->9 18/29->18 28/39->39 38/49->49 48/59->59",
        ),
        ("Q0 B0 B5", "7/57->57 9/58->58"),
        (
            "Q0 B0 B1 B2 B3 B4 B5",
            "7/17/27/37/47/57->57 8/19->8 9/58->58 18/29->29 28/39->39 38/49->49 48/59->59",
        ),
        ("T0 T1", "4/14->4 6/15->6"),
        ("T1 T0", "4/14->4 6/15->6"),
        ("T0 T5", "4/54->54 5/56->56"),
        ("T0 T1 T5", "4/14/54->54 5/56->56 6/15->6"),
        (
            "T0 T1 T2 T3 T4 T5",
            "4/14/24/34/44/54->54 5/56->56 6/15->6 16/25->16 26/35->26 36/45->36 46/55->55",
        ),
        ("Q0 T0 T1", "4/14->14 6/15->15"),
        (
            "Q0 T0 T1 T2 T3 T4 T5",
            "4/14/24/34/44/54->14 5/56->5 6/15->15 16/25->16 26/35->26 36/45->36 46/55->46",
        ),
    ] {
        assert_eq!(survivors(&picked(list), 10.0), rhino, "{list}");
    }
    let cap = |letter: char| {
        let alone: Vec<Vec<Point>> = names
            .iter()
            .zip(&faces)
            .filter(|(n, _)| n.starts_with(letter))
            .map(|(_, f)| f.clone())
            .collect();
        survivors(&apart(&alone), 10.0)
    };
    assert_eq!(
        cap('B'),
        "0/3/6/9/12/15->3 1/5->5 2/16->2 4/8->4 7/11->11 10/14->14 13/17->17"
    );
    assert_eq!(
        cap('T'),
        "0/3/6/9/12/15->15 1/17->17 2/4->2 5/7->5 8/10->8 11/13->11 14/16->16"
    );
}

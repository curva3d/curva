//! A closed solid as IFC's faceted brep (`IfcFacetedBrep`, in the IFC4X3 schema Curva writes): each
//! planar face as one polygon with its holes, the faces closing a shell. Any closed solid can be
//! written this way once its faces are given as polygons: a roof, a stair or a curtain wall.

use crate::step::{Arg, Writer};

/// One planar face of a solid, in the model's length unit (millimetres for the IFC writer). `outer`
/// runs round the outside of the face and each of `holes` round a hole in it. Seen from outside the
/// solid, the outer loop runs counter-clockwise by the right hand rule, so its normal points out; a
/// hole runs the other way.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// The corners of the outside, in order, the last not repeating the first.
    pub outer: Vec<[f64; 3]>,
    /// The corners of each hole in the face, in order.
    pub holes: Vec<Vec<[f64; 3]>>,
}

/// Writes `faces` as a closed shell and the faceted brep it bounds, and returns the brep's number.
/// Faces whose outside has fewer than three corners are left out. `None` when none is left, so
/// there is nothing to write.
pub fn faceted_brep(w: &mut Writer, faces: &[Face]) -> Option<u32> {
    let faces: Vec<Arg> = faces
        .iter()
        .filter(|face| face.outer.len() >= 3)
        .map(|face| Arg::Ref(write_face(w, face)))
        .collect();
    if faces.is_empty() {
        return None;
    }
    let shell = w.add("IFCCLOSEDSHELL", &[Arg::List(faces)]);
    Some(w.add("IFCFACETEDBREP", &[Arg::Ref(shell)]))
}

/// One `IFCFACE`: its outside first, then each hole with three corners or more.
fn write_face(w: &mut Writer, face: &Face) -> u32 {
    let mut bounds = vec![Arg::Ref(write_bound(w, "IFCFACEOUTERBOUND", &face.outer))];
    for hole in face.holes.iter().filter(|hole| hole.len() >= 3) {
        bounds.push(Arg::Ref(write_bound(w, "IFCFACEBOUND", hole)));
    }
    w.add("IFCFACE", &[Arg::List(bounds)])
}

/// A face's bound: its loop of corners, in the same sense.
fn write_bound(w: &mut Writer, entity: &str, corners: &[[f64; 3]]) -> u32 {
    let points: Vec<Arg> = corners
        .iter()
        .map(|corner| Arg::Ref(cartesian(w, corner)))
        .collect();
    let looped = w.add("IFCPOLYLOOP", &[Arg::List(points)]);
    w.add(entity, &[Arg::Ref(looped), Arg::Enum("T")])
}

fn cartesian(w: &mut Writer, at: &[f64; 3]) -> u32 {
    w.add(
        "IFCCARTESIANPOINT",
        &[Arg::List(at.iter().map(|&v| Arg::Real(v)).collect())],
    )
}

#[cfg(test)]
mod tests {
    use super::{Face, faceted_brep};
    use crate::step::Writer;
    use std::collections::HashMap;

    /// A value read back from STEP text.
    #[derive(Clone, Debug, PartialEq)]
    enum Value {
        Ref(u32),
        Num(f64),
        Flag(bool),
        List(Vec<Value>),
        Other,
    }

    /// Parses one value starting at `*i`, skipping nothing before it.
    fn value(s: &[u8], i: &mut usize) -> Value {
        match s[*i] {
            b'(' => {
                *i += 1;
                let mut items = Vec::new();
                loop {
                    if s[*i] == b')' {
                        *i += 1;
                        break;
                    }
                    items.push(value(s, i));
                    if s[*i] == b',' {
                        *i += 1;
                    }
                }
                Value::List(items)
            }
            b'#' => {
                *i += 1;
                let start = *i;
                while s[*i].is_ascii_digit() {
                    *i += 1;
                }
                Value::Ref(std::str::from_utf8(&s[start..*i]).unwrap().parse().unwrap())
            }
            b'.' => {
                *i += 1;
                let start = *i;
                while s[*i] != b'.' {
                    *i += 1;
                }
                let word = &s[start..*i];
                *i += 1;
                match word {
                    b"T" => Value::Flag(true),
                    b"F" => Value::Flag(false),
                    _ => Value::Other,
                }
            }
            b'$' => {
                *i += 1;
                Value::Other
            }
            _ => {
                let start = *i;
                while *i < s.len()
                    && (s[*i].is_ascii_digit() || matches!(s[*i], b'-' | b'+' | b'.' | b'e' | b'E'))
                {
                    *i += 1;
                }
                Value::Num(std::str::from_utf8(&s[start..*i]).unwrap().parse().unwrap())
            }
        }
    }

    /// Every entity of a STEP file by its number: its type and its arguments.
    fn entities(text: &str) -> HashMap<u32, (String, Vec<Value>)> {
        text.lines()
            .filter(|line| line.starts_with('#'))
            .map(|line| {
                let (id, rest) = line[1..].split_once('=').unwrap();
                let open = rest.find('(').unwrap();
                let args = match value(rest[open..].as_bytes(), &mut 0) {
                    Value::List(items) => items,
                    other => panic!("arguments of {line}: {other:?}"),
                };
                (id.parse().unwrap(), (rest[..open].to_owned(), args))
            })
            .collect()
    }

    /// The faces of the brep that `text` holds, read back from its entities.
    fn read_back(text: &str) -> Vec<Face> {
        let all = entities(text);
        let (brep_args, shell) = all
            .values()
            .find(|(name, _)| name == "IFCFACETEDBREP")
            .map(|(_, args)| (args.clone(), args[0].clone()))
            .expect("a faceted brep");
        assert_eq!(brep_args.len(), 1);
        let Value::Ref(shell) = shell else {
            panic!("the brep's shell");
        };
        let Value::List(faces) = &all[&shell].1[0] else {
            panic!("the shell's faces");
        };
        faces
            .iter()
            .map(|face| {
                let Value::Ref(face) = face else {
                    panic!("a face");
                };
                let Value::List(bounds) = &all[face].1[0] else {
                    panic!("a face's bounds");
                };
                let mut loops: Vec<(String, Vec<[f64; 3]>)> = bounds
                    .iter()
                    .map(|bound| {
                        let Value::Ref(bound) = bound else {
                            panic!("a bound");
                        };
                        let (name, args) = &all[bound];
                        assert_eq!(args[1], Value::Flag(true), "bounds keep their sense");
                        let Value::Ref(looped) = args[0] else {
                            panic!("a loop");
                        };
                        let Value::List(points) = &all[&looped].1[0] else {
                            panic!("a loop's points");
                        };
                        let corners = points
                            .iter()
                            .map(|point| {
                                let Value::Ref(point) = point else {
                                    panic!("a point");
                                };
                                let Value::List(xyz) = &all[point].1[0] else {
                                    panic!("a point's coordinates");
                                };
                                let mut at = [0.0; 3];
                                for (k, v) in xyz.iter().enumerate() {
                                    let Value::Num(v) = v else {
                                        panic!("a coordinate");
                                    };
                                    at[k] = *v;
                                }
                                at
                            })
                            .collect();
                        (name.clone(), corners)
                    })
                    .collect();
                assert_eq!(loops[0].0, "IFCFACEOUTERBOUND", "the outside comes first");
                let outer = loops.remove(0).1;
                Face {
                    outer,
                    holes: loops.into_iter().map(|(_, corners)| corners).collect(),
                }
            })
            .collect()
    }

    /// The sum of a loop's cross products: twice its area, in the direction of its normal.
    fn newell(corners: &[[f64; 3]]) -> [f64; 3] {
        let mut n = [0.0; 3];
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        n
    }

    fn length(v: [f64; 3]) -> f64 {
        (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
    }

    fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    /// Whether every directed edge of the faces has its opposite edge once, and no other: a closed
    /// shell, each edge shared by two faces that run it in opposite senses.
    fn is_closed(faces: &[Face]) -> bool {
        let key = |p: &[f64; 3]| p.map(f64::to_bits);
        let mut edges: HashMap<([u64; 3], [u64; 3]), usize> = HashMap::new();
        for face in faces {
            let loops = std::iter::once(&face.outer).chain(&face.holes);
            for corners in loops {
                for (i, a) in corners.iter().enumerate() {
                    let b = &corners[(i + 1) % corners.len()];
                    *edges.entry((key(a), key(b))).or_insert(0) += 1;
                }
            }
        }
        edges
            .iter()
            .all(|(&(a, b), &count)| count == 1 && edges.get(&(b, a)) == Some(&1))
    }

    /// The volume the faces enclose, by the divergence theorem: each planar face contributes its
    /// distance from the origin along its outward normal, times its area (holes taken out), over 3.
    fn volume(faces: &[Face]) -> f64 {
        faces
            .iter()
            .map(|face| {
                let n = newell(&face.outer);
                let outer_area = length(n) / 2.0;
                let hole_area: f64 = face.holes.iter().map(|h| length(newell(h)) / 2.0).sum();
                let unit = [n[0] / length(n), n[1] / length(n), n[2] / length(n)];
                dot(unit, face.outer[0]) * (outer_area - hole_area) / 3.0
            })
            .sum()
    }

    /// The corners of a rectangle on the plane `axis = at`, in order; `lo` and `hi` are its corners
    /// on the other two axes, in that order.
    fn plane(axis: usize, at: f64, lo: [f64; 2], hi: [f64; 2]) -> Vec<[f64; 3]> {
        let (u, v) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        [
            (lo[0], lo[1]),
            (hi[0], lo[1]),
            (hi[0], hi[1]),
            (lo[0], hi[1]),
        ]
        .map(|(a, b)| {
            let mut p = [0.0; 3];
            p[axis] = at;
            p[u] = a;
            p[v] = b;
            p
        })
        .to_vec()
    }

    /// The loop turned, if need be, so its normal points along `normal`.
    fn facing(mut corners: Vec<[f64; 3]>, normal: [f64; 3]) -> Vec<[f64; 3]> {
        if dot(newell(&corners), normal) < 0.0 {
            corners.reverse();
        }
        corners
    }

    /// A box from the origin to `size`, with a square hole of `hole` (a pair of corners in x and y)
    /// through it when there is one.
    fn box_with_hole(size: [f64; 3], hole: Option<[[f64; 2]; 2]>) -> Vec<Face> {
        let [sx, sy, sz] = size;
        let outside = |axis: usize, at: f64, normal: [f64; 3]| {
            let (lo, hi) = match axis {
                0 => ([0.0, 0.0], [sy, sz]),
                1 => ([0.0, 0.0], [sx, sz]),
                _ => ([0.0, 0.0], [sx, sy]),
            };
            facing(plane(axis, at, lo, hi), normal)
        };
        let mut faces = vec![
            Face {
                outer: outside(2, sz, [0.0, 0.0, 1.0]),
                holes: Vec::new(),
            },
            Face {
                outer: outside(2, 0.0, [0.0, 0.0, -1.0]),
                holes: Vec::new(),
            },
            Face {
                outer: outside(0, 0.0, [-1.0, 0.0, 0.0]),
                holes: Vec::new(),
            },
            Face {
                outer: outside(0, sx, [1.0, 0.0, 0.0]),
                holes: Vec::new(),
            },
            Face {
                outer: outside(1, 0.0, [0.0, -1.0, 0.0]),
                holes: Vec::new(),
            },
            Face {
                outer: outside(1, sy, [0.0, 1.0, 0.0]),
                holes: Vec::new(),
            },
        ];
        if let Some([[x0, y0], [x1, y1]]) = hole {
            // The top and bottom each take the hole out; its four walls face into it.
            let top = facing(plane(2, sz, [x0, y0], [x1, y1]), [0.0, 0.0, -1.0]);
            let bottom = facing(plane(2, 0.0, [x0, y0], [x1, y1]), [0.0, 0.0, 1.0]);
            faces[0].holes.push(top);
            faces[1].holes.push(bottom);
            let walls = [
                (0, x0, [1.0, 0.0, 0.0], [y0, 0.0], [y1, sz]),
                (0, x1, [-1.0, 0.0, 0.0], [y0, 0.0], [y1, sz]),
                (1, y0, [0.0, 1.0, 0.0], [x0, 0.0], [x1, sz]),
                (1, y1, [0.0, -1.0, 0.0], [x0, 0.0], [x1, sz]),
            ];
            for (axis, at, normal, lo, hi) in walls {
                faces.push(Face {
                    outer: facing(plane(axis, at, lo, hi), normal),
                    holes: Vec::new(),
                });
            }
        }
        faces
    }

    #[test]
    fn a_cube_is_written_as_a_closed_brep_of_its_six_faces_with_its_volume() {
        let faces = box_with_hole([2.0, 2.0, 2.0], None);
        let mut w = Writer::default();
        assert!(faceted_brep(&mut w, &faces).is_some());
        assert!(w.problems().is_empty(), "{:?}", w.problems());
        let text = w.file("FILE_SCHEMA(('IFC4X3_ADD2'));\n");
        assert_eq!(text.matches("=IFCFACE(").count(), 6, "{text}");
        let back = read_back(&text);
        assert_eq!(back.len(), 6);
        assert!(is_closed(&back), "the shell is not closed");
        assert!((volume(&back) - 8.0).abs() < 1e-9, "{}", volume(&back));
    }

    #[test]
    fn a_box_with_a_hole_through_it_is_written_with_the_holes_and_reads_back_closed() {
        // A 4 by 4 by 2 box with a 1 by 1 hole through it: 32 less 2 is 30.
        let faces = box_with_hole([4.0, 4.0, 2.0], Some([[1.5, 1.5], [2.5, 2.5]]));
        let mut w = Writer::default();
        assert!(faceted_brep(&mut w, &faces).is_some());
        let text = w.file("FILE_SCHEMA(('IFC4X3_ADD2'));\n");
        assert_eq!(text.matches("=IFCFACEBOUND(").count(), 2, "the two holes");
        assert_eq!(text.matches("=IFCFACEOUTERBOUND(").count(), 10);
        let back = read_back(&text);
        assert_eq!(back.len(), 10);
        assert!(is_closed(&back), "the shell is not closed");
        assert!((volume(&back) - 30.0).abs() < 1e-9, "{}", volume(&back));
    }

    #[test]
    fn faces_without_three_corners_are_left_out_and_nothing_is_written_for_none() {
        let mut w = Writer::default();
        let nothing = [Face {
            outer: vec![[0.0; 3], [1.0, 0.0, 0.0]],
            holes: Vec::new(),
        }];
        assert_eq!(faceted_brep(&mut w, &nothing), None);
        assert!(
            w.file("FILE_SCHEMA(('IFC4X3_ADD2'));\n")
                .matches("IFCFACETEDBREP")
                .count()
                == 0
        );
    }
}

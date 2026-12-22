//! Rhino 8's `MeshSplit` (#847), on `curva-mesh`'s `mesh_split.rs`: meshes cut into pieces along
//! where other objects cut them. Measured on 7 December 2026:
//!
//! - The meshes to split, then the cutting objects: meshes; surfaces, solids and SubDs, meshed in
//!   memory; and curves, which cut as walls standing on them along the construction plane's Z, as
//!   far as the meshes reach either way (S8, V1).
//! - The pieces take the mesh's place, on its layer; the cutters stay. "One mesh was split into a
//!   total of N meshes."
//! - `Tolerance`, at the first prompt: Auto takes points 1e-7 apart as one, Document the model's
//!   tolerance, Zero none, as in `MeshIntersect`.
//! - `CoplanarFaces`: Keep or Drop. Rhino 8 split the same either way (S9, S10, C1, C2, K, L), and
//!   so does Curva.
//! - `CreateNgons`: each part of a cut face is one face, where it can be; No leaves its triangles.
//! - `DiscardUnsplitMeshes`: Yes gives back only meshes cut into more pieces than they were in,
//!   and when there are none says "No meshes were split. Try setting DiscardUnsplitMeshes=No to get
//!   the intermediate results."; No gives back a mesh cut only partway too, its cuts in its faces.
//! - `PermitSplittingInputsWithEachOther`, offered at the second prompt when two or more meshes are
//!   to be split: they may then be chosen as cutters too, and each is cut by the others (P4).
//!   Without it they cannot be chosen there (P5).
//!
//! Where Curva differs: the pieces after the first take the mesh's layer but not its name and
//! colour, which Rhino gives them all (A1). Rhino's walls from curves are meshes of its own making,
//! which put points beside Curva's (V1: at 0.2451 beside 0.25). The message for several meshes was
//! not measured. IP, the temporary infinite plane at the cutter prompt, is not offered; nor is
//! Rhino's warning that unwelded meshes need a cleanup. Surfaces are meshed with the settings
//! meshing last used. The geometry's differences are in `mesh_split.rs`.

use super::meshing::{mesh_objects, remembered_settings};
use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Curve, Point, cross, dot, unit};
use curva_mesh::{Mesh, SplitOptions, split_mesh};

const TOLERANCE: &str = "Tolerance";
const COPLANAR_FACES: &str = "CoplanarFaces";
const CREATE_NGONS: &str = "CreateNgons";
const DISCARD_UNSPLIT: &str = "DiscardUnsplitMeshes";
const EACH_OTHER: &str = "PermitSplittingInputsWithEachOther";
/// `Tolerance`'s choices, as Rhino 8 lists them.
const TOLERANCES: [&str; 3] = ["Auto", "Document", "Zero"];
/// `CoplanarFaces`' choices, as Rhino 8 lists them.
const COPLANAR_CHOICES: [&str; 2] = ["Drop", "Keep"];
/// `Tolerance=Auto`'s distance: Rhino 8 says it merges features to 1e-7 units.
const AUTO: f64 = 1e-7;
/// The options at the first prompt, as Rhino 8 offers them.
const FIRST: [&str; 4] = [TOLERANCE, COPLANAR_FACES, CREATE_NGONS, DISCARD_UNSPLIT];

/// Rhino's `MeshSplit`: meshes cut into pieces by other objects.
#[derive(Default)]
pub struct MeshSplit;

impl Recipe for MeshSplit {
    const NAME: &'static str = "meshsplit";
    // Rhino 8's options and their first choices, measured.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(TOLERANCE, "Auto"),
        OptionDef::name(COPLANAR_FACES, "Keep"),
        OptionDef::toggle(CREATE_NGONS, true),
        OptionDef::toggle(DISCARD_UNSPLIT, true),
        OptionDef::mode(EACH_OTHER),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let choices: &[&str] = match option {
            TOLERANCE => &TOLERANCES,
            COPLANAR_FACES => &COPLANAR_CHOICES,
            _ => return None,
        };
        Some(choices.iter().map(|&c| c.to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::objects("prompt.meshsplit.objects").offering(&FIRST)];
        if cx.values.is_empty() {
            return steps;
        }
        let cutters = StepDef::objects("prompt.meshsplit.cutters");
        // As Rhino 8: the meshes to split may be cutters only once the option is chosen, which
        // then offers Tolerance again.
        steps.push(if cx.mode == Some(EACH_OTHER) {
            cutters.offering(&FIRST)
        } else if meshes(cx, 0).count() > 1 {
            let offered = [COPLANAR_FACES, CREATE_NGONS, DISCARD_UNSPLIT, EACH_OTHER];
            cutters.apart().offering(&offered)
        } else {
            cutters
                .apart()
                .offering(&[COPLANAR_FACES, CREATE_NGONS, DISCARD_UNSPLIT])
        });
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let inputs: Vec<(u64, &Mesh)> = meshes(cx, 0).collect();
        if inputs.is_empty() {
            return Err(Message::new("error.check_no_meshes"));
        }
        if cx.values.len() < 2 {
            return Ok(Made::default());
        }
        let (ids, cutters, unusable) = cutters(cx, &inputs);
        if cutters.is_empty() {
            return Err(Message::new(if unusable > 0 {
                "error.meshsplit_wall"
            } else {
                "error.meshsplit_cutters"
            }));
        }
        let options = SplitOptions {
            tolerance: match cx.name(TOLERANCE).as_str() {
                "Document" => cx.doc.state().unit.tolerance(),
                "Zero" => 0.0,
                _ => AUTO,
            },
            ngons: cx.toggle(CREATE_NGONS),
            keep_unsplit: !cx.toggle(DISCARD_UNSPLIT),
        };
        let mut made = Made::default();
        let (mut split, mut total) = (0, 0);
        for (id, mesh) in &inputs {
            // A mesh chosen as a cutter too is cut by the others only.
            let pieces = if ids.contains(id) {
                let others: Vec<Mesh> = (ids.iter().zip(&cutters))
                    .filter(|(cutter, _)| *cutter != id)
                    .map(|(_, m)| m.clone())
                    .collect();
                split_mesh(mesh, &others, options)
            } else {
                split_mesh(mesh, &cutters, options)
            };
            let mut pieces = pieces.into_iter();
            let Some(first) = pieces.next() else {
                continue;
            };
            split += 1;
            total += 1 + pieces.len();
            made.replace.push((*id, Shape::Mesh(first)));
            made.derived.extend(pieces.map(|piece| Derived {
                shape: Shape::Mesh(piece),
                from: *id,
                history: None,
            }));
        }
        if split == 0 {
            return Err(Message::new(if unusable > 0 {
                "error.meshsplit_wall"
            } else {
                "error.meshsplit_none"
            }));
        }
        made.message = Some(match split {
            1 => Message::with("done.meshsplit_one", vec![total.to_string()]),
            _ => Message::with("done.meshsplit", vec![split.to_string(), total.to_string()]),
        });
        Ok(made)
    }
}

/// The meshes chosen at step `index`, with their ids.
fn meshes<'a>(cx: &'a Context<'_>, index: usize) -> impl Iterator<Item = (u64, &'a Mesh)> {
    let ids = objects(cx, index);
    let chosen = cx.doc.state().objects.iter();
    chosen
        .filter(move |o| ids.contains(&o.id))
        .filter_map(|o| o.shape.mesh().map(|m| (o.id, m)))
}

/// The cutting objects as meshes, with their ids: meshes as they are, surfaces, solids and SubDs
/// meshed, curves as walls through the meshes to split.
fn cutters(cx: &Context<'_>, inputs: &[(u64, &Mesh)]) -> (Vec<u64>, Vec<Mesh>, usize) {
    let ids = objects(cx, 1);
    let (meshed, _) = mesh_objects(cx.doc, ids, &remembered_settings(cx.doc));
    let (mut found, mut cutters): (Vec<u64>, Vec<Mesh>) =
        meshed.into_iter().map(|(id, _, mesh)| (id, mesh)).unzip();
    let mut unusable = 0;
    let [x, y] = cx.plane();
    let up = unit(cross(x, y)).unwrap_or([0.0, 0.0, 1.0]);
    let reach = Reach::of(inputs, up);
    for object in cx
        .doc
        .state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
    {
        let Some(curve) = object.shape.curve() else {
            continue;
        };
        match reach.wall(curve, up) {
            Some(wall) => {
                found.push(object.id);
                cutters.push(wall);
            }
            // A curve with no wall cannot cut: counted, so the reply can say why.
            None => unusable += 1,
        }
    }
    (found, cutters, unusable)
}

/// How far the meshes to split reach along the construction plane's Z: where a curve's wall is
/// centred, and how far it goes either way.
struct Reach {
    middle: f64,
    half: f64,
}

impl Reach {
    fn of(inputs: &[(u64, &Mesh)], up: Point) -> Self {
        let points = || {
            inputs
                .iter()
                .flat_map(|(_, m)| m.vertices().iter().copied())
        };
        let heights = points().map(|p| dot(p, up));
        let (low, high) = heights.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), h| {
            (lo.min(h), hi.max(h))
        });
        // Room beyond them, as much as their size, so the walls surely go through.
        let size = (0..3)
            .map(|k| {
                let along = points().map(|p| p[k]);
                let (lo, hi) = along.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
                    (lo.min(c), hi.max(c))
                });
                (hi - lo).powi(2)
            })
            .sum::<f64>()
            .sqrt();
        Self {
            middle: (low + high) / 2.0,
            half: (high - low) / 2.0 + size.max(1.0),
        }
    }

    /// A curve as a wall standing on it along `up`, one quad for each of its drawn segments,
    /// facing the way the curve runs turned a right angle clockwise seen from above.
    fn wall(&self, curve: &Curve, up: Point) -> Option<Mesh> {
        let mut points = curve.sample().ok()?;
        points.dedup();
        if points.len() < 2 {
            return None;
        }
        let at = |p: Point, height: f64| {
            let lift = height - dot(p, up);
            [0, 1, 2].map(|k| p[k] + up[k] * lift)
        };
        let corners: Vec<Point> = points
            .iter()
            .flat_map(|&p| {
                [
                    at(p, self.middle - self.half),
                    at(p, self.middle + self.half),
                ]
            })
            .collect();
        let count = u32::try_from(points.len()).ok()?;
        let faces: Vec<[u32; 4]> = (0..count - 1)
            .map(|k| [2 * k, 2 * k + 2, 2 * k + 3, 2 * k + 1])
            .collect();
        Mesh::new(corners, &faces).ok()
    }
}

#[cfg(test)]
mod tests {
    use crate::Processor;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;
    use curva_mesh::Mesh;

    /// A flat grid of 3 × 3 unit quads from `(x, 0, 0)`, numbered as Rhino's measuring sheet.
    fn sheet(x: f64) -> Mesh {
        let mut points = Vec::new();
        for j in 0..4 {
            for i in 0..4 {
                points.push([x + f64::from(i), f64::from(j), 0.0]);
            }
        }
        let mut faces = Vec::new();
        for j in 0..3 {
            for i in 0..3 {
                let a = j * 4 + i;
                faces.push([a, a + 1, a + 5, a + 4]);
            }
        }
        Mesh::new(points, &faces).unwrap()
    }

    /// A wall of one quad at `y`, from `x0` to `x1` and z = -1 to 1, facing -y.
    fn wall(y: f64, x0: f64, x1: f64) -> Mesh {
        let points = vec![[x0, y, -1.0], [x1, y, -1.0], [x0, y, 1.0], [x1, y, 1.0]];
        Mesh::new(points, &[[0, 1, 3, 2]]).unwrap()
    }

    /// MeshSplit on `inputs` cut by `cutters`, with `options` typed at the second prompt. The
    /// model and what was said.
    fn split(doc: &mut Document, inputs: &[u64], options: &[&str], cutters: &[u64]) -> Vec<String> {
        let mut processor = Processor::default();
        doc.select(inputs);
        processor.submit(doc, "meshsplit");
        for option in options {
            processor.submit(doc, option);
        }
        doc.select(cutters);
        processor.submit(doc, "");
        processor.log().to_vec()
    }

    fn said(log: &[String], words: &str) -> bool {
        log.iter().any(|line| line.contains(words))
    }

    /// The meshes in the model: each one's numbers of points and faces, least first.
    fn counts(doc: &Document) -> Vec<(usize, usize)> {
        let mut list: Vec<(usize, usize)> = doc
            .state()
            .objects
            .iter()
            .filter_map(|o| o.shape.mesh())
            .map(|m| (m.vertex_count(), m.face_count()))
            .collect();
        list.sort_unstable();
        list
    }

    #[test]
    fn a_cutting_curve_with_one_point_is_reported_as_no_wall() {
        // A point has no two distinct points to stand a wall on, so nothing is cut, and the
        // reply says that the cutting curve was the reason.
        let mut doc = Document::default();
        let sheet = doc.add_shape(Shape::Mesh(sheet(0.0)));
        let cutter = doc.add_shape(Shape::Curve(Curve::Point {
            at: [1.0, 0.5, 0.0],
        }));
        let log = split(&mut doc, &[sheet], &[], &[cutter]);
        assert!(said(&log, "could not be used as a wall"), "{log:?}");
        assert_eq!(counts(&doc), [(16, 9)], "nothing was cut");
    }

    #[test]
    fn a_wall_splits_a_sheet_in_place_and_stays() {
        // S2 and A1: a named red sheet on its own layer, cut by a wall at y = 1.5.
        let mut doc = Document::default();
        let layer = doc.add_layer("MeshesHere".to_owned());
        let current = doc.current_layer();
        doc.set_current_layer(layer);
        let sheet = doc.add_shape(Shape::Mesh(sheet(0.0)));
        doc.rename(&[sheet], "Named");
        doc.set_colour(&[sheet], Some([1.0, 0.0, 0.0]));
        doc.set_current_layer(current);
        let cutter = doc.add_shape(Shape::Mesh(wall(1.5, -1.0, 4.0)));
        let log = split(&mut doc, &[sheet], &[], &[cutter]);
        assert!(
            said(&log, "One mesh was split into a total of 2 meshes."),
            "{log:?}"
        );
        assert_eq!(counts(&doc), [(4, 1), (15, 6), (15, 6)]);
        let objects = &doc.state().objects;
        assert!(objects.iter().any(|o| o.id == cutter), "the cutter stays");
        let first = objects.iter().find(|o| o.id == sheet).unwrap();
        assert_eq!(first.name, "Named");
        let pieces: Vec<_> = objects.iter().filter(|o| o.id != cutter).collect();
        assert!(pieces.iter().all(|o| o.layer == layer));
        assert!(pieces.iter().all(|o| o.name == "Named"));
        assert!(pieces.iter().all(|o| o.colour == Some([1.0, 0.0, 0.0])));
        crate::commands::run(&mut doc, &["undo"]);
        assert_eq!(counts(&doc), [(4, 1), (16, 9)]);
    }

    #[test]
    fn a_curve_cuts_as_a_wall_standing_on_it() {
        // S8: a line above the sheet cuts as the wall did, its new points as Rhino's.
        let mut doc = Document::default();
        let sheet_id = doc.add_shape(Shape::Mesh(sheet(0.0)));
        let line = Curve::line([-1.0, 1.5, 1.0], [4.0, 1.5, 1.0]).unwrap();
        let line_id = doc.add_shape(Shape::Curve(line));
        split(&mut doc, &[sheet_id], &[], &[line_id]);
        let below = doc.state().objects.iter().find(|o| o.id == sheet_id);
        let below = below.and_then(|o| o.shape.mesh()).unwrap();
        let new: Vec<[f64; 2]> = below.vertices()[8..].iter().map(|p| [p[0], p[1]]).collect();
        let rhino = [
            [1.0, 1.5],
            [0.5, 1.5],
            [0.0, 1.5],
            [2.0, 1.5],
            [1.5, 1.5],
            [3.0, 1.5],
            [2.5, 1.5],
        ];
        assert_eq!(new.len(), rhino.len());
        for (p, q) in new.iter().zip(rhino) {
            assert!(
                (p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9,
                "{new:?}"
            );
        }
        // V1: an L-shaped polyline; Rhino's pieces had 16 and 24 points, three of them beside
        // others from its own wall's diagonals.
        let mut doc = Document::default();
        let sheet_id = doc.add_shape(Shape::Mesh(sheet(0.0)));
        let corner = vec![[-1.0, 1.5, 1.0], [1.5, 1.5, 1.0], [1.5, 4.0, 1.0]];
        let l_id = doc.add_shape(Shape::Curve(Curve::polyline(corner, false).unwrap()));
        split(&mut doc, &[sheet_id], &[], &[l_id]);
        let meshes = counts(&doc);
        assert_eq!(meshes, [(13, 4), (21, 8)]);
    }

    #[test]
    fn a_slit_comes_back_only_when_unsplit_meshes_are_kept() {
        // S5 and S6: a cutter across the middle face only partway.
        let mut doc = Document::default();
        let sheet_id = doc.add_shape(Shape::Mesh(sheet(0.0)));
        let slit = doc.add_shape(Shape::Mesh(wall(1.5, 1.2, 1.8)));
        let log = split(&mut doc, &[sheet_id], &[], &[slit]);
        assert!(said(
            &log,
            "No meshes were split. Try setting DiscardUnsplitMeshes=No"
        ));
        assert_eq!(counts(&doc), [(4, 1), (16, 9)]);
        let log = split(&mut doc, &[sheet_id], &["DiscardUnsplitMeshes"], &[slit]);
        assert!(
            said(&log, "One mesh was split into a total of 1 meshes."),
            "{log:?}"
        );
        assert_eq!(counts(&doc), [(4, 1), (19, 16)]);
    }

    #[test]
    fn meshes_to_split_cut_each_other_only_when_permitted() {
        // M1: two sheets apart and one wall across both.
        let mut doc = Document::default();
        let a = doc.add_shape(Shape::Mesh(sheet(0.0)));
        let b = doc.add_shape(Shape::Mesh(sheet(4.0)));
        let cutter = doc.add_shape(Shape::Mesh(wall(1.5, -1.0, 8.0)));
        let log = split(&mut doc, &[a, b], &[], &[cutter]);
        assert!(
            said(&log, "2 meshes were split into a total of 4 meshes."),
            "{log:?}"
        );
        // P5: without the option, a mesh to split is not taken as a cutter.
        let mut doc = Document::default();
        let a = doc.add_shape(Shape::Mesh(sheet(0.0)));
        let w = doc.add_shape(Shape::Mesh(wall(1.5, -1.0, 4.0)));
        split(&mut doc, &[a, w], &[], &[w]);
        assert_eq!(counts(&doc), [(4, 1), (16, 9)]);
        // P4: with it, the wall cuts the sheet, and the sheet cuts into the wall only partway.
        let log = split(
            &mut doc,
            &[a, w],
            &["PermitSplittingInputsWithEachOther"],
            &[a, w],
        );
        assert!(
            said(&log, "One mesh was split into a total of 2 meshes."),
            "{log:?}"
        );
        assert_eq!(counts(&doc), [(4, 1), (15, 6), (15, 6)]);
    }
}

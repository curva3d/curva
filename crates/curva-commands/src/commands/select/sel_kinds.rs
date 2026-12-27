//! Rhino 8's selections by kind of object (#851), measured on 5 December 2026: each adds every
//! object of its kind that can be selected to the selection, as Rhino's do.
//!
//! - `SelClosedPolysrf` and `SelOpenPolysrf`: polysurfaces (two faces or more), closed round a
//!   space or not. A closed single surface, such as a sphere, is neither.
//! - `SelTrimmedSrf` and `SelUntrimmedSrf`: single surfaces, trimmed or not. A sphere is
//!   untrimmed, and polysurfaces are neither.
//! - `SelDim` (every kind of dimension), `SelText`, `SelLeader`, `SelHatch` and `SelDot`.
//! - `SelClippingPlane` (the plane's rectangle) and `SelBlockInstance`.
//! - `SelPlanarCrv`: curves within the model's tolerance of one plane, lines included.
//! - `SelPlanarSrf`: single surfaces, trimmed or not, that are flat exactly: to openNURBS's zero
//!   tolerance, not the model's. Polysurfaces are left out, flat ones too.
//! - `SelSelfIntersectingCrv`: curves that cross or touch themselves, or pass within the model's
//!   tolerance of themselves; a closed curve's seam is not a crossing.
//! - `SelObjectsWithHistory`: objects that follow others, made with History on or as live
//!   booleans; not the objects they follow, as Rhino took an extrusion made with history and not
//!   its curve.

use super::support::{adding, clipping_frames, selectable_where};
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::annotation::Annotation;
use curva_document::{Object, Shape};
use curva_kernel::{Body, Curve};
use std::collections::HashSet;

/// Which objects a command takes.
#[derive(Clone, Copy)]
enum Kind {
    ClosedPolysrf,
    OpenPolysrf,
    TrimmedSrf,
    UntrimmedSrf,
    Dim,
    Text,
    Leader,
    Hatch,
    Dot,
    ClippingPlane,
    BlockInstance,
    PlanarCrv,
    PlanarSrf,
    SelfIntersectingCrv,
    WithHistory,
    Mesh,
    OpenMesh,
    ClosedMesh,
    SubD,
    /// An architecture object of this class (its opo_type).
    Class(&'static str),
}

/// Each command's name and the kind it takes, in the order of the aliases below.
const KINDS: [(&str, Kind); 26] = [
    ("SelClosedPolysrf", Kind::ClosedPolysrf),
    ("SelOpenPolysrf", Kind::OpenPolysrf),
    ("SelTrimmedSrf", Kind::TrimmedSrf),
    ("SelUntrimmedSrf", Kind::UntrimmedSrf),
    ("SelDim", Kind::Dim),
    ("SelText", Kind::Text),
    ("SelLeader", Kind::Leader),
    ("SelHatch", Kind::Hatch),
    ("SelDot", Kind::Dot),
    ("SelClippingPlane", Kind::ClippingPlane),
    ("SelBlockInstance", Kind::BlockInstance),
    ("SelPlanarCrv", Kind::PlanarCrv),
    ("SelPlanarSrf", Kind::PlanarSrf),
    ("SelSelfIntersectingCrv", Kind::SelfIntersectingCrv),
    ("SelObjectsWithHistory", Kind::WithHistory),
    ("SelMesh", Kind::Mesh),
    ("SelOpenMesh", Kind::OpenMesh),
    ("SelClosedMesh", Kind::ClosedMesh),
    ("SelSubD", Kind::SubD),
    ("SelWall", Kind::Class("IfcWall")),
    ("SelSlab", Kind::Class("IfcSlab")),
    ("SelBeam", Kind::Class("IfcBeam")),
    ("SelColumn", Kind::Class("IfcColumn")),
    ("SelDoor", Kind::Class("door-single-swing")),
    ("SelStair", Kind::Class("stair-flight")),
    ("SelWindowObject", Kind::Class("window-casement")),
];

/// How flat Rhino 8's SelPlanarSrf wants a surface, whatever the model's tolerance: openNURBS's
/// zero tolerance, 2⁻³². Rhino took a surface with a control point lifted 10⁻¹⁰ and left out one
/// lifted 10⁻⁹, or 0.0009 at a tolerance of 0.001 (5 December 2026).
const EXACTLY_FLAT: f64 = 2.328_306_436_538_696_3e-10;

/// How many faces a body has, none when it cannot be read.
fn faces(body: &Body) -> usize {
    body.face_count().unwrap_or(0)
}

/// The object's curve when it is one to select as a curve: not a point, nor a clipping plane's
/// rectangle, which Rhino holds as a kind of its own.
fn drawn_curve<'a>(object: &'a Object, frames: &HashSet<u64>) -> Option<&'a Curve> {
    object
        .curve()
        .filter(|curve| !matches!(curve, Curve::Point { .. }) && !frames.contains(&object.id))
}

impl Kind {
    /// Whether this kind takes `object`; clipping planes are told apart by `frames`, and curves
    /// are flat, or near themselves, within the model's `tolerance`.
    fn takes(self, object: &Object, frames: &HashSet<u64>, tolerance: f64) -> bool {
        let body = object.shape.body();
        let annotation = match &object.shape {
            Shape::Annotation(annotation) => Some(annotation),
            _ => None,
        };
        match self {
            Self::ClosedPolysrf => body.is_some_and(|b| faces(b) > 1 && b.is_solid()),
            Self::OpenPolysrf => body.is_some_and(|b| faces(b) > 1 && !b.is_solid()),
            Self::TrimmedSrf => {
                body.is_some_and(|b| faces(b) == 1 && b.face_is_trimmed(0).unwrap_or(false))
            }
            Self::UntrimmedSrf => {
                body.is_some_and(|b| faces(b) == 1 && b.face_is_trimmed(0).is_ok_and(|t| !t))
            }
            Self::Dim => matches!(
                annotation,
                Some(
                    Annotation::Dimension(_)
                        | Annotation::Radial(_)
                        | Annotation::Angle(_)
                        | Annotation::Ordinate(_)
                        | Annotation::ArcLength(_)
                )
            ),
            Self::Text => matches!(annotation, Some(Annotation::Text(_))),
            Self::Leader => matches!(annotation, Some(Annotation::Leader(_))),
            Self::Hatch => matches!(annotation, Some(Annotation::Hatch(_))),
            Self::Dot => matches!(annotation, Some(Annotation::Dot(_))),
            Self::ClippingPlane => frames.contains(&object.id),
            Self::BlockInstance => matches!(object.shape, Shape::Instance(_)),
            Self::PlanarCrv => drawn_curve(object, frames)
                .is_some_and(|curve| curve.is_planar(tolerance).unwrap_or(false)),
            Self::PlanarSrf => body.is_some_and(|b| {
                faces(b) == 1 && b.face_is_planar(0, EXACTLY_FLAT).unwrap_or(false)
            }),
            Self::SelfIntersectingCrv => drawn_curve(object, frames)
                .is_some_and(|curve| curve.crosses_itself(tolerance).unwrap_or(false)),
            Self::WithHistory => object.recipe.is_some() || object.live.is_some(),
            Self::Mesh => matches!(object.shape, Shape::Mesh(_)),
            Self::OpenMesh => matches!(&object.shape, Shape::Mesh(mesh) if !mesh.is_closed()),
            Self::ClosedMesh => matches!(&object.shape, Shape::Mesh(mesh) if mesh.is_closed()),
            Self::SubD => matches!(object.shape, Shape::SubD(_)),
            Self::Class(class) => matches!(&object.shape, Shape::Opo(o) if o.opo_type == class),
        }
    }
}

/// A selection by kind: the `K`th of [`KINDS`].
#[derive(Default)]
pub struct SelKindOf<const K: usize>;

impl<const K: usize> Recipe for SelKindOf<K> {
    const NAME: &'static str = KINDS[K].0;

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let kind = KINDS[K].1;
        let frames = clipping_frames(cx.doc);
        let tolerance = cx.doc.state().unit.tolerance();
        let found = selectable_where(cx.doc, |object| kind.takes(object, &frames, tolerance));
        Ok(adding(cx.doc, found))
    }
}

/// `SelClosedPolysrf`.
pub type SelClosedPolysrf = SelKindOf<0>;
/// `SelOpenPolysrf`.
pub type SelOpenPolysrf = SelKindOf<1>;
/// `SelTrimmedSrf`.
pub type SelTrimmedSrf = SelKindOf<2>;
/// `SelUntrimmedSrf`.
pub type SelUntrimmedSrf = SelKindOf<3>;
/// `SelDim`.
pub type SelDim = SelKindOf<4>;
/// `SelText`.
pub type SelText = SelKindOf<5>;
/// `SelLeader`.
pub type SelLeader = SelKindOf<6>;
/// SelWall: architecture walls.
pub type SelWall = SelKindOf<19>;
/// SelSlab: architecture slabs.
pub type SelSlab = SelKindOf<20>;
/// SelBeam: architecture beams.
pub type SelBeam = SelKindOf<21>;
/// SelColumn: architecture columns.
pub type SelColumn = SelKindOf<22>;
/// `SelHatch`.
pub type SelHatch = SelKindOf<7>;
/// `SelDot`.
pub type SelDot = SelKindOf<8>;
/// `SelClippingPlane`.
pub type SelClippingPlane = SelKindOf<9>;
/// `SelBlockInstance`.
pub type SelBlockInstance = SelKindOf<10>;
/// `SelPlanarCrv`.
pub type SelPlanarCrv = SelKindOf<11>;
/// `SelPlanarSrf`.
pub type SelPlanarSrf = SelKindOf<12>;
/// `SelSelfIntersectingCrv`.
pub type SelSelfIntersectingCrv = SelKindOf<13>;
/// `SelObjectsWithHistory`.
pub type SelObjectsWithHistory = SelKindOf<14>;
/// `SelMesh`.
pub type SelMesh = SelKindOf<15>;
/// `SelOpenMesh`.
pub type SelOpenMesh = SelKindOf<16>;
/// `SelClosedMesh`.
pub type SelClosedMesh = SelKindOf<17>;
/// `SelSubD`.
pub type SelSubD = SelKindOf<18>;
/// SelDoor: architecture doors.
pub type SelDoor = SelKindOf<23>;
/// SelStair: architecture stairs.
pub type SelStair = SelKindOf<24>;
/// SelWindowObject: architecture windows (SelWindow is Rhino's box selection).
pub type SelWindowObject = SelKindOf<25>;

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    /// The newest object's id.
    fn newest(doc: &Document) -> u64 {
        doc.state().objects.last().unwrap().id
    }

    /// The scene of Rhino's measurement, one object of each kind, by name.
    fn scene(doc: &mut Document) -> Vec<(&'static str, u64)> {
        let mut named = Vec::new();
        let cube = Body::cuboid([0.0; 3], [2.0, 2.0, 2.0]).unwrap();
        named.push(("box_solid", doc.add_body(cube.clone())));
        let open = cube
            .translated([5.0, 0.0, 0.0])
            .without_faces(&[0])
            .unwrap();
        named.push(("box_open", doc.add_body(open)));
        named.push((
            "sphere",
            doc.add_body(Body::sphere([10.0, 1.0, 1.0], 1.0).unwrap()),
        ));
        let square = Body::ruled(
            &Curve::line([13.0, 0.0, 0.0], [15.0, 0.0, 0.0]).unwrap(),
            &Curve::line([13.0, 2.0, 0.0], [15.0, 2.0, 0.0]).unwrap(),
            false,
        )
        .unwrap();
        named.push(("plane_untrimmed", doc.add_body(square)));
        let disc = Curve::circle([18.0, 1.0, 0.0], 1.0).unwrap();
        named.push((
            "plane_trimmed",
            doc.add_body(Body::planar(&[disc]).unwrap()),
        ));
        named.push((
            "line",
            doc.add(Curve::line([0.0, 10.0, 0.0], [3.0, 10.0, 0.0]).unwrap()),
        ));
        for (name, steps) in [
            ("text", vec!["Text", "Hi", "0,18"]),
            ("dim", vec!["Dim", "4,18", "7,18", "5,19"]),
            ("leader", vec!["Leader", "9,18", "10,19", "11,19", "", "L"]),
            ("dot", vec!["Dot", "D", "17,18"]),
            ("clipping", vec!["ClippingPlane", "19,18", "20,19"]),
        ] {
            doc.select(&[]);
            run(doc, &steps);
            named.push((name, newest(doc)));
        }
        let edge = doc.add(
            Curve::polyline(
                vec![
                    [13.0, 18.0, 0.0],
                    [15.0, 18.0, 0.0],
                    [15.0, 20.0, 0.0],
                    [13.0, 20.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.select(&[]);
        let mut processor = run(doc, &["Hatch", "Pattern", "solid"]);
        doc.select(&[edge]);
        processor.submit(doc, "");
        named.push(("hatch", newest(doc)));
        let block_line = doc.add(Curve::line([22.0, 18.0, 0.0], [23.0, 18.0, 0.0]).unwrap());
        doc.select(&[block_line]);
        run(doc, &["block", "22,18,0", "SelProbeBlock851"]);
        named.push(("block", newest(doc)));
        doc.select(&[]);
        named
    }

    /// The names of the objects `command` selects, in the scene's order.
    fn picks(
        doc: &mut Document,
        named: &[(&'static str, u64)],
        command: &str,
    ) -> Vec<&'static str> {
        doc.select(&[]);
        run(doc, &[command]);
        let chosen = doc.selection();
        named
            .iter()
            .filter(|(_, id)| chosen.contains(id))
            .map(|(name, _)| *name)
            .collect()
    }

    /// Meshes and SubDs by Curva's own `Mesh::is_closed`: a welded box and an unwelded
    /// box both count as closed here, a single triangle as open, and a SubD box is only
    /// a SubD. Rhino's closedness of the unwelded box is not measured (noted in the PR).
    #[test]
    fn mesh_and_subd_kinds_split_by_closedness() {
        use curva_document::Shape;
        use curva_mesh::{Frame, Mesh, SubD};
        let mut doc = Document::default();
        let welded = doc.add_shape(Shape::Mesh(
            Mesh::mesh_box(&Frame::world(), [1.0; 3], [1, 1, 1])
                .welded(0.0)
                .0,
        ));
        let unwelded = doc.add_shape(Shape::Mesh(Mesh::mesh_box(
            &Frame::world(),
            [1.0; 3],
            [1, 1, 1],
        )));
        let triangle = doc.add_shape(Shape::Mesh(
            Mesh::new(
                vec![[3.0, 0.0, 0.0], [4.0, 0.0, 0.0], [3.0, 1.0, 0.0]],
                &[[0u32, 1, 2]],
            )
            .unwrap(),
        ));
        let subd = doc.add_shape(Shape::SubD(SubD::subd_box(
            &Frame::world(),
            [1.0; 3],
            [1, 1, 1],
        )));
        let named = [
            ("welded", welded),
            ("unwelded", unwelded),
            ("triangle", triangle),
            ("subd", subd),
        ];
        let pick = |doc: &mut Document, command: &str| -> Vec<&'static str> {
            doc.select(&[]);
            run(doc, &[command]);
            let chosen = doc.selection();
            named
                .iter()
                .filter(|(_, id)| chosen.contains(id))
                .map(|(name, _)| *name)
                .collect()
        };
        assert_eq!(
            pick(&mut doc, "SelMesh"),
            ["welded", "unwelded", "triangle"]
        );
        assert_eq!(pick(&mut doc, "SelClosedMesh"), ["welded", "unwelded"]);
        assert_eq!(pick(&mut doc, "SelOpenMesh"), ["triangle"]);
        assert_eq!(pick(&mut doc, "SelSubD"), ["subd"]);
        doc.select(&[]);
    }

    /// The mesh kinds add to the selection, as the others do in `they_add_to_the_selection`.
    #[test]
    fn mesh_kinds_add_to_the_selection() {
        use curva_document::Shape;
        use curva_mesh::{Frame, Mesh};
        let mut doc = Document::default();
        let welded = doc.add_shape(Shape::Mesh(
            Mesh::mesh_box(&Frame::world(), [1.0; 3], [1, 1, 1])
                .welded(0.0)
                .0,
        ));
        let line = doc.add(Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap());
        doc.select(&[line]);
        run(&mut doc, &["SelMesh"]);
        assert!(doc.selection().contains(&line), "{:?}", doc.selection());
        assert!(doc.selection().contains(&welded), "{:?}", doc.selection());
    }

    /// Rhino 8's picks on the same scene, 5 December 2026 (#851).
    #[test]
    fn each_kind_picks_what_rhino_picks() {
        let mut doc = Document::default();
        let named = scene(&mut doc);
        assert_eq!(named.len(), 13, "{named:?}");
        for (command, rhino) in [
            ("SelClosedPolysrf", vec!["box_solid"]),
            ("SelOpenPolysrf", vec!["box_open"]),
            ("SelTrimmedSrf", vec!["plane_trimmed"]),
            ("SelUntrimmedSrf", vec!["sphere", "plane_untrimmed"]),
            ("SelDim", vec!["dim"]),
            ("SelText", vec!["text"]),
            ("SelLeader", vec!["leader"]),
            ("SelHatch", vec!["hatch"]),
            ("SelDot", vec!["dot"]),
            ("SelClippingPlane", vec!["clipping"]),
            ("SelBlockInstance", vec!["block"]),
        ] {
            assert_eq!(picks(&mut doc, &named, command), rhino, "{command}");
        }
    }

    /// Rhino's figure of eight, an interpolated curve through these points.
    fn eight() -> Curve {
        let points = [
            [25.0, 10.0],
            [26.0, 11.0],
            [27.0, 10.0],
            [28.0, 9.0],
            [29.0, 10.0],
            [28.0, 11.0],
            [27.0, 10.0],
            [26.0, 9.0],
            [25.0, 10.0],
        ];
        Curve::interpolated(points.iter().map(|[x, y]| [*x, *y, 0.0]).collect(), false).unwrap()
    }

    /// Rhino's curves and surfaces for the flat and crossing selections, by name.
    fn shapes(doc: &mut Document) -> Vec<(&'static str, u64)> {
        let line = |a: [f64; 3], b: [f64; 3]| Curve::line(a, b).unwrap();
        let smooth = |points: Vec<[f64; 3]>| Curve::interpolated(points, false).unwrap();
        let curves = [
            ("line", line([0.0, 10.0, 0.0], [3.0, 10.0, 0.0])),
            (
                "polyline_flat",
                Curve::polyline(
                    vec![[4.0, 10.0, 0.0], [6.0, 10.0, 0.0], [6.0, 12.0, 0.0]],
                    false,
                )
                .unwrap(),
            ),
            (
                "polyline_3d",
                Curve::polyline(
                    vec![[8.0, 10.0, 0.0], [10.0, 10.0, 0.0], [10.0, 12.0, 1.0]],
                    false,
                )
                .unwrap(),
            ),
            ("circle", Curve::circle([13.0, 11.0, 0.0], 1.0).unwrap()),
            (
                "arc",
                Curve::arc(
                    [16.0, 10.0, 0.0],
                    [17.0, 10.0, 0.0],
                    [15.0, 10.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                )
                .unwrap(),
            ),
            (
                "curve_flat",
                smooth(vec![
                    [18.0, 10.0, 0.0],
                    [19.0, 11.0, 0.0],
                    [20.0, 10.0, 0.0],
                    [21.0, 11.0, 0.0],
                ]),
            ),
            (
                "curve_3d",
                smooth(vec![
                    [22.0, 10.0, 0.0],
                    [23.0, 11.0, 1.0],
                    [24.0, 10.0, 0.0],
                    [25.0, 11.0, 2.0],
                ]),
            ),
            ("curve_eight", eight()),
            ("line_short", line([0.0, 14.0, 0.0], [0.5, 14.0, 0.0])),
            ("line_tiny", line([2.0, 14.0, 0.0], [2.05, 14.0, 0.0])),
            (
                "point",
                Curve::Point {
                    at: [6.0, 14.0, 0.0],
                },
            ),
        ];
        let mut named: Vec<_> = curves
            .into_iter()
            .map(|(name, curve)| (name, doc.add(curve)))
            .collect();
        let sheet = |a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]| {
            Body::ruled(&line(a, b), &line(c, d), false).unwrap()
        };
        let disc = Curve::circle([18.0, 1.0, 0.0], 1.0).unwrap();
        let open = Body::cuboid([0.0, -5.0, 0.0], [2.0, 2.0, 2.0])
            .unwrap()
            .without_faces(&[0])
            .unwrap();
        for (name, body) in [
            (
                "plane_untrimmed",
                sheet(
                    [13.0, 0.0, 0.0],
                    [15.0, 0.0, 0.0],
                    [13.0, 2.0, 0.0],
                    [15.0, 2.0, 0.0],
                ),
            ),
            ("plane_trimmed", Body::planar(&[disc]).unwrap()),
            (
                "srf_bumpy",
                sheet(
                    [21.0, 0.0, 0.0],
                    [23.0, 0.0, 1.0],
                    [21.0, 2.0, 1.0],
                    [23.0, 2.0, 0.0],
                ),
            ),
            ("sphere", Body::sphere([10.0, 1.0, 1.0], 1.0).unwrap()),
            ("box_open", open),
        ] {
            named.push((name, doc.add_body(body)));
        }
        doc.select(&[]);
        run(doc, &["ClippingPlane", "19,18", "20,19"]);
        named.push(("clipping", newest(doc)));
        doc.select(&[]);
        named
    }

    /// Rhino 8's picks among the same curves and surfaces, 5 December 2026 (#851).
    #[test]
    fn flat_and_crossing_shapes_are_picked_as_in_rhino() {
        let mut doc = Document::default();
        let named = shapes(&mut doc);
        let flat = [
            "line",
            "polyline_flat",
            "polyline_3d",
            "circle",
            "arc",
            "curve_flat",
            "curve_eight",
            "line_short",
            "line_tiny",
        ];
        assert_eq!(picks(&mut doc, &named, "SelPlanarCrv"), flat);
        assert_eq!(
            picks(&mut doc, &named, "SelPlanarSrf"),
            ["plane_untrimmed", "plane_trimmed"]
        );
        assert_eq!(
            picks(&mut doc, &named, "SelSelfIntersectingCrv"),
            ["curve_eight"]
        );
        // They add to the selection, as Rhino's SelPlanarSrf kept a point selected.
        let point = named.iter().find(|(name, _)| *name == "point").unwrap().1;
        doc.select(&[point]);
        run(&mut doc, &["SelPlanarSrf"]);
        assert_eq!(doc.selection().len(), 3);
        assert_eq!(doc.selection()[0], point);
    }

    /// As in Rhino, the curve selections leave a clipping plane's rectangle out: it is a kind
    /// of its own there.
    #[test]
    fn a_clipping_planes_rectangle_is_not_a_curve_to_select() {
        let mut doc = Document::default();
        let named = scene(&mut doc);
        for command in ["SelCrv", "SelClosedCrv", "SelPolyline"] {
            assert!(
                !picks(&mut doc, &named, command).contains(&"clipping"),
                "{command}"
            );
        }
        assert!(picks(&mut doc, &named, "SelCrv").contains(&"line"));
    }

    /// As Rhino's: what was selected stays selected (measured 5 December 2026 for every Rhino
    /// selection command Curva has, the curve and point ones included).
    #[test]
    fn they_add_to_the_selection() {
        let mut doc = Document::default();
        let named = scene(&mut doc);
        let line = named.iter().find(|(name, _)| *name == "line").unwrap().1;
        let dot = named.iter().find(|(name, _)| *name == "dot").unwrap().1;
        doc.select(&[line]);
        run(&mut doc, &["SelDot"]);
        assert_eq!(doc.selection(), [line, dot]);
        let sphere = named.iter().find(|(name, _)| *name == "sphere").unwrap().1;
        for command in ["SelCrv", "SelLine", "SelOpenCrv"] {
            doc.select(&[sphere]);
            run(&mut doc, &[command]);
            let chosen = doc.selection();
            assert!(
                chosen.first() == Some(&sphere) && chosen.contains(&line),
                "{command}: {chosen:?}"
            );
        }
        let point = doc.add(curva_kernel::Curve::Point {
            at: [0.0, 40.0, 0.0],
        });
        doc.select(&[sphere]);
        run(&mut doc, &["SelPt"]);
        assert_eq!(doc.selection(), [sphere, point]);
    }

    #[test]
    fn objects_with_history_are_the_results_not_their_sources() {
        // Rhino 8 took an extrusion made with history, not its curve (5 December 2026).
        let mut doc = Document::default();
        let source = doc.add(Curve::line([1.0, 2.0, 0.0], [3.0, 2.0, 0.0]).unwrap());
        let plain = doc.add(Curve::line([1.0, 5.0, 0.0], [3.0, 5.0, 0.0]).unwrap());
        doc.select(&[source]);
        run(&mut doc, &["history", "mirror", "0,0", "0,10"]);
        let mirrored = doc.state().objects.last().unwrap().id;
        assert!(![source, plain].contains(&mirrored));
        doc.select(&[plain]);
        run(&mut doc, &["SelObjectsWithHistory"]);
        assert_eq!(doc.selection(), [plain, mirrored]);
    }

    #[test]
    fn sel_door_stair_and_window_take_only_their_class() {
        use curva_document::opo::OpoObject;
        let mut doc = Document::default();
        let door = doc.add_opo(OpoObject::new("door-single-swing"));
        let stair = doc.add_opo(OpoObject::new("stair-flight"));
        let window = doc.add_opo(OpoObject::new("window-casement"));
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        run(&mut doc, &["SelDoor"]);
        assert_eq!(doc.selection(), [door]);
        doc.select(&[]);
        run(&mut doc, &["SelStair"]);
        assert!(doc.selection().contains(&stair) && !doc.selection().contains(&wall));
        doc.select(&[]);
        run(&mut doc, &["SelWindowObject"]);
        assert!(doc.selection().contains(&window) && !doc.selection().contains(&door));
    }

    #[test]
    fn sel_wall_takes_walls_by_their_class() {
        use curva_document::opo::OpoObject;
        let mut doc = Document::default();
        let wall = doc.add_opo(OpoObject::new("IfcWall"));
        let slab = doc.add_opo(OpoObject::new("IfcSlab"));
        run(&mut doc, &["SelWall"]);
        assert!(doc.selection().contains(&wall));
        assert!(!doc.selection().contains(&slab));
    }
}

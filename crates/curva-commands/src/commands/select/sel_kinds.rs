//! Rhino 8's selections by kind of object (#851), measured on 5 December 2026: each adds every
//! object of its kind that can be selected to the selection, as Rhino's do.
//!
//! - `SelClosedPolysrf` and `SelOpenPolysrf`: polysurfaces (two faces or more), closed round a
//!   space or not. A closed single surface, such as a sphere, is neither.
//! - `SelTrimmedSrf` and `SelUntrimmedSrf`: single surfaces, trimmed or not. A sphere is
//!   untrimmed, and polysurfaces are neither.
//! - `SelDim` (every kind of dimension), `SelText`, `SelLeader`, `SelHatch` and `SelDot`.
//! - `SelClippingPlane` (the plane's rectangle) and `SelBlockInstance`.

use super::support::{adding, clipping_frames, selectable_where};
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::annotation::Annotation;
use curva_document::{Object, Shape};
use curva_kernel::Body;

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
}

/// Each command's name and the kind it takes, in the order of the aliases below.
const KINDS: [(&str, Kind); 11] = [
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
];

/// How many faces a body has, none when it cannot be read.
fn faces(body: &Body) -> usize {
    body.face_count().unwrap_or(0)
}

impl Kind {
    /// Whether this kind takes `shape`; clipping planes are told apart by `frames`.
    fn takes(self, object: &Object, frames: &std::collections::HashSet<u64>) -> bool {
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
        let found = selectable_where(cx.doc, |object| kind.takes(object, &frames));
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
/// `SelHatch`.
pub type SelHatch = SelKindOf<7>;
/// `SelDot`.
pub type SelDot = SelKindOf<8>;
/// `SelClippingPlane`.
pub type SelClippingPlane = SelKindOf<9>;
/// `SelBlockInstance`.
pub type SelBlockInstance = SelKindOf<10>;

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
}

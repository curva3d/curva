//! Clipping planes in the window (spec `layouts.md` §3): which planes cut each viewport and
//! detail, and the section fills where they cut closed solids.

use crate::*;
use curva_document::clipping::{ClipView, PlaneCut, SectionFill};
use curva_document::section::{SectionHatch, SectionStyle};

/// Faces as the graphics card draws them, shared between frames.
type Faces = Arc<Vec<curva_viewport::MeshVertex>>;

/// Clipping planes as the graphics card cuts with them.
type Planes = Vec<[f32; 4]>;

/// Section fills already worked out, for the model and the planes they were made for.
#[derive(Default)]
pub(crate) struct SectionFills {
    /// The state they were made from, compared quickly with `State::same_as`.
    made_from: Option<State>,
    /// For each set of planes (as drawn), their sections.
    by_planes: Vec<(Planes, Sections)>,
    /// Faces with fills added, for the face list (by address) and planes they were made for, so
    /// a frame draws them without copying.
    combined: Vec<(usize, Planes, Faces)>,
}

/// `cut` as the graphics card cuts with it, `[nx, ny, nz, d]`, cutting away where `n·p + d > 0`,
/// for positions measured from `origin` (#225); worked out in double precision, so a plane far
/// from the origin cuts where it is ([`PlaneCut::for_drawing`] is this from the origin).
fn plane_from(cut: &PlaneCut, origin: Point) -> [f32; 4] {
    let d = (0..3)
        .map(|i| cut.keep[i] * (cut.origin[i] - origin[i]))
        .sum::<f64>();
    #[allow(clippy::cast_possible_truncation)]
    [
        -cut.keep[0] as f32,
        -cut.keep[1] as f32,
        -cut.keep[2] as f32,
        d as f32,
    ]
}

/// How far a section is moved into the side its plane keeps, as a share of its distance from what
/// positions are measured from: a few roundings of the graphics card's numbers, so the plane does
/// not cut its own section away.
const INTO_KEPT: f64 = 1e-6;

/// What draws where planes cut the model's closed solids.
#[derive(Clone, Default)]
pub(crate) struct Sections {
    /// The fills.
    faces: Faces,
    /// The hatch patterns' lines over them (#284).
    pub(crate) lines: Arc<Vec<curva_viewport::Vertex>>,
}

/// The sections where `cuts` cut the model's closed solids, each as its solid's section style
/// draws it: its own, else its layer's, else the plane's (spec `layouts.md` §3). A style with no
/// fill leaves the cut open, behind its hatch if it has one.
fn sections_for(state: &State, cuts: &[PlaneCut], origin: Point) -> Sections {
    let (mut faces, mut lines) = (Vec::new(), Vec::new());
    for cut in cuts {
        for object in state
            .objects
            .iter()
            .filter(|o| o.space.is_none() && !o.hidden)
        {
            let Some(body) = object.shape.body().filter(|b| b.is_solid()) else {
                continue;
            };
            let style = state
                .section_style(object.id, cut.frame)
                .unwrap_or(SectionStyle {
                    fill: cut.section,
                    hatch: None,
                });
            if !style.shows() {
                continue;
            }
            let Ok(curves) = body.section(cut.origin, cut.keep) else {
                continue;
            };
            if curves.is_empty() {
                continue;
            }
            if let SectionFill::Solid(colour) = style.fill {
                fill(&mut faces, &curves, cut, colour, origin);
            }
            let colour = state.object_colour(object);
            if let Some(hatch) = &style.hatch {
                match hatch_lines(state, hatch, &curves, cut) {
                    Some(pieces) => lines.extend(pieces.into_iter().flat_map(|(a, b)| {
                        [a, b].map(|p| hatch_vertex(placed(p, cut, origin), colour))
                    })),
                    None => fill(&mut faces, &curves, cut, colour, origin),
                }
            }
        }
    }
    Sections {
        faces: Arc::new(faces),
        lines: Arc::new(lines),
    }
}

/// `point` of a section of `cut` as it is drawn: measured from `origin`, a hair into the side the
/// plane keeps ([`INTO_KEPT`]).
fn placed(point: Point, cut: &PlaneCut, origin: Point) -> [f32; 3] {
    let far = (0..3)
        .map(|i| (point[i] - origin[i]).abs())
        .fold(1.0, f64::max);
    let moved = std::array::from_fn(|i| point[i] + cut.keep[i] * far * INTO_KEPT);
    curva_viewport::narrow_from(moved, origin)
}

/// Adds the triangles filling a section's outline `curves` in `colour`.
fn fill(
    faces: &mut Vec<curva_viewport::MeshVertex>,
    curves: &[Curve],
    cut: &PlaneCut,
    colour: [f32; 3],
    origin: Point,
) {
    let Ok(mesh) = curva_kernel::Body::planar(curves).and_then(|face| face.mesh()) else {
        return;
    };
    for &corner in mesh.triangles.iter().flatten() {
        if let Some(position) = mesh.positions.get(corner as usize) {
            #[allow(clippy::cast_possible_truncation)]
            faces.push(curva_viewport::MeshVertex {
                position: placed(*position, cut, origin),
                normal: cut.keep.map(|v| v as f32),
                colour,
                object: curva_viewport::NO_OBJECT,
                kind: curva_viewport::FaceKind::Given,
            });
        }
    }
}

/// An end of a hatch pattern's line: a pixel wide, in its solid's colour, as Rhino 8 draws it
/// where the style gives the pattern no colour of its own.
fn hatch_vertex(position: [f32; 3], colour: [f32; 3]) -> curva_viewport::Vertex {
    curva_viewport::Vertex {
        position,
        colour,
        width: -1.0,
        object: curva_viewport::NO_OBJECT,
        kind: curva_viewport::LineKind::Given,
        pattern: 0,
    }
}

/// Where a hatch pattern starts on a cut, and its X and Y, as measured in Rhino 8: X level and to
/// the right, and Y up the cut, seen from the side cut away (Y along the world's on a level cut);
/// from the world's origin, dropped onto the plane. They depend neither on the solid nor on how
/// the clipping plane is turned in its own plane.
fn hatch_plane(cut: &PlaneCut) -> (Point, Point, Point) {
    let n = cut.keep;
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let up = if n[2].abs() > 0.999_999 {
        [0.0, 1.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let along = dot(up, n);
    let y: Point = std::array::from_fn(|i| up[i] - n[i] * along);
    let length = dot(y, y).sqrt();
    let y = y.map(|v| v / length);
    let x = [
        n[1] * y[2] - n[2] * y[1],
        n[2] * y[0] - n[0] * y[2],
        n[0] * y[1] - n[1] * y[0],
    ];
    let away = dot(cut.origin, n);
    (n.map(|v| v * away), x, y)
}

/// The lines of a section's hatch pattern inside its outline `curves`; `None` for a pattern that
/// fills solid, or is no longer on offer, as a hatch draws it.
fn hatch_lines(
    state: &State,
    hatch: &SectionHatch,
    curves: &[Curve],
    cut: &PlaneCut,
) -> Option<Vec<(Point, Point)>> {
    let pattern = state
        .patterns()
        .into_iter()
        .find(|p| p.name.eq_ignore_ascii_case(&hatch.pattern))
        .filter(|p| !p.is_solid())?;
    let (base, x, y) = hatch_plane(cut);
    let drawn = curva_document::annotation::Hatch {
        loops: curves.to_vec(),
        pattern: hatch.pattern.clone(),
        scale: hatch.scale,
        rotation: hatch.rotation,
        base,
        x,
        y,
    };
    Some(drawn.pieces(&pattern, 1.0 / state.unit.millimetres()))
}

impl Curva {
    /// The planes cutting `view`, as the graphics card cuts with them, and the sections of the
    /// solids they cut.
    pub(crate) fn clipping_for(&mut self, view: ClipView, origin: Point) -> (Planes, Sections) {
        let cuts = self.doc.planes_cutting(view);
        if cuts.is_empty() {
            return (Vec::new(), Sections::default());
        }
        let planes: Vec<[f32; 4]> = cuts.iter().map(|cut| plane_from(cut, origin)).collect();
        let fills = &mut self.section_fills;
        if !fills
            .made_from
            .as_ref()
            .is_some_and(|state| state.same_as(self.doc.state()))
        {
            fills.by_planes.clear();
            fills.combined.clear();
            fills.made_from = Some(self.doc.state().clone());
        }
        if let Some((_, made)) = fills.by_planes.iter().find(|(p, _)| *p == planes) {
            return (planes, made.clone());
        }
        let made = sections_for(self.doc.state(), &cuts, origin);
        fills.by_planes.push((planes.clone(), made.clone()));
        (planes, made)
    }

    /// The view being worked in: the detail entered on a sheet, else the active viewport.
    pub(crate) fn clip_view(&self) -> ClipView {
        match self.sheets.entered {
            Some(frame) if self.sheets.open.is_some() => ClipView::Detail(frame),
            _ => ClipView::Viewport(self.active),
        }
    }

    /// Picked clipping planes cut, or stop cutting, the active viewport, or the detail being
    /// worked in on a sheet.
    pub(crate) fn clip_in(&mut self, frames: &[u64], on: bool) {
        let view = self.clip_view();
        let frames = frames.to_vec();
        self.undoable(|doc| {
            for frame in frames {
                doc.change_clipping_plane(frame, |plane| {
                    plane.views.retain(|v| *v != view);
                    if on {
                        plane.views.push(view);
                    }
                });
            }
        });
    }
}

impl Curva {
    /// What a view draws when clipping planes cut it: the planes, `faces` with the section
    /// fills added, kept so later frames copy nothing, and the sections' hatch lines.
    pub(crate) fn clipped_view(
        &mut self,
        view: ClipView,
        faces: &Arc<Vec<curva_viewport::MeshVertex>>,
        origin: Point,
    ) -> (Planes, Faces, Arc<Vec<curva_viewport::Vertex>>) {
        let (planes, sections) = self.clipping_for(view, origin);
        let (fills, lines) = (sections.faces, sections.lines);
        if fills.is_empty() {
            return (planes, Arc::clone(faces), lines);
        }
        let key = Arc::as_ptr(faces) as usize;
        let combined = &mut self.section_fills.combined;
        if let Some((_, _, made)) = combined.iter().find(|(k, p, _)| *k == key && *p == planes) {
            return (planes, Arc::clone(made), lines);
        }
        let mut all = Vec::with_capacity(faces.len() + fills.len());
        all.extend_from_slice(faces);
        all.extend_from_slice(&fills);
        let all = Arc::new(all);
        // Only the latest few are worth keeping: a face list replaced is not drawn again.
        if combined.len() > 8 {
            combined.remove(0);
        }
        combined.push((key, planes.clone(), Arc::clone(&all)));
        (planes, all, lines)
    }
}

#[cfg(test)]
mod tests {
    use super::{PlaneCut, hatch_plane, sections_for};
    use curva_document::Document;
    use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
    use curva_document::section::{SectionHatch, SectionStyle};
    use curva_kernel::{Body, Curve};

    const PLANE: [f32; 3] = [0.1, 0.2, 0.3];

    /// A 10-unit cube cut level through its middle by a plane filling in `PLANE`; the cube.
    fn cut_cube(doc: &mut Document) -> u64 {
        let cube = doc.add_body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap());
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [-5.0, -5.0, 5.0],
                    [15.0, -5.0, 5.0],
                    [15.0, 15.0, 5.0],
                    [-5.0, 15.0, 5.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame,
            flipped: false,
            views: vec![ClipView::Viewport(0)],
            section: SectionFill::Solid(PLANE),
            hatch: None,
        });
        cube
    }

    /// The colours the fills are drawn in.
    fn colours(doc: &Document) -> Vec<[f32; 3]> {
        let cuts = doc.planes_cutting(ClipView::Viewport(0));
        let mut found: Vec<[f32; 3]> = Vec::new();
        for vertex in sections_for(doc.state(), &cuts, [0.0; 3]).faces.iter() {
            if !found.contains(&vertex.colour) {
                found.push(vertex.colour);
            }
        }
        found
    }

    fn solid(colour: [f32; 3]) -> Option<SectionStyle> {
        Some(SectionStyle {
            fill: SectionFill::Solid(colour),
            hatch: None,
        })
    }

    #[test]
    fn a_cut_takes_the_planes_colour_with_no_style_of_its_own() {
        let mut doc = Document::default();
        cut_cube(&mut doc);
        assert_eq!(colours(&doc), vec![PLANE]);
    }

    #[test]
    fn a_solids_own_style_and_then_its_layers_come_first() {
        let mut doc = Document::default();
        let cube = cut_cube(&mut doc);
        let layer = doc.layer_of(cube).unwrap();
        doc.set_layer_section_style(layer, solid([0.0, 1.0, 0.0]));
        assert_eq!(colours(&doc), vec![[0.0, 1.0, 0.0]]);
        doc.set_section_style(&[cube], solid([1.0, 0.0, 0.0]));
        assert_eq!(colours(&doc), vec![[1.0, 0.0, 0.0]]);
    }

    #[test]
    fn a_style_with_no_fill_leaves_the_cut_open() {
        let mut doc = Document::default();
        let cube = cut_cube(&mut doc);
        doc.set_section_style(
            &[cube],
            Some(SectionStyle {
                fill: SectionFill::None,
                hatch: None,
            }),
        );
        assert!(colours(&doc).is_empty());
    }

    /// As Rhino 8 lays a section's hatch (measured on 3 December 2026): X level and to the right
    /// and Y up the cut, seen from the side cut away, from the world's origin dropped onto the
    /// plane, however the clipping plane is turned.
    #[test]
    fn a_sections_hatch_lies_as_rhino_lays_it() {
        let mut doc = Document::default();
        cut_cube(&mut doc);
        let cut = doc.planes_cutting(ClipView::Viewport(0))[0];
        let plane = |keep: [f64; 3]| {
            hatch_plane(&PlaneCut {
                keep,
                origin: [8.0, 10.0, 7.0],
                ..cut
            })
        };
        let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
        let (base, x, y) = plane([0.0, 1.0, 0.0]);
        assert!(near(base, [0.0, 10.0, 0.0]), "{base:?}");
        assert!(near(x, [1.0, 0.0, 0.0]) && near(y, [0.0, 0.0, 1.0]));
        let (_, x, y) = plane([0.0, -1.0, 0.0]);
        assert!(near(x, [-1.0, 0.0, 0.0]) && near(y, [0.0, 0.0, 1.0]));
        let (base, x, y) = plane([0.0, 0.0, 1.0]);
        assert!(near(base, [0.0, 0.0, 7.0]), "{base:?}");
        assert!(near(x, [-1.0, 0.0, 0.0]) && near(y, [0.0, 1.0, 0.0]));
        let (_, x, y) = plane([0.0, 0.0, -1.0]);
        assert!(near(x, [1.0, 0.0, 0.0]) && near(y, [0.0, 1.0, 0.0]));
        // A cut leaning both ways, with Rhino's own direction to the right looking at it.
        let keep = [
            0.455_842_305_838_551_8,
            0.569_802_882_298_189_8,
            -0.683_763_458_757_827_7,
        ];
        let (_, x, y) = plane(keep);
        let rhino = [0.780_868_809_443_030_3, -0.624_695_047_554_424_2, 0.0];
        assert!(near(x, rhino), "{x:?}");
        assert!(y[2] > 0.0);
    }

    /// A section with a hatch pattern draws its lines in the solid's colour, all on the cut and
    /// inside its outline, over a fill or with none; a solid pattern fills (#284).
    #[test]
    fn a_sections_hatch_draws_its_pattern_lines_on_the_cut() {
        let mut doc = Document::default();
        let cube = cut_cube(&mut doc);
        let blue = [0.0, 0.0, 1.0];
        doc.set_colour(&[cube], Some(blue));
        let mut hatch = SectionHatch::new("Hatch1");
        hatch.scale = 0.5;
        for fill in [SectionFill::None, SectionFill::Solid(PLANE)] {
            let style = SectionStyle {
                fill,
                hatch: Some(hatch.clone()),
            };
            doc.set_section_style(&[cube], Some(style));
            let cuts = doc.planes_cutting(ClipView::Viewport(0));
            let made = sections_for(doc.state(), &cuts, [0.0; 3]);
            assert_eq!(made.faces.is_empty(), fill == SectionFill::None);
            assert!(made.lines.len() > 4, "{} ends", made.lines.len());
            for end in made.lines.iter() {
                let [x, y, z] = end.position;
                assert!((z - 5.0).abs() < 1e-4, "on the cut: {z}");
                assert!((-1e-4..=10.0001).contains(&x) && (-1e-4..=10.0001).contains(&y));
                // On the side the plane keeps, so the plane does not cut it away.
                assert!(f64::from(z - 5.0) * cuts[0].keep[2] > 0.0);
                assert_eq!((end.colour, end.width), (blue, -1.0));
            }
        }
        hatch.pattern = "Solid".to_owned();
        let style = SectionStyle {
            fill: SectionFill::None,
            hatch: Some(hatch),
        };
        doc.set_section_style(&[cube], Some(style));
        assert_eq!(colours(&doc), vec![blue], "a solid pattern fills");
    }
}

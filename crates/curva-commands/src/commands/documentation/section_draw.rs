//! `SectionDraw`: cuts one section from a section line (spec `docs/specs/plan-and-section-drawings.md`).
//! The solids the line cuts, between its two ends, give their cut outlines. Behind the cut, up to
//! the line's depth, the visible edges of what lies beyond are drawn too. All of it goes on the
//! `Sections::Drawing` layer, in one undo step, and each piece remembers the section line it came
//! from.
//!
//! The section is the plane through the line, standing up. Beyond it, what is drawn is seen from the
//! viewer's side, looking away from the line; what lies on the viewer's side of the plane is left
//! out. Materials per layer and the redraw on a model change are not done yet.

use super::section_line::{DEPTH_DEFAULT_MM, DEPTH_KEY, VIEWER_KEY};
use crate::Message;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::slabs::SLAB_TYPE;
use curva_document::clipping::{PlaneCut, SectionFill};
use curva_document::cutting::{clipped_body, cut_outlines, layer_material};
use curva_document::{Document, Object, Shape};
use curva_kernel::hidden::{Options, View, hidden_lines};
use curva_kernel::{Body, Curve, Point};

/// The layer the section drawing goes on, under the section lines' layer.
pub const DRAWING_LAYER: &str = "Sections::Drawing";
/// The user-text key on each drawn line: the id of the section line it came from, so the drawing
/// can be cut again when the model changes.
pub const SOURCE_KEY: &str = "curva.va.section.source";
/// The user-text key on a drawn line of an object's layer: its position in the object's style.
pub const LAYER_KEY: &str = "curva.va.section.layer";
/// The user-text key on a drawn line of a layer with a material: the material, as the style has
/// it when the section is drawn.
pub const MATERIAL_KEY: &str = "curva.va.section.material";

/// The tags a drawn line takes: pairs of user-text key and value.
type Tags = Vec<(String, String)>;
/// The outlines drawn, each with the tags of its part.
type Drawn = Vec<(Curve, Tags)>;
/// The parts kept behind the cut, each with the tags of its part.
type Behind = Vec<(Body, Tags)>;

/// The solids of an object, each with the tags its cut lines take. A solid is one part with no
/// tags. An OPO object, such as a slab, is cut through its built copy: one part for each layer,
/// tagged with its position in the style (the part's id, which the build gave in order) and the
/// layer's material as the style has it now, so a changed material shows at the next drawing.
fn parts_of(doc: &Document, object: &Object) -> Vec<(Body, Tags)> {
    if let Some(body) = object.shape.body().filter(|b| b.is_solid()) {
        return vec![(body.clone(), Vec::new())];
    }
    let Some(opo) = doc.opo_object(object.id) else {
        return Vec::new();
    };
    let Some(built) = opo.built else {
        return Vec::new();
    };
    let Some(copy) = doc.state().blocks.iter().find(|d| d.id == built) else {
        return Vec::new();
    };
    // The slab's style is its object's `style`, not its values (since #1407).
    let style = (opo.opo_type == SLAB_TYPE)
        .then(|| opo.style.as_ref().map(|s| s.name.clone()))
        .flatten();
    // The parts are numbered in the order the build gave them, one for each layer of the style.
    // If the style and the copy disagree (a layer the build dropped), the parts are drawn with no
    // layer or material: a wrong material is worse than none.
    let styled = style.as_deref().and_then(|name| {
        let style_layers = doc
            .object_styles()
            .iter()
            .find(|s| s.kind == "slab" && s.name == name)?
            .layers
            .len();
        Some((name, style_layers))
    });
    let aligned = styled.is_none_or(|(_, layers)| layers == copy.objects.len());
    copy.objects
        .iter()
        .filter_map(|part| {
            let body = part.shape.body().filter(|b| b.is_solid())?.clone();
            if !aligned {
                return Some((body, Vec::new()));
            }
            let mut tags = vec![(LAYER_KEY.to_owned(), part.id.to_string())];
            if let Some((name, _)) = styled
                && let Some(material) = layer_material(doc.object_styles(), "slab", name, part.id)
            {
                tags.push((MATERIAL_KEY.to_owned(), material));
            }
            Some((body, tags))
        })
        .collect()
}

/// The recipe.
#[derive(Default)]
pub struct SectionDraw;

impl Recipe for SectionDraw {
    const NAME: &'static str = "sectiondraw";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::undo()];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.sectiondraw.line")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let Some(Value::Objects(ids)) = cx.values.first() else {
            return Ok(Made::default());
        };
        let state = cx.doc.state();
        let not_a_line = || Message::with("error.sectiondraw.notline", Vec::new());
        let line = state
            .objects
            .iter()
            .find(|o| ids.contains(&o.id) && o.user_text.contains_key(VIEWER_KEY))
            .ok_or_else(not_a_line)?;
        let sample = line
            .curve()
            .ok_or_else(not_a_line)?
            .sample()
            .map_err(not_made)?;
        let (Some(&first), Some(&last)) = (sample.first(), sample.last()) else {
            return Ok(Made::default());
        };
        let viewer: f64 = line
            .user_text
            .get(VIEWER_KEY)
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        let unit_mm = state.unit.millimetres();
        let depth_mm: f64 = line
            .user_text
            .get(DEPTH_KEY)
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEPTH_DEFAULT_MM);

        // The line lies flat in plan. Along it, and the horizontal normal towards the viewer, as
        // the arrows on the line point; away from the viewer is the way the section looks.
        let (dx, dy) = (last[0] - first[0], last[1] - first[1]);
        let length = dx.hypot(dy);
        if length < 1e-9 {
            return Ok(Made::default());
        }
        let along = [dx / length, dy / length, 0.0];
        let towards = [-along[1] * viewer, along[0] * viewer, 0.0];
        let away = [-towards[0], -towards[1], 0.0];
        let depth = depth_mm / unit_mm;

        let (end_cuts, behind_cuts) = cut_planes(first, last, along, away, towards, depth);

        let (mut drawn, behind) = cut_solids(cx.doc, first, towards, &end_cuts, &behind_cuts);
        let cuts = drawn.len();

        // The visible edges beyond the cut, seen from the viewer's side (see `beyond_lines`).
        let beyond = beyond_lines(&behind, first, away)?;
        let beyond_count = beyond.len();
        drawn.extend(beyond);
        let (curves, tags): (Vec<Curve>, Vec<Tags>) = drawn.into_iter().unzip();

        // A drawing made before from this line is replaced: only the lines that remember this
        // section line go, and anything drawn by hand stays. One undo step does both.
        let source = line.id.to_string();
        let earlier: Vec<u64> = state
            .objects
            .iter()
            .filter(|o| o.user_text.get(SOURCE_KEY) == Some(&source))
            .map(|o| o.id)
            .collect();

        let shapes: Vec<Shape> = curves.into_iter().map(Shape::Curve).collect();
        Ok(Made {
            add: shapes,
            remove: earlier,
            edits: vec![
                Edit::LayerNew(DRAWING_LAYER.to_owned()),
                Edit::UserTextNew(SOURCE_KEY.to_owned(), line.id.to_string()),
                Edit::UserTextEach(tags),
            ],
            message: Some(Message::with(
                "done.sectiondraw",
                vec![cuts.to_string(), beyond_count.to_string()],
            )),
            ..Made::default()
        })
    }
}

/// The body with every clipping plane's cut-away part taken off, or nothing when it lies wholly
/// cut away or the engine cannot cut it.
fn clip_all(body: &Body, cuts: &[PlaneCut]) -> Option<Body> {
    let mut kept = Some(body.clone());
    for cut in cuts {
        kept = kept.and_then(|b| clipped_body(&b, cut).ok().flatten());
    }
    kept
}

/// A clipping plane through `at`, keeping the side `keep` points to.
fn cut_at(at: Point, keep: Point) -> PlaneCut {
    PlaneCut {
        frame: 0,
        origin: at,
        keep,
        section: SectionFill::None,
    }
}

/// The message for a kernel error met while cutting or drawing.
fn not_made(e: curva_kernel::KernelError) -> Message {
    Message::with("error.geometry", vec![e.to_string()])
}

/// The outlines the solids cut by `end_cuts` give, each with the tags of its part, and the parts
/// that lie behind the cut, kept by `behind_cuts`, with their tags.
fn cut_solids(
    doc: &Document,
    first: Point,
    towards: [f64; 3],
    end_cuts: &[PlaneCut],
    behind_cuts: &[PlaneCut],
) -> (Drawn, Behind) {
    let mut drawn = Vec::new();
    let mut behind = Vec::new();
    for object in doc
        .state()
        .objects
        .iter()
        .filter(|o| o.space.is_none() && !o.hidden)
    {
        for (body, part_tags) in parts_of(doc, object) {
            for curve in cut_outlines(&body, first, towards, end_cuts) {
                drawn.push((curve, part_tags.clone()));
            }
            if let Some(kept) = clip_all(&body, behind_cuts) {
                behind.push((kept, part_tags));
            }
        }
    }
    (drawn, behind)
}

/// The visible edges of the parts behind the cut, seen from the viewer's side: viewed flat, right
/// along the section and up as up, and placed on the section plane through the line. Each keeps
/// the tags of the part it came from.
fn beyond_lines(behind: &[(Body, Tags)], first: Point, away: [f64; 3]) -> Result<Drawn, Message> {
    if behind.is_empty() {
        return Ok(Vec::new());
    }
    let bodies: Vec<Body> = behind.iter().map(|(body, _)| body.clone()).collect();
    let right = [away[1], -away[0], 0.0];
    let view = View {
        eye: away.map(|c| -c * 1e9),
        forward: away,
        right,
        up: [0.0, 0.0, 1.0],
        parallel: true,
    };
    let offset = first[0] * away[0] + first[1] * away[1];
    let place = |p: Point| -> Point {
        [
            right[0] * p[0] + away[0] * offset,
            right[1] * p[0] + away[1] * offset,
            p[1],
        ]
    };
    let lines = hidden_lines(
        &bodies,
        &[],
        &view,
        Options {
            tangent_edges: false,
            first_from: None,
        },
    )
    .map_err(not_made)?;
    let mut drawn = Vec::new();
    for line in lines.iter().filter(|l| l.visible) {
        if let Ok(points) = line.curve.sample() {
            let placed: Vec<Point> = points.into_iter().map(place).collect();
            if let Ok(curve) = Curve::polyline(placed, false) {
                // The line's source is the index of the part it came from.
                let tags = behind
                    .get(line.source)
                    .map(|(_, tags)| tags.clone())
                    .unwrap_or_default();
                drawn.push((curve, tags));
            }
        }
    }
    Ok(drawn)
}

/// The clipping planes of a section line: the two ends of the line (a solid beyond either end is
/// cut away), and behind the cut the same ends, the side away from the viewer, and the depth.
fn cut_planes(
    first: Point,
    last: Point,
    along: [f64; 3],
    away: [f64; 3],
    towards: [f64; 3],
    depth: f64,
) -> ([PlaneCut; 2], [PlaneCut; 4]) {
    let end_cuts = [
        cut_at(first, along),
        cut_at(last, [-along[0], -along[1], 0.0]),
    ];
    let behind_cuts = [
        cut_at(first, along),
        cut_at(last, [-along[0], -along[1], 0.0]),
        cut_at(first, away),
        cut_at(
            [
                first[0] + away[0] * depth,
                first[1] + away[1] * depth,
                first[2],
            ],
            towards,
        ),
    ];
    (end_cuts, behind_cuts)
}

#[cfg(test)]
mod tests {
    use super::{LAYER_KEY, MATERIAL_KEY, SOURCE_KEY};
    use crate::commands::documentation::section_line::VIEWER_KEY;
    use crate::commands::run;
    use curva_document::{Document, Object};
    use curva_document::{ObjectLayer, ObjectStyle};
    use curva_kernel::Body;

    /// The drawn lines: the ones that remember the section line they came from.
    fn drawn(doc: &Document) -> Vec<&Object> {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(SOURCE_KEY))
            .map(|o| &**o)
            .collect()
    }

    /// The section line from (0,0) to (10,0), viewed from the +y side, with the depth in mm.
    /// Returns the line's id: the object that is the 10-long polyline, not its arrows.
    fn section_line(doc: &mut Document, depth: &str) -> u64 {
        run(doc, &["sectionline", "0,0", "10,0", "", "5,5", depth, ""]);
        doc.state()
            .objects
            .iter()
            .find(|o| {
                o.user_text.contains_key(VIEWER_KEY)
                    && o.curve()
                        .and_then(|c| c.length().ok())
                        .is_some_and(|l| l > 9.0)
            })
            .expect("a section line")
            .id
    }

    fn draw(doc: &mut Document, line: u64) {
        doc.select(&[line]);
        run(doc, &["sectiondraw"]);
    }

    #[test]
    fn a_box_cut_through_the_middle_gives_one_closed_outline_of_its_size() {
        let mut doc = Document::default();
        // Across the line at y = 0, between its ends: 6 wide, 10 tall.
        doc.add_body(Body::cuboid([2.0, -5.0, 0.0], [6.0, 10.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        let closed: Vec<f64> = drawn(&doc)
            .iter()
            .filter_map(|o| o.curve())
            .filter(|c| c.is_closed().unwrap_or(false))
            .filter_map(|c| c.length().ok())
            .collect();
        assert_eq!(closed.len(), 1, "{closed:?}");
        assert!((closed[0] - 32.0).abs() < 1e-3, "{}", closed[0]);
    }

    #[test]
    fn a_box_within_the_depth_on_the_far_side_gives_edges_beyond() {
        let mut doc = Document::default();
        // y from -2 to -1: on the far side of the line, 1 to 2 away, within 3000 mm.
        doc.add_body(Body::cuboid([2.0, -2.0, 0.0], [6.0, 1.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        assert!(!drawn(&doc).is_empty(), "the edges beyond the cut");
        let closed = drawn(&doc)
            .iter()
            .filter_map(|o| o.curve())
            .filter(|c| c.is_closed().unwrap_or(false))
            .count();
        assert_eq!(closed, 0, "no cut: the box does not cross the line");
    }

    #[test]
    fn a_box_past_the_depth_gives_nothing() {
        let mut doc = Document::default();
        // y from -5000 to -4000: beyond the 3000 mm depth.
        doc.add_body(Body::cuboid([2.0, -5000.0, 0.0], [6.0, 1000.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        assert!(drawn(&doc).is_empty());
    }

    #[test]
    fn drawing_again_replaces_the_drawing_and_keeps_hand_drawn_lines() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([2.0, -5.0, 0.0], [6.0, 10.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        let first = drawn(&doc).len();
        let hand = doc.add(curva_kernel::Curve::line([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap());
        draw(&mut doc, line);
        assert_eq!(
            drawn(&doc).len(),
            first,
            "the drawing is replaced, not added to"
        );
        assert!(
            doc.state().objects.iter().any(|o| o.id == hand),
            "a hand-drawn line stays"
        );
    }

    /// A section line between two points, viewed from the side of `click`, with its depth in mm.
    fn section_line_between(doc: &mut Document, from: &str, to: &str, click: &str) -> u64 {
        run(doc, &["sectionline", from, to, "", click, "", ""]);
        doc.state()
            .objects
            .iter()
            .find(|o| {
                o.user_text.contains_key(VIEWER_KEY)
                    && o.curve()
                        .and_then(|c| c.length().ok())
                        .is_some_and(|l| l > 1.0)
            })
            .expect("a section line")
            .id
    }

    #[test]
    fn a_slab_is_cut_one_region_per_layer_tagged_with_its_position() {
        let mut doc = Document::default();
        // The slab's top is at its outline, 6 m by 4 m in plan; the section runs across it at x = 3 m.
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let line = section_line_between(&mut doc, "3000,-1000", "3000,5000", "2000,0");
        draw(&mut doc, line);
        let mut positions: Vec<String> = drawn(&doc)
            .iter()
            .filter(|o| o.curve().is_some_and(|c| c.is_closed().unwrap_or(false)))
            .filter_map(|o| o.user_text.get(LAYER_KEY).cloned())
            .collect();
        positions.sort();
        assert_eq!(
            positions,
            vec!["0", "1", "2"],
            "one closed region per layer"
        );
    }
    /// A slab style with three layers, as the IfcSlab template has them, with their materials.
    fn floor_style() -> ObjectStyle {
        let layer =
            |id: u32, thickness: f64, function: &str, core: bool, material: &str| ObjectLayer {
                id,
                thickness,
                function: function.into(),
                core,
                material: Some(material.into()),
            };
        ObjectStyle {
            kind: "slab".into(),
            name: "Floor".into(),
            sizes: Vec::new(),
            layers: vec![
                layer(1, 0.060, "finish", false, "cement_screed"),
                layer(2, 0.030, "insulation", false, "insulation"),
                layer(3, 0.200, "structure", true, "concrete"),
            ],
            next_layer_id: 4,
            extra: Default::default(),
        }
    }

    /// The material of each closed region of the drawing, in layer order.
    fn materials(doc: &Document) -> Vec<String> {
        let mut regions: Vec<(String, String)> = drawn(doc)
            .iter()
            .filter(|o| o.curve().is_some_and(|c| c.is_closed().unwrap_or(false)))
            .map(|o| {
                (
                    o.user_text.get(LAYER_KEY).cloned().unwrap_or_default(),
                    o.user_text.get(MATERIAL_KEY).cloned().unwrap_or_default(),
                )
            })
            .collect();
        regions.sort();
        regions.into_iter().map(|(_, material)| material).collect()
    }

    #[test]
    fn a_changed_material_shows_at_the_next_drawing() {
        let mut doc = Document::default();
        doc.add_object_style(floor_style());
        run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        let slab = doc
            .state()
            .objects
            .iter()
            .map(|o| o.id)
            .find(|id| doc.opo_object(*id).is_some())
            .expect("a slab");
        doc.edit_opo(slab, |o| {
            o.style = Some(curva_document::opo::StyleRef {
                name: "Floor".into(),
                size: None,
            });
        });
        let line = section_line_between(&mut doc, "3000,-1000", "3000,5000", "2000,0");
        draw(&mut doc, line);
        assert_eq!(materials(&doc), ["cement_screed", "insulation", "concrete"]);

        doc.edit_object_style("slab", "Floor", |s| {
            s.layers[1].material = Some("plaster".into());
        });
        draw(&mut doc, line);
        assert_eq!(materials(&doc), ["cement_screed", "plaster", "concrete"]);
    }

    #[test]
    fn a_box_on_the_viewers_side_gives_nothing() {
        let mut doc = Document::default();
        // y from 1 to 2: on the viewer's side of the line, which is left out.
        doc.add_body(Body::cuboid([2.0, 1.0, 0.0], [6.0, 1.0, 10.0]).unwrap());
        let line = section_line(&mut doc, "3000");
        draw(&mut doc, line);
        assert!(drawn(&doc).is_empty());
    }
}

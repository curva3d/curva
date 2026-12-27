//! A detail's model on the page (spec `drawing-output.md` §2): what its frame shows, cut by the
//! planes that cut the detail and drawn as the screen draws it. A wireframe detail prints every
//! edge; a shaded one prints the lines in front, from the exact hidden lines Make2D draws, so a
//! solid hides what is behind it. Section fills print in their colours.

use super::{Placing, PrintColour, Style, marks_of, plan, prints, shape_lines, style_of};
use crate::Camera;
use crate::page_hatch::MODEL_VIEW_DENOMINATOR;
use curva_document::annotation::Annotation;
use curva_document::clipping::{ClipView, PlaneCut};
use curva_document::cutting::{clipped_body, clipped_curve, sections};
use curva_document::drawing::Mark;
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_document::shape_store::{ShapeKeeper, Viewpoint};
use curva_document::{Document, Layer, Object, Shape, State};
use curva_kernel::hidden::{DrawnLine, Options, View, hidden_lines};
use curva_document::plan::ceiling::{Span, ceiling_limit};
use curva_kernel::{Body, Curve, Point};

/// An object and its layer, which the lines it prints come from.
type Source<'a> = (&'a Object, Option<&'a Layer>);

/// The solids and curves a detail shows, cut by its planes, each with the object it comes from
/// (in the order `hidden_lines` takes its inputs: solids first). A solid that does not print still
/// hides what is behind it.
#[derive(Default)]
struct Cut<'a> {
    bodies: Vec<Body>,
    curves: Vec<Curve>,
    from: Vec<Source<'a>>,
    /// Whether each input's own lines print, parallel to `from`.
    drawn: Vec<bool>,
}

impl Cut<'_> {
    /// Whether the input `source` prints its own lines.
    fn draws(&self, source: usize) -> bool {
        self.drawn.get(source).copied().unwrap_or(false)
    }
}

/// The view plane `hidden_lines` draws on, as the camera sees it: its eye and axes, and the
/// distance at which a perspective view keeps the scene's size.
struct Plane {
    eye: Point,
    forward: Point,
    right: Point,
    up: Point,
    focus: f64,
}

impl Plane {
    /// The model point that a point of the view plane stands for: on the plane `focus` ahead of
    /// the eye, which the camera puts on paper where the view plane point is.
    fn model(&self, p: Point) -> Point {
        std::array::from_fn(|i| {
            self.eye[i] + self.forward[i] * self.focus + self.right[i] * p[0] + self.up[i] * p[1]
        })
    }
}

/// What a view prints of the model: the camera it is seen through, the planes that cut it, the
/// layers it leaves out, and whether it draws hidden lines (a wireframe does not).
pub struct ViewCut<'a> {
    pub camera: &'a Camera,
    pub cuts: &'a [PlaneCut],
    pub hidden_layers: &'a [u64],
    pub hidden_lines: bool,
}

/// Appends the marks a detail prints: its model seen through `camera` and cut by the planes
/// that cut the detail, drawn as the screen draws it.
pub(super) fn detail_marks(
    doc: &Document,
    detail: &Detail,
    camera: &Camera,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let cuts = doc.planes_cutting(ClipView::Detail(detail.frame));
    // A ceiling plan shows the floor plan's cut from below: only what lies above the cut is kept.
    let ceiling;
    let state = if detail.projection == CEILING_PROJECTION {
        ceiling = ceiling_state(doc, plan_cut(&cuts));
        &ceiling
    } else {
        doc.state()
    };
    let view = ViewCut {
        camera,
        cuts: &cuts,
        hidden_layers: &detail.hidden_layers,
        hidden_lines: detail.display != "Wireframe",
    };
    view_marks(
        state,
        &view,
        placing,
        fields,
        colour_mode,
        cut_style,
        marks,
    )
}

/// The projection a detail takes for a reflected ceiling plan: the floor plan's cut seen from below, read
/// the same way round (a top view, as the projection key of a standard view).
pub const CEILING_PROJECTION: &str = "Ceiling";

/// The OPO type of a slab, as the architecture crate names it (its `SLAB_TYPE`).
const SLAB_OPO_TYPE: &str = "IfcSlab";

/// The state a ceiling plan draws: the objects that reach above `cut` and start below the ceiling. The ceiling
/// is the lowest slab above the cut, or the next level when there is none, and none at all above the top level.
fn ceiling_state(doc: &Document, cut: f64) -> State {
    let state = doc.state();
    let slabs: Vec<Span> = state
        .objects
        .iter()
        .filter(|object| matches!(&object.shape, Shape::Opo(opo) if opo.opo_type == SLAB_OPO_TYPE))
        .filter_map(|object| doc.object_span(object.id))
        .collect();
    let next_level = state
        .levels
        .highest_first()
        .iter()
        .map(|level| level.elevation)
        .filter(|elevation| *elevation > cut)
        .min_by(f64::total_cmp);
    let limit = ceiling_limit(&slabs, cut, next_level);
    let mut ceiling = state.clone();
    ceiling.objects.retain(|object| {
        doc.object_span(object.id)
            .is_some_and(|span| span.top > cut && span.bottom < limit)
    });
    ceiling
}

/// Appends the marks of a view of the model, as `view` sees it: its solids cut by its planes, the
/// fills and hatches of those cuts, its hidden or edge lines, and the objects that print as they are.
pub(super) fn view_marks(
    state: &State,
    view: &ViewCut<'_>,
    placing: &Placing<'_>,
    fields: &FieldContext,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let camera = view.camera;
    let (cut, others) = cut_model(state, view.hidden_layers, view.cuts);
    let picture = Picture { camera, placing };
    let unhatched = fill_marks(
        state,
        view.hidden_layers,
        view.cuts,
        &picture,
        colour_mode,
        cut_style,
        marks,
    );
    let drawn = view.hidden_lines.then(|| hidden(camera, &cut)).flatten();
    match drawn {
        Some(lines) => hidden_marks(state, camera, &cut, &lines, placing, colour_mode, marks),
        None => edge_marks(state, &cut, placing, colour_mode, marks),
    }
    let placing = Placing {
        project: placing.project,
        frame: placing.frame,
        cuts: view.cuts,
    };
    for (object, layer) in others {
        marks_of(state, object, layer, &placing, fields, colour_mode, marks);
    }
    unhatched
}

/// The page of a view of the model, as a plan's page is: the model seen on the view's own plane, its
/// right and up in model units, with the model's origin projected onto that plane at the page's
/// origin. The pane pans and zooms over it, so a zoom does not rebuild it.
#[must_use]
pub fn view_page(
    state: &State,
    view: &ViewCut<'_>,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    fields: &FieldContext,
) -> Vec<Mark> {
    let (_forward, right, up) = view.camera.axes();
    let unit_mm = state.unit.millimetres();
    // The page's origin is the model's origin, projected onto the view's plane, so a point's page
    // position is its right and up components from the origin.
    let project = move |p: Point| {
        Some([
            (p[0] * right[0] + p[1] * right[1] + p[2] * right[2]) * unit_mm,
            (p[0] * up[0] + p[1] * up[1] + p[2] * up[2]) * unit_mm,
        ])
    };
    let placing = Placing {
        project: &project,
        frame: None,
        cuts: view.cuts,
    };
    let mut marks = Vec::new();
    view_marks(
        state,
        view,
        &placing,
        fields,
        colour_mode,
        cut_style,
        &mut marks,
    );
    marks
}

/// Splits a detail's printed objects into the solids and curves that its planes leave, and the
/// others, which print as they are. On a plan, a copy's solids are cut as its plan says (#987): a
/// part the plan leaves out is not kept, and a solid it does not draw still hides what is behind.
fn cut_model<'a>(
    state: &'a State,
    hidden_layers: &[u64],
    cuts: &[PlaneCut],
) -> (Cut<'a>, Vec<Source<'a>>) {
    let on_plan = plan::is_plan(cuts);
    let (mut bodies, mut curves, mut others) = (Vec::new(), Vec::new(), Vec::new());
    // A clipping plane's own rectangle is not printed, as Rhino prints by default.
    let is_plane = |id| state.clipping_planes.iter().any(|plane| plane.frame == id);
    for entry in state
        .objects
        .iter()
        .filter(|o| o.space.is_none() && !is_plane(o.id))
    {
        let object: &Object = entry;
        let Some(layer) = prints(state, object, hidden_layers) else {
            continue;
        };
        let Some(shapes) = solid_shapes(state, object) else {
            others.push((object, layer));
            continue;
        };
        // On a plan, the copy's curves that its plan also lists print once, from the plan (#987).
        let (lines, solids) = if on_plan {
            let lines: Vec<Curve> = plan::placed(state, object)
                .map(|plan| {
                    plan.lines
                        .into_iter()
                        .map(|line| line.curve)
                        .chain(plan.below.into_iter().map(|line| line.curve))
                        .collect()
                })
                .unwrap_or_default();
            (lines, plan::solid_plan(state, object))
        } else {
            (Vec::new(), None)
        };
        for (index, shape) in shapes.into_iter().enumerate() {
            match shape {
                Shape::Body(body) => {
                    let (left_out, drawn) = match &solids {
                        Some(solids) => (
                            solids.left_out.contains(&index),
                            solids.drawn.contains(&index),
                        ),
                        None => (false, true),
                    };
                    if !left_out {
                        bodies.extend(
                            cut_body(&body, cuts).map(|kept| (kept, (object, layer), drawn)),
                        );
                    }
                }
                Shape::Curve(curve) if lines.contains(&curve) => {}
                Shape::Curve(curve) => curves.extend(
                    clipped_curve(&curve, cuts, None)
                        .into_iter()
                        .map(|piece| (piece, (object, layer))),
                ),
                _ => {}
            }
        }
    }
    let mut cut = Cut::default();
    for (body, source, drawn) in bodies {
        cut.bodies.push(body);
        cut.from.push(source);
        cut.drawn.push(drawn);
    }
    for (curve, source) in curves {
        cut.curves.push(curve);
        cut.from.push(source);
        cut.drawn.push(true);
    }
    (cut, others)
}

/// The shapes an object is made of, when all are solids or curves, which the planes cut; `None`
/// for any other, which prints as it is.
fn solid_shapes(state: &State, object: &Object) -> Option<Vec<Shape>> {
    let shapes: Vec<Shape> = match object.shape.as_instance() {
        Some(instance) => state
            .instance_shapes(&instance)
            .into_iter()
            .map(|(shape, _)| shape)
            .collect(),
        None => vec![object.shape.clone()],
    };
    shapes
        .iter()
        .all(|shape| matches!(shape, Shape::Body(_) | Shape::Curve(_)))
        .then_some(shapes)
}

/// The part of a body the planes leave, or `None` when they cut it away. A body the engine
/// cannot cut prints whole rather than vanishing.
fn cut_body(body: &Body, cuts: &[PlaneCut]) -> Option<Body> {
    let mut kept = body.clone();
    for cut in cuts {
        match clipped_body(&kept, cut) {
            Ok(Some(part)) => kept = part,
            Ok(None) => return None,
            Err(_) => {}
        }
    }
    Some(kept)
}

/// The exact visible and hidden lines of the cut model seen through `camera`, as the engine
/// draws them; `None` where the engine cannot.
fn hidden(camera: &Camera, cut: &Cut) -> Option<Vec<DrawnLine>> {
    let (forward, right, up) = camera.axes();
    let view = View {
        eye: camera.eye(),
        forward,
        right,
        up,
        parallel: camera.is_parallel(),
    };
    hidden_lines(&cut.bodies, &cut.curves, &view, Options::default()).ok()
}

/// The visible lines of a shaded detail, put back into the model so that they print where the
/// camera puts them.
fn hidden_marks(
    state: &State,
    camera: &Camera,
    cut: &Cut,
    drawn: &[DrawnLine],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let (forward, right, up) = camera.axes();
    let eye = camera.eye();
    let plane = Plane {
        eye,
        forward,
        right,
        up,
        focus: scene_focus(&cut.bodies, &cut.curves, eye, forward),
    };
    for line in drawn
        .iter()
        .filter(|line| line.visible && cut.draws(line.source))
    {
        let (Ok(samples), Some(&(object, layer))) =
            (line.curve.sample(), cut.from.get(line.source))
        else {
            continue;
        };
        let model: Vec<Point> = samples.into_iter().map(|p| plane.model(p)).collect();
        let style = style_of(state, object, layer, colour_mode);
        push_lines(placing.line(&model), object.id, &style, marks);
    }
}

/// The distance along `forward` to the middle of the scene: the scale `hidden_lines` keeps for a
/// perspective view, taken as its own does.
fn scene_focus(bodies: &[Body], curves: &[Curve], eye: Point, forward: Point) -> f64 {
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    let mut grow = |p: Point| {
        for (axis, value) in p.into_iter().enumerate() {
            low[axis] = low[axis].min(value);
            high[axis] = high[axis].max(value);
        }
    };
    for body in bodies {
        if let Ok((lo, hi)) = body.bounds() {
            grow(lo);
            grow(hi);
        }
    }
    for curve in curves {
        if let Ok(points) = curve.sample() {
            points.into_iter().for_each(&mut grow);
        }
    }
    let middle: Point = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    let along: f64 = (0..3).map(|i| (middle[i] - eye[i]) * forward[i]).sum();
    along.max(1e-9)
}

/// Every edge and curve of the cut model, as a wireframe prints them.
fn edge_marks(
    state: &State,
    cut: &Cut,
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    marks: &mut Vec<Mark>,
) {
    let shapes = cut
        .bodies
        .iter()
        .map(|body| Shape::Body(body.clone()))
        .chain(cut.curves.iter().map(|curve| Shape::Curve(curve.clone())));
    for ((shape, &(object, layer)), &drawn) in shapes.zip(&cut.from).zip(&cut.drawn) {
        if !drawn {
            continue;
        }
        let style = style_of(state, object, layer, colour_mode);
        for points in shape_lines(&shape) {
            push_lines(placing.line(&points), object.id, &style, marks);
        }
    }
}

/// What a detail's marks are drawn through: the camera that sees the model, and the placing that puts
/// its points on paper.
struct Picture<'a, 'b> {
    camera: &'a Camera,
    placing: &'a Placing<'b>,
}

/// The section fills and hatch lines of the planes that cut the detail, for the objects it shows,
/// and on a plan the plan's own marks.
fn fill_marks(
    state: &State,
    hidden_layers: &[u64],
    cuts: &[PlaneCut],
    picture: &Picture<'_, '_>,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let (camera, placing) = (picture.camera, picture.placing);
    for section in sections(state, cuts, |object| {
        prints(state, object, hidden_layers).is_some()
    }) {
        let contours: Vec<Vec<[f64; 2]>> = section
            .loops
            .iter()
            .filter_map(|outline| outline.sample().ok())
            .map(|points| in_front(&points, true, camera))
            .filter_map(|points| placing.outline(&points))
            .collect();
        if !contours.is_empty() {
            for colour in &section.fills {
                marks.push(Mark::Fill {
                    contours: contours.clone(),
                    colour: colour_mode.ink(*colour),
                    source: Some(section.object),
                });
            }
        }
        let hatch = Style {
            colour: colour_mode.ink(section.colour),
            width: super::paper_weights::HATCH_MM,
            dashes: Vec::new(),
        };
        for &(a, b) in &section.hatch {
            let line = in_front(&[a, b], false, camera);
            push_lines(placing.line(&line), section.object, &hatch, marks);
        }
    }
    if plan::is_plan(cuts) {
        plan_marks(state, detail, cuts, placing, colour_mode, cut_style, marks)
    } else {
        Vec::new()
    }
}

/// Whether an object's outline, projected onto the sheet, overlaps the detail's frame. With no frame
/// everything is shown, and an outline that projects to nothing is not.
fn inside_frame(points: &[Point], placing: &Placing<'_>) -> bool {
    let Some([lo, hi]) = placing.frame else {
        return true;
    };
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut any = false;
    for p in points {
        if let Some(q) = (placing.project)(*p) {
            any = true;
            for i in 0..2 {
                min[i] = min[i].min(q[i]);
                max[i] = max[i].max(q[i]);
            }
        }
    }
    any && min[0] <= hi[0] && max[0] >= lo[0] && min[1] <= hi[1] && max[1] >= lo[1]
}

/// The points of a closed outline (`closed`) or of a line, cut at the near plane of a
/// perspective camera: a point behind the camera has no place on paper, and cutting the outline
/// there keeps the fill of the part in front of it instead of dropping the whole face (#1186).
/// A parallel camera sees every point, so the points are returned as they are.
fn in_front(points: &[Point], closed: bool, camera: &Camera) -> Vec<Point> {
    if camera.is_parallel() || points.len() < 2 {
        return points.to_vec();
    }
    let (eye, forward) = (camera.eye(), camera.forward());
    // Depth as `Projector::project` reads it (camera.rs), kept clear of its 1e-9 behind limit.
    let depth =
        |p: &Point| -> f64 { (0..3).map(|i| (p[i] - eye[i]) * forward[i]).sum::<f64>() - 1e-6 };
    let edges = if closed {
        points.len()
    } else {
        points.len() - 1
    };
    let mut out = Vec::with_capacity(points.len() + 1);
    for i in 0..edges {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let (da, db) = (depth(&a), depth(&b));
        if da > 0.0 {
            out.push(a);
        }
        if (da > 0.0) != (db > 0.0) {
            let t = da / (da - db);
            out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t));
        }
    }
    out
}

/// Whether a plan's sheet is placed through the shape store (`plan::placed_sheet_kept`) rather than
/// the full run (`plan::placed_sheet`). Off until the store has been in use for a while; a code
/// switch, not a setting.
const KEPT_PLANS: bool = true;

/// One metre in the model's own units, the store's grid cell: a metre is a fair size for the
/// objects a plan holds, whichever unit the model is drawn in.
fn metre_in_model_units(state: &State) -> f64 {
    1000.0 / state.unit.millimetres()
}

/// What drawing a placed plan needs: the state, the cut planes, where points land and the look.
/// The paper and the screen both draw a plan this way, each with its own placing.
struct PlanLook<'a> {
    state: &'a State,
    cuts: &'a [PlaneCut],
    placing: &'a Placing<'a>,
    denominator: f64,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    /// What lies above the cut: hidden, dashed or solid, as the view's style or the detail's setting says.
    above: curva_document::style::Above,
}

/// The cut lines' width and colour from a view's style, for a plan on screen (live-plans spec §1), so
/// the screen and the PDF can take them from the same style. `None` keeps the paper weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutStyle {
    /// The cut lines' width, in millimetres on the page.
    pub width: f64,
    /// The cut lines' colour, as the screen draws it.
    pub colour: [f32; 3],
    /// What lies above the cut, from the view's style (`Hide` by default).
    pub above: curva_document::style::Above,
}

impl CutStyle {
    /// The cut style of a view's style. The screen and every PDF of that view both take it from here,
    /// so they cannot drift apart.
    #[must_use]
    pub fn of_view(style: &curva_document::style::ViewStyle) -> Self {
        let [red, green, blue] = style.drawings.cut.colour.0;
        Self {
            width: f64::from(style.drawings.cut.width),
            colour: [f32::from(red), f32::from(green), f32::from(blue)].map(|part| part / 255.0),
            above: style.drawings.above,
        }
    }

    /// The cut style of an optional view: `None` where there is no view, which keeps the paper weights.
    /// A sheet's detail passes its view here once details have one, so connecting it is one line.
    #[must_use]
    pub fn for_view(view: Option<&curva_document::style::ViewStyle>) -> Option<Self> {
        view.map(Self::of_view)
    }
}

/// The plane a plan is cut at: its highest plane, which keeps what lies below it.
fn plan_cut(cuts: &[PlaneCut]) -> f64 {
    let cut = cuts
        .iter()
        .map(|plane| plane.origin[2])
        .fold(f64::NEG_INFINITY, f64::max);
    if cut.is_finite() { cut } else { 0.0 }
}

/// What a plan page keeps between its builds: each object's placed plan, with the fingerprint it was
/// placed from. An object that has not changed is not placed again.
pub type PlanKeeper = ShapeKeeper<(u128, Option<plan::Placed>)>;

/// An empty keeper for a plan page of `state`, whose grids suit the model's units.
#[must_use]
pub fn plan_keeper(state: &State) -> PlanKeeper {
    ShapeKeeper::new(metre_in_model_units(state))
}

/// The placed plans of `objects` on the cut at `cut`, from the kept results when `KEPT_PLANS` is on.
fn placed_plans(
    state: &State,
    objects: &[&Object],
    cut: f64,
    in_frame: &dyn Fn(&[Point]) -> bool,
) -> Vec<Option<plan::Placed>> {
    if KEPT_PLANS {
        // A keeper for this sheet alone: it gives what the full run gives, and is the path a
        // print keeps between sheets once the store has been used for a while.
        placed_plans_kept(&mut plan_keeper(state), state, objects, cut, in_frame)
    } else {
        let shown_level = plan::shown_level(&state.levels, cut);
        plan::placed_sheet(state, shown_level, objects, in_frame)
    }
}

/// The placed plans of `objects` on the cut at `cut`, from `keeper`'s results for the objects that have
/// not changed since it last placed them.
fn placed_plans_kept(
    keeper: &mut PlanKeeper,
    state: &State,
    objects: &[&Object],
    cut: f64,
    in_frame: &dyn Fn(&[Point]) -> bool,
) -> Vec<Option<plan::Placed>> {
    let shown_level = plan::shown_level(&state.levels, cut);
    plan::placed_sheet_kept(
        keeper,
        Viewpoint::plan_on(cut, shown_level),
        state,
        objects,
        in_frame,
    )
}

/// The marks of one object's placed plan, each with the object as its source.
fn plan_marks_of(
    look: &PlanLook<'_>,
    object: &Object,
    style: &Style,
    plan: &plan::Placed,
    marks: &mut Vec<Mark>,
) {
    plan::region_marks(
        &plan.regions,
        look.placing,
        look.denominator,
        look.colour_mode,
        style,
        object.id,
        marks,
    );
    // A view's cut style sets the cut walls' width and colour; the other cut parts keep their weight
    // relative to a cut wall.
    let (cut_colour, cut_width) = match look.cut_style {
        Some(cut) => (cut.colour, Some(cut.width)),
        None => (style.colour, None),
    };
    // Each line at the weight its role and category give it; the parts below the cut at the layer weight.
    for line in &plan.lines {
        // What lies above the cut is hidden, dashed or solid, from the look (see `PlanLook::above`).
        if line.role == curva_document::plan::PlanRole::Above
            && look.above == curva_document::style::Above::Hide
        {
            continue;
        }
        // A line over the cut is dashed, whatever the plan's own dashes are.
        let dashes = if line.role == curva_document::plan::PlanRole::Above
            && look.above == curva_document::style::Above::Dashed
        {
            curva_document::Linetype::Hidden.pattern().to_vec()
        } else {
            style.dashes.clone()
        };
        let line_look = Style {
            colour: style.colour,
            width: super::paper_weights::line_weight(line.role, &line.category),
            dashes,
        };
        plan_curve_marks(look, &line.curve, object.id, &line_look, marks);
    }
    for line in &plan.below {
        let below = Style {
            colour: style.colour,
            width: super::paper_weights::line_weight(line.role, &line.category),
            dashes: style.dashes.clone(),
        };
        plan_curve_marks(look, &line.curve, object.id, &below, marks);
    }
    for line in &plan.cut_outlines {
        let by_category = super::paper_weights::cut_weight(&line.category);
        let width = match cut_width {
            Some(width) => width * by_category / super::paper_weights::CUT_OUTLINE_MM,
            None => by_category,
        };
        let cut = Style {
            colour: cut_colour,
            width,
            dashes: style.dashes.clone(),
        };
        plan_curve_marks(look, &line.curve, object.id, &cut, marks);
    }
    // The object's text, at the height it has on paper whatever the plan's scale.
    for text in &plan.texts {
        let model = plan::text_at_scale(text, look.denominator, look.state.unit.millimetres());
        let drawing =
            curva_document::shape::annotation_drawing(&Annotation::Text(model), look.state, None);
        for glyph in &drawing.lines {
            if let Ok(points) = glyph.sample() {
                push_lines(look.placing.line(&points), object.id, style, marks);
            }
        }
    }
}

/// The marks of one plan curve, cut by the detail's planes, in `line_look`.
fn plan_curve_marks(
    look: &PlanLook<'_>,
    curve: &Curve,
    source: u64,
    line_look: &Style,
    marks: &mut Vec<Mark>,
) {
    for piece in clipped_curve(curve, look.cuts, None) {
        for points in shape_lines(&Shape::Curve(piece)) {
            push_lines(look.placing.line(&points), source, line_look, marks);
        }
    }
}

/// The marks of the plan of every visible object on the cut at `cut`, as a page: each object's
/// lines, fills and text, with the object as each mark's source. `project` maps model points to the
/// page's millimetres (`None` for a point it cannot place), and `frame` clips to a box on the page.
/// Layers in `hidden_layers` are left out. This is the page a sheet's detail draws, so a plan on
/// screen and in the PDF are the same marks. `keeper` holds the placed plans between builds, so only
/// the objects that changed are placed again; what it holds for objects that are gone is dropped.
#[allow(clippy::too_many_arguments)] // The keeper is the one argument over the usual seven.
pub fn plan_page(
    keeper: &mut PlanKeeper,
    state: &State,
    cut: f64,
    hidden_layers: &[u64],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    frame: Option<[[f64; 2]; 2]>,
    denominator: f64,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
) -> Vec<Mark> {
    let shown: Vec<(&Object, Option<&Layer>)> = state
        .objects
        .iter()
        .filter(|o| o.space.is_none())
        .filter_map(|entry| {
            let object: &Object = entry;
            prints(state, object, hidden_layers).map(|layer| (object, layer))
        })
        .collect();
    let objects: Vec<&Object> = shown.iter().map(|(object, _)| *object).collect();
    let cuts: &[PlaneCut] = &[];
    let placing = Placing {
        project,
        frame,
        cuts,
    };
    let in_frame = |points: &[Point]| inside_frame(points, &placing);
    let placed = placed_plans_kept(keeper, state, &objects, cut, &in_frame);
    let live: std::collections::HashSet<u64> =
        state.objects.iter().map(|object| object.id).collect();
    keeper.keep_only(&|id| live.contains(&id));
    let look = PlanLook {
        state,
        cuts,
        placing: &placing,
        denominator,
        colour_mode,
        cut_style,
        above: cut_style.map_or(curva_document::style::Above::Hide, |cut| cut.above),
    };
    let mut marks = Vec::new();
    for ((object, layer), plan) in shown.into_iter().zip(placed) {
        let Some(plan) = plan else {
            continue;
        };
        let style = style_of(state, object, layer, colour_mode);
        plan_marks_of(&look, object, &style, &plan, &mut marks);
    }
    marks
}

/// The plan's own marks on a plan detail (#987), for the objects it shows: each region in its
/// material, then the lines the plan adds (a swing, a jamb, the outline of each region), cut by the
/// planes. They print as the plan draws them, so no solid hides them. A detail's scale is paper per
/// model, so the sheet's denominator is its reciprocal.
fn plan_marks(
    state: &State,
    detail: &Detail,
    cuts: &[PlaneCut],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let denominator = detail
        .scale
        .map_or(MODEL_VIEW_DENOMINATOR, |scale| 1.0 / scale);
    // The objects this detail draws: a joint is left out only between objects it shows, so a hidden
    // or off-layer neighbour cannot remove a line.
    let shown: Vec<_> = state
        .objects
        .iter()
        .filter(|o| o.space.is_none())
        .filter_map(|entry| {
            let object: &Object = entry;
            prints(state, object, &detail.hidden_layers).map(|layer| (object, layer))
        })
        .collect();
    let objects: Vec<&Object> = shown.iter().map(|(object, _)| *object).collect();
    // Only what the frame shows counts: an object whose outline lies wholly outside it cannot
    // remove a line from its neighbour.
    let in_frame = |points: &[Point]| inside_frame(points, placing);
    let placed = placed_plans(state, &objects, plan_cut(cuts), &in_frame);
    let look = PlanLook {
        state,
        cuts,
        placing,
        denominator,
        colour_mode,
        cut_style,
        // A sheet's detail has no view of its own, so its lines above the cut take the built-in style's.
        above: cut_style.map_or(
            curva_document::style::ViewStyle::shaded().drawings.above,
            |cut| cut.above,
        ),
    };
    let mut unhatched = Vec::new();
    for ((object, layer), plan) in shown.into_iter().zip(placed) {
        let Some(plan) = plan else {
            continue;
        };
        plan::unhatched(&plan.regions, &mut unhatched);
        let style = style_of(state, object, layer, colour_mode);
        plan_marks_of(&look, object, &style, &plan, marks);
    }
    unhatched
}

/// Adds each run of points as a line in the style of its object.
fn push_lines(runs: Vec<Vec<[f64; 2]>>, source: u64, style: &Style, marks: &mut Vec<Mark>) {
    for points in runs {
        marks.push(Mark::Line {
            points,
            closed: false,
            colour: style.colour,
            width: style.width,
            dashes: style.dashes.clone(),
            source: Some(source),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::{PrintColour, layout_page};
    use super::*;
    use curva_document::clipping::{ClippingPlane, SectionFill};

    /// A sheet with one detail framed at 50–150 mm, showing `projection` of the model drawn as
    /// `display`; returns the sheet and the detail's frame.
    fn sheet_with_detail(
        doc: &mut Document,
        projection: &str,
        scale: Option<f64>,
        display: &str,
    ) -> (u64, u64) {
        let paper = curva_document::layouts::paper_size("A4").unwrap();
        let sheet = doc.add_layout("Plan".to_owned(), paper, true);
        doc.set_space(Some(sheet));
        let frame = doc.add(
            Curve::polyline(
                vec![
                    [50.0, 50.0, 0.0],
                    [150.0, 50.0, 0.0],
                    [150.0, 150.0, 0.0],
                    [50.0, 150.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_detail(
            sheet,
            Detail {
                frame,
                projection: projection.to_owned(),
                target: [0.0; 3],
                distance: 4000.0,
                scale,
                display: display.to_owned(),
                locked: false,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        doc.set_space(None);
        (sheet, frame)
    }

    fn printed(doc: &Document, sheet: u64) -> Vec<Mark> {
        layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display)
            .unwrap()
            .marks
    }

    /// The objects the printed lines come from.
    fn line_sources(marks: &[Mark]) -> Vec<u64> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line { source, .. } => *source,
                Mark::Fill { .. } => None,
                Mark::Text { .. } => None,
            })
            .collect()
    }

    #[test]
    fn a_shaded_detail_leaves_out_the_lines_a_solid_hides() {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 10.0]).unwrap());
        // A line under the block, wholly hidden from above.
        let under = doc.add(Curve::line([100.0, 500.0, -500.0], [900.0, 500.0, -500.0]).unwrap());
        let (shaded, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Shaded");
        let (wireframe, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let shown = line_sources(&printed(&doc, shaded));
        assert!(shown.contains(&block), "{shown:?}");
        assert!(!shown.contains(&under), "{shown:?}");
        // A wireframe shows every edge, hidden or not.
        assert!(line_sources(&printed(&doc, wireframe)).contains(&under));
    }

    #[test]
    fn a_clipped_detail_prints_the_part_it_keeps_and_fills_its_cut() {
        for display in ["Wireframe", "Shaded"] {
            let mut doc = Document::default();
            let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
            // Curves above the block, on the side the plane cuts away and on the side it keeps.
            let cut_away =
                doc.add(Curve::line([200.0, 500.0, 1200.0], [200.0, 600.0, 1200.0]).unwrap());
            let kept =
                doc.add(Curve::line([800.0, 500.0, 1200.0], [800.0, 600.0, 1200.0]).unwrap());
            let (sheet, frame) = sheet_with_detail(&mut doc, "Top", Some(0.01), display);
            // A plane across the block at x = 500, cutting this detail.
            let plane = doc.add(
                Curve::polyline(
                    vec![
                        [500.0, -100.0, -100.0],
                        [500.0, 1100.0, -100.0],
                        [500.0, 1100.0, 1100.0],
                        [500.0, -100.0, 1100.0],
                    ],
                    true,
                )
                .unwrap(),
            );
            doc.add_clipping_plane(ClippingPlane {
                frame: plane,
                flipped: false,
                views: vec![ClipView::Detail(frame)],
                section: SectionFill::Solid([1.0, 0.0, 0.0]),
                hatch: None,
            });
            // Keep the side towards +X.
            if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
                doc.change_clipping_plane(plane, |clip| clip.flipped = true);
            }
            let marks = printed(&doc, sheet);
            let shown = line_sources(&marks);
            assert!(shown.contains(&block), "{display}: {shown:?}");
            assert!(shown.contains(&kept), "{display}: {shown:?}");
            assert!(!shown.contains(&cut_away), "{display}: {shown:?}");
            assert!(
                marks
                    .iter()
                    .any(|mark| matches!(mark, Mark::Fill { source: Some(s), .. } if *s == block)),
                "{display}: no section fill"
            );
        }
    }

    #[test]
    fn a_clipped_detail_cuts_a_meshs_lines() {
        let mut doc = Document::default();
        let frame = curva_mesh::Frame {
            origin: [0.0; 3],
            ..curva_mesh::Frame::world()
        };
        let mesh = curva_mesh::Mesh::mesh_plane(&frame, [1000.0, 1000.0], [2, 2]);
        let mesh = doc.add_shape(Shape::Mesh(mesh));
        let (sheet, detail) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let whole: Vec<f64> = xs_of(&printed(&doc, sheet), mesh);
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [250.0, -2000.0, -100.0],
                    [250.0, 2000.0, -100.0],
                    [250.0, 2000.0, 100.0],
                    [250.0, -2000.0, 100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(detail)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let cut = xs_of(&printed(&doc, sheet), mesh);
        let least = |xs: &[f64]| xs.iter().copied().fold(f64::INFINITY, f64::min);
        let most = |xs: &[f64]| xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        // At 1:100 with the model's origin at 100 mm, x = 250 is at 102.5 mm.
        assert!(least(&whole) < 102.0, "{whole:?}");
        assert!((least(&cut) - 102.5).abs() < 1e-6, "{cut:?}");
        assert!((most(&cut) - most(&whole)).abs() < 1e-6, "{cut:?}");
    }

    #[test]
    fn a_clipped_detail_cuts_a_block_copys_lines() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0, 500.0, 0.0], [1000.0, 500.0, 0.0]).unwrap());
        let (_, copy) = doc.define_block("Rail".to_owned(), [0.0; 3], &[line]);
        let (sheet, detail) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let whole = xs_of(&printed(&doc, sheet), copy);
        assert!(!whole.is_empty(), "the copy prints nothing");
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [250.0, -2000.0, -100.0],
                    [250.0, 2000.0, -100.0],
                    [250.0, 2000.0, 100.0],
                    [250.0, -2000.0, 100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(detail)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let cut = xs_of(&printed(&doc, sheet), copy);
        let least = |xs: &[f64]| xs.iter().copied().fold(f64::INFINITY, f64::min);
        // At 1:100 with the model's origin at 100 mm, x = 250 is at 102.5 mm.
        assert!(least(&whole) < 102.0, "{whole:?}");
        assert!((least(&cut) - 102.5).abs() < 1e-6, "{cut:?}");
    }

    /// The x of every point of the lines `object` prints.
    fn xs_of(marks: &[Mark], object: u64) -> Vec<f64> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    source: Some(s),
                    ..
                } if *s == object => Some(points.iter().map(|p| p[0])),
                _ => None,
            })
            .flatten()
            .collect()
    }

    #[test]
    fn a_clipping_planes_own_rectangle_is_not_printed() {
        let mut doc = Document::default();
        let (sheet, frame) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let (other, _) = sheet_with_detail(&mut doc, "Top", Some(0.01), "Wireframe");
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [-500.0, -500.0, 100.0],
                    [500.0, -500.0, 100.0],
                    [500.0, 500.0, 100.0],
                    [-500.0, 500.0, 100.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        // Neither in the detail it cuts nor in one it does not.
        for sheet in [sheet, other] {
            let shown = line_sources(&printed(&doc, sheet));
            assert!(!shown.contains(&plane), "{shown:?}");
        }
    }

    #[test]
    fn a_view_page_puts_the_models_right_and_up_on_the_views_own_axes() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [1000.0, 500.0, 300.0]).unwrap());
        let mut camera = crate::StandardView::Front.camera();
        camera.parallel = true;
        let view = ViewCut {
            camera: &camera,
            cuts: &[],
            hidden_layers: &[],
            hidden_lines: false,
        };
        let marks = view_page(
            doc.state(),
            &view,
            PrintColour::Display,
            None,
            &FieldContext::default(),
        );
        let points: Vec<[f64; 2]> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line { points, .. } => Some(points.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(!points.is_empty());
        let width = points.iter().map(|p| p[0]).fold(f64::MIN, f64::max)
            - points.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
        let height = points.iter().map(|p| p[1]).fold(f64::MIN, f64::max)
            - points.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
        // The front's right and up are the model's X and Z, so the page is the block's 1000 by 300.
        assert!((width - 1000.0).abs() < 1.0, "width {width}");
        assert!((height - 300.0).abs() < 1.0, "height {height}");
    }

    #[test]
    fn a_perspective_shaded_detail_puts_its_edges_where_the_camera_sees_them() {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 1000.0]).unwrap());
        let (sheet, _) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
        let marks = printed(&doc, sheet);
        // Where the camera puts each corner on the 100 mm frame, which starts at 50 mm, Y downward.
        let (detail, _) = doc.details_on(sheet).remove(0);
        let camera = Camera::of_detail(&detail, detail.distance);
        let corners: Vec<[f64; 2]> = (0..8)
            .map(|bits| {
                let p: Point =
                    std::array::from_fn(|axis| if (bits >> axis) & 1 == 1 { 1000.0 } else { 0.0 });
                let [x, y] = camera.project(p, [100.0, 100.0]).unwrap();
                [50.0 + x, 150.0 - y]
            })
            .collect();
        let edges: Vec<&Vec<[f64; 2]>> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    source: Some(s),
                    ..
                } if *s == block => Some(points),
                _ => None,
            })
            .collect();
        assert!(edges.len() >= 3, "{}", edges.len());
        for points in edges {
            for end in [points.first(), points.last()].into_iter().flatten() {
                assert!(
                    corners
                        .iter()
                        .any(|c| (c[0] - end[0]).abs() < 1e-6 && (c[1] - end[1]).abs() < 1e-6),
                    "{end:?} is no corner"
                );
            }
        }
    }

    #[test]
    fn a_perspective_cut_fill_keeps_the_part_in_front_of_the_camera() {
        let mut doc = Document::default();
        // A block reaching far behind the perspective camera, which stands about 8 m out.
        let block =
            doc.add_body(Body::cuboid([0.0, -16000.0, 0.0], [6000.0, 17000.0, 8000.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, "Perspective", None, "Shaded");
        // A plane across the block at x = 500, cutting this detail: two corners of its cut loop
        // lie behind the camera and two in front.
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [500.0, -20000.0, -100.0],
                    [500.0, 5000.0, -100.0],
                    [500.0, 5000.0, 9000.0],
                    [500.0, -20000.0, 9000.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([1.0, 0.0, 0.0]),
            hatch: None,
        });
        // Keep the side towards +X.
        if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[0] < 0.0) {
            doc.change_clipping_plane(plane, |clip| clip.flipped = true);
        }
        let marks = printed(&doc, sheet);
        let fills: Vec<&Vec<Vec<[f64; 2]>>> = marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Fill {
                    contours,
                    source: Some(s),
                    ..
                } if *s == block => Some(contours),
                _ => None,
            })
            .collect();
        assert!(!fills.is_empty(), "the cut fill was dropped");
        let contour = fills[0];
        assert!(
            contour.iter().any(|points| points.len() >= 3),
            "no filled contour: {contour:?}"
        );
        for point in contour.iter().flatten() {
            assert!(
                (50.0..=150.0).contains(&point[0]) && (50.0..=150.0).contains(&point[1]),
                "{point:?} is outside the detail's frame"
            );
        }
    }

    /// The lines of a page in order: their points, widths and dashes, without the sheet's own frame.
    fn lines_of(marks: &[Mark], frame: u64) -> Vec<(Vec<[f64; 2]>, f64, Vec<f64>)> {
        marks
            .iter()
            .filter_map(|mark| match mark {
                Mark::Line {
                    points,
                    width,
                    dashes,
                    source,
                    ..
                } if *source != Some(frame) => Some((points.clone(), *width, dashes.clone())),
                _ => None,
            })
            .collect()
    }

    /// The printed elevation of a detail is the same page the screen draws, scaled by the detail's scale
    /// and placed where the detail sits on the sheet: each line has the same width and dashes, and its
    /// points differ from the screen's by the scale on X and by the scale flipped on Y (paper Y goes down),
    /// to within 0.01 mm. Written, not run.
    #[test]
    fn a_detail_prints_its_elevation_page_at_its_scale_wherever_it_sits() {
        for scale in [0.02, 0.01] {
            let mut doc = Document::default();
            // An L of two blocks: a wall with a corner and a slab under it.
            doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1000.0, 200.0, 2700.0]).unwrap());
            doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [1000.0, 2000.0, 200.0]).unwrap());
            let (sheet, frame) = sheet_with_detail(&mut doc, "Front", Some(scale), "Hidden");
            let printed = lines_of(&printed(&doc, sheet), frame);
            let (detail, [low, high]) = doc.details_on(sheet).remove(0);
            let to_mm = doc.layout(sheet).unwrap().unit.millimetres();
            let model_mm = doc.state().unit.millimetres();
            let model_height = (high[1] - low[1]) * to_mm / scale / model_mm;
            let camera = Camera::of_detail(&detail, model_height);
            let view = ViewCut {
                camera: &camera,
                cuts: &[],
                hidden_layers: &[],
                hidden_lines: true,
            };
            let screen = lines_of(
                &view_page(
                    doc.state(),
                    &view,
                    PrintColour::Display,
                    None,
                    &FieldContext::default(),
                ),
                frame,
            );
            assert!(!printed.is_empty());
            assert_eq!(printed.len(), screen.len(), "scale {scale}: line count");
            let (print_origin, screen_origin) = (printed[0].0[0], screen[0].0[0]);
            for (print, page) in printed.iter().zip(&screen) {
                assert_eq!(print.1, page.1, "scale {scale}: widths");
                assert_eq!(print.2, page.2, "scale {scale}: dashes");
                assert_eq!(print.0.len(), page.0.len(), "scale {scale}: points");
                for (p, q) in print.0.iter().zip(&page.0) {
                    let expect = [
                        print_origin[0] + scale * (q[0] - screen_origin[0]),
                        print_origin[1] - scale * (q[1] - screen_origin[1]),
                    ];
                    assert!(
                        (p[0] - expect[0]).abs() < 0.01 && (p[1] - expect[1]).abs() < 0.01,
                        "scale {scale}: {p:?} is not {expect:?}"
                    );
                }
            }
        }
    }

    /// A reflected ceiling plan of a low block and a block above the cut: the block above shows, and
    /// the block below does not. Written, not run.
    #[test]
    fn a_ceiling_plan_shows_what_lies_above_the_cut_and_not_what_lies_below() {
        let mut doc = Document::default();
        let low = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 500.0]).unwrap());
        let high = doc.add_body(Body::cuboid([0.0, 0.0, 3000.0], [1000.0, 1000.0, 200.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, CEILING_PROJECTION, Some(0.02), "Wireframe");
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [-100.0, -100.0, 1000.0],
                    [1100.0, -100.0, 1000.0],
                    [1100.0, 1100.0, 1000.0],
                    [-100.0, 1100.0, 1000.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
        let ids = line_sources(&printed(&doc, sheet));
        assert!(ids.contains(&high), "the block above the cut shows");
        assert!(!ids.contains(&low), "the block below the cut does not");
    }

    /// The ceiling detail's level plane at 1000 mm, over the block's footprint.
    fn ceiling_plane(doc: &mut Document, frame: u64) {
        let plane = doc.add(
            Curve::polyline(
                vec![
                    [-100.0, -100.0, 1000.0],
                    [1100.0, -100.0, 1000.0],
                    [1100.0, 1100.0, 1000.0],
                    [-100.0, 1100.0, 1000.0],
                ],
                true,
            )
            .unwrap(),
        );
        doc.add_clipping_plane(ClippingPlane {
            frame: plane,
            flipped: false,
            views: vec![ClipView::Detail(frame)],
            section: SectionFill::Solid([0.0; 3]),
            hatch: None,
        });
    }

    /// Two storeys: the upper floor's walls, starting at the first floor's level, do not show on the ceiling
    /// of the ground floor, since the ceiling is that level. Written, not run.
    #[test]
    fn a_ceiling_plan_stops_at_the_next_level_so_the_upper_floor_does_not_show() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).unwrap();
        doc.add_level("First floor", 3000.0).unwrap();
        let ground = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 2700.0]).unwrap());
        let upper = doc.add_body(Body::cuboid([0.0, 0.0, 3000.0], [1000.0, 1000.0, 2700.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, CEILING_PROJECTION, Some(0.02), "Wireframe");
        ceiling_plane(&mut doc, frame);
        let ids = line_sources(&printed(&doc, sheet));
        assert!(ids.contains(&ground), "the ground floor's walls show");
        assert!(!ids.contains(&upper), "the upper floor's walls do not");
    }

    /// A room with no slab above: its ceiling is the next level, so what starts below it shows and what
    /// starts at or above it does not. Written, not run.
    #[test]
    fn a_room_with_no_slab_above_has_its_next_level_as_the_ceiling() {
        let mut doc = Document::default();
        doc.add_level("Ground floor", 0.0).unwrap();
        doc.add_level("First floor", 3000.0).unwrap();
        let below = doc.add_body(Body::cuboid([0.0; 3], [1000.0, 1000.0, 2900.0]).unwrap());
        let at_next = doc.add_body(Body::cuboid([0.0, 0.0, 3000.0], [1000.0, 1000.0, 200.0]).unwrap());
        let (sheet, frame) = sheet_with_detail(&mut doc, CEILING_PROJECTION, Some(0.02), "Wireframe");
        ceiling_plane(&mut doc, frame);
        let ids = line_sources(&printed(&doc, sheet));
        assert!(ids.contains(&below), "what starts below the next level shows");
        assert!(!ids.contains(&at_next), "what starts at the next level does not");
    }
}

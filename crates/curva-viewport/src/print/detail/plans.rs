//! A plan detail's own marks (#987): the plan's objects, cut by the planes that cut the detail and
//! kept from one frame to the next, and the page a plan viewport draws. Split out of `detail.rs`;
//! the behaviour is unchanged.

use super::*;
use curva_document::style::CutFill;

use crate::shadow::{solid_shadow_rings, sun_travel};

/// The crisp shadows a plan keeps from one build to the next, one per object (spec §11). An object's
/// shadow is made again only when its mesh, the floor, the cut, the sun, the colour or the scale
/// changes. Kept apart from the placed plans, so those keep their own type.
#[derive(Default)]
pub struct ShadowKeeper {
    kept: std::collections::HashMap<u64, (u64, Mark)>,
}

/// What the shadows are cast with: the style's shadows and sun, the floor and cut heights, the colour
/// mode, and paper per model unit (`scale`, which the projection uses).
pub struct ShadowLook<'a> {
    pub shadows: &'a curva_document::style::Shadows,
    pub sun: &'a curva_document::style::Sun,
    pub floor: f64,
    pub cut: f64,
    pub colour_mode: PrintColour,
    pub scale: f64,
}

/// The crisp shadows of a plan's solids (spec §11): each solid's triangles below the cut are cast along
/// the sun onto the floor, as one non-zero fill per solid. The marks come first, so the lines lie over
/// them. Empty, and the keeper untouched, when the look does not show shadows.
#[must_use]
pub fn plan_shadows(
    keeper: &mut ShadowKeeper,
    state: &State,
    hidden_layers: &[u64],
    look: &ShadowLook<'_>,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
) -> Vec<Mark> {
    if !look.shadows.shown {
        return Vec::new();
    }
    let mut marks = Vec::new();
    let mut live = std::collections::HashSet::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if prints(state, object, hidden_layers).is_none() {
            continue;
        }
        live.insert(object.id);
        marks.extend(object_shadow(keeper, object, look, project));
    }
    keeper.kept.retain(|id, _| live.contains(id));
    marks
}

/// One object's shadow: the kept one when its signature still matches, otherwise made afresh and kept.
fn object_shadow(
    keeper: &mut ShadowKeeper,
    object: &Object,
    look: &ShadowLook<'_>,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
) -> Option<Mark> {
    let Shape::Body(body) = &object.shape else {
        return None;
    };
    let mesh = body.mesh().ok()?;
    let tris: Vec<[Point; 3]> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|i| mesh.positions[i as usize]))
        .collect();
    let signature = look_signature(&tris, look);
    if let Some((_, mark)) = keeper
        .kept
        .get(&object.id)
        .filter(|(kept, _)| *kept == signature)
    {
        return Some(mark.clone());
    }
    let mark = make_shadow(object, &tris, look, project);
    match &mark {
        Some(made) => {
            keeper.kept.insert(object.id, (signature, made.clone()));
        }
        None => {
            keeper.kept.remove(&object.id);
        }
    }
    mark
}

/// The shadow fill of one solid, from its triangles, or `None` when nothing is cast.
fn make_shadow(
    object: &Object,
    tris: &[[Point; 3]],
    look: &ShadowLook<'_>,
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
) -> Option<Mark> {
    let travel = sun_travel(f64::from(look.sun.compass), f64::from(look.sun.height));
    let contours: Vec<Vec<[f64; 2]>> = solid_shadow_rings(tris, travel, look.floor, look.cut)
        .into_iter()
        .filter_map(|ring| {
            ring.iter()
                .map(|p| project([p[0], p[1], look.floor]))
                .collect::<Option<Vec<[f64; 2]>>>()
        })
        .collect();
    if contours.is_empty() {
        return None;
    }
    Some(Mark::Fill {
        contours,
        colour: look.colour_mode.ink(shadow_ink(
            look.shadows.colour.to_f32(),
            look.shadows.strength,
        )),
        source: Some(object.id),
        rule: curva_document::drawing::FillRule::NonZero,
    })
}

/// A hash of everything a shadow depends on: the solid's corners, the floor, the cut, the sun, the
/// colour and the scale. Equal signatures give the same shadow.
fn look_signature(tris: &[[Point; 3]], look: &ShadowLook<'_>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for corner in tris.iter().flatten() {
        for value in corner {
            value.to_bits().hash(&mut hasher);
        }
    }
    for value in [look.floor, look.cut, look.scale] {
        value.to_bits().hash(&mut hasher);
    }
    for value in [look.sun.compass, look.sun.height] {
        value.to_bits().hash(&mut hasher);
    }
    look.shadows.colour.0.hash(&mut hasher);
    look.shadows.strength.to_bits().hash(&mut hasher);
    std::mem::discriminant(&look.colour_mode).hash(&mut hasher);
    hasher.finish()
}

/// The shadow's ink for a strength: the colour at full strength, white at none, lightened between. Paper
/// fills have no transparency, so strength is shown by lightening the colour toward white.
fn shadow_ink(colour: [f32; 3], strength: f32) -> [f32; 3] {
    let strength = strength.clamp(0.0, 1.0);
    colour.map(|channel| channel * strength + (1.0 - strength))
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
    /// The height the plan is cut at, in model units.
    cut: f64,
    placing: &'a Placing<'a>,
    denominator: f64,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
}

/// The cut lines' width and colour from a view's style, for a plan on screen (live-plans spec §1), so
/// the screen and the PDF can take them from the same style. `None` keeps the paper weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutStyle {
    /// The cut lines' width, in millimetres on the page.
    pub width: f64,
    /// The cut lines' colour, as the screen draws it.
    pub colour: [f32; 3],
    /// The view's beyond settings, which the lines below the cut follow; `None` on a sheet with no view.
    pub beyond: Option<curva_document::style::Beyond>,
    /// How the view fills cut solids (`Hatch` keeps each material's hatch, `Empty` only the outline).
    pub fill: CutFill,
    /// The colour a solid fill takes where the material gives none, as the screen draws it.
    pub fill_colour: [f32; 3],
    /// Whether the view's where-objects-meet switch is on: joints then match by look, not material.
    pub joints_by_look: bool,
    /// Whether a plan shows a north arrow on the page (the view's drawings setting).
    pub north_arrow: bool,
}

/// The joint rule of a page's cut style. `None` (a sheet with no view) keeps the default, as before.
fn joint_rule(cut: Option<CutStyle>) -> plan::JointRule {
    cut.map_or_else(plan::JointRule::default, |cut| plan::JointRule {
        by_look: cut.joints_by_look,
        fill: cut.fill,
        fill_colour: cut.fill_colour,
    })
}

/// How a view fills the regions of a cut: its own fill, and the object's colour for `ObjectColour`.
/// `Empty` drops every region's hatch, so only the outline is drawn, whatever the material says. A
/// solid or object-colour fill covers the regions whose material gives no hatch. A material's hatch is
/// kept otherwise.
fn styled_regions(
    regions: &[curva_document::plan::PlanHatch],
    cut: CutStyle,
    object_colour: [f32; 3],
) -> Vec<curva_document::plan::PlanHatch> {
    regions
        .iter()
        .cloned()
        .map(|mut region| {
            region.hatch.spec = match (cut.fill, region.hatch.spec.take()) {
                (CutFill::Empty, _) => None,
                (_, Some(spec)) => Some(spec),
                (CutFill::Solid, None) => Some(solid_spec(cut.fill_colour)),
                (CutFill::ObjectColour, None) => Some(solid_spec(object_colour)),
                (_, None) => None,
            };
            region
        })
        .collect()
}

/// A solid fill of `colour`, written as OPO's `#rrggbb` string that the hatch reads.
fn solid_spec(colour: [f32; 3]) -> curva_document::plan::HatchSpec {
    let [red, green, blue] = colour.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
    curva_document::plan::HatchSpec::Solid {
        colour: format!("#{red:02x}{green:02x}{blue:02x}"),
    }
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
            beyond: Some(style.drawings.beyond),
            fill: style.drawings.cut.fill,
            fill_colour: style.drawings.cut.fill_colour.to_f32(),
            joints_by_look: style.outlines.where_objects_meet,
            north_arrow: style.drawings.north_arrow,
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
    rule: plan::JointRule,
) -> Vec<Option<plan::Placed>> {
    if KEPT_PLANS {
        // A keeper for this sheet alone: it gives what the full run gives, and is the path a
        // print keeps between sheets once the store has been used for a while.
        placed_plans_kept(&mut plan_keeper(state), state, objects, cut, in_frame, rule)
    } else {
        let shown_level = plan::shown_level(&state.levels, cut);
        plan::placed_sheet_with(state, shown_level, objects, in_frame, rule)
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
    rule: plan::JointRule,
) -> Vec<Option<plan::Placed>> {
    let shown_level = plan::shown_level(&state.levels, cut);
    plan::placed_sheet_kept_with(
        keeper,
        Viewpoint::plan_on(cut, shown_level),
        state,
        objects,
        in_frame,
        rule,
    )
}

/// The lines of the parts wholly below the cut: the beyond lines (VisualARQ's Beyond). In a view they
/// follow the style's `Beyond`: hidden when it is off, else its width, colour, and depth counted down
/// from the cut (a part lower than that is left out). On a sheet with no view they keep the old thinner
/// weight.
fn below_marks(
    look: &PlanLook<'_>,
    object: &Object,
    plan: &plan::Placed,
    style: &Style,
    marks: &mut Vec<Mark>,
) {
    let (thin, depth) = match look.cut_style.and_then(|cut| cut.beyond) {
        None => (
            Style {
                colour: style.colour,
                width: style.width * BELOW_WIDTH,
                dashes: style.dashes.clone(),
            },
            f64::INFINITY,
        ),
        Some(beyond) if !beyond.shown => return,
        Some(beyond) => (
            Style {
                colour: beyond.colour.to_f32(),
                width: f64::from(beyond.width),
                dashes: style.dashes.clone(),
            },
            f64::from(beyond.depth) * metre_in_model_units(look.state),
        ),
    };
    let lowest = look.cut - depth;
    for line in &plan.below {
        for piece in clipped_curve(line, look.cuts, None) {
            if !piece
                .sample()
                .is_ok_and(|points| points.iter().all(|p| p[2] >= lowest))
            {
                continue;
            }
            for points in shape_lines(&Shape::Curve(piece)) {
                push_lines(look.placing.line(&points), object.id, &thin, marks);
            }
        }
    }
}

/// Whether an opening (an OPO object in a wall, so hosted) lies wholly above the plan's cut height: its
/// lowest point is above it. Such an opening is drawn dashed over the wall, which stays whole.
fn above_the_cut(state: &State, object: &Object, cut: f64) -> bool {
    let hosted = matches!(&object.shape, Shape::Opo(opo) if opo.host.is_some());
    let Some(instance) = object.shape.as_instance().filter(|_| hosted) else {
        return false;
    };
    let low = state
        .instance_shapes(&instance)
        .iter()
        .filter_map(|(shape, _)| shape.bounds())
        .map(|(low, _)| low[2])
        .fold(f64::INFINITY, f64::min);
    low.is_finite() && low > cut
}

/// The cut planes without the level planes: what clips an opening above the cut, which the level plane
/// would otherwise take away.
fn without_level_planes(cuts: &[PlaneCut]) -> Vec<PlaneCut> {
    cuts.iter()
        .filter(|cut| cut.keep[0].abs() >= 1e-9 || cut.keep[1].abs() >= 1e-9)
        .cloned()
        .collect()
}

/// The style of each placed line of a plan: the colour and dashes of `template`, in the weight the
/// line's role and category give it.
fn layer_styles(lines: &[plan::PlanLine], template: &Style, dashes: &[f64]) -> Vec<Style> {
    lines
        .iter()
        .map(|line| Style {
            colour: template.colour,
            width: super::paper_weights::line_weight(line.role, &line.category),
            // A line over the cut is dashed whatever the plan's own dashes are.
            dashes: if line.role == curva_document::plan::PlanRole::Above {
                curva_document::Linetype::Hidden.pattern().to_vec()
            } else {
                dashes.to_vec()
            },
        })
        .collect()
}

/// The marks of one object's placed plan, each with the object as its source.
fn plan_marks_of(
    look: &PlanLook<'_>,
    object: &Object,
    style: &Style,
    plan: &plan::Placed,
    marks: &mut Vec<Mark>,
) {
    let owned;
    let regions = match look.cut_style {
        Some(cut) if cut.fill != CutFill::Hatch => {
            owned = styled_regions(&plan.regions, cut, style.colour);
            &owned
        }
        _ => &plan.regions,
    };
    plan::region_marks(
        regions,
        look.placing,
        look.denominator,
        look.colour_mode,
        style,
        object.id,
        marks,
    );
    // An opening above the cut is drawn dashed, and clipped only by the planes that are not the
    // level plane, so it shows over the wall, which the cut leaves whole there.
    let above = above_the_cut(look.state, object, look.cut);
    let (cuts, dashes) = if above {
        let hidden = curva_document::Linetype::Hidden.pattern().to_vec();
        (without_level_planes(look.cuts), hidden)
    } else {
        (look.cuts.to_vec(), style.dashes.clone())
    };
    // Each layer line in the weight its role and category give it, and cut outlines in the cut weight.
    let layer_looks = layer_styles(&plan.lines, style, &dashes);
    // A cut outline keeps the width the print settings give it; otherwise its category gives it.
    let cut_looks: Vec<Style> = plan
        .cut_outlines
        .iter()
        .map(|line| match look.cut_style {
            Some(cut) => Style {
                colour: cut.colour,
                width: cut.width,
                dashes: dashes.clone(),
            },
            None => Style {
                colour: style.colour,
                width: super::paper_weights::cut_weight(&line.category),
                dashes: dashes.clone(),
            },
        })
        .collect();
    let curves = plan
        .lines
        .iter()
        .map(|line| &line.curve)
        .zip(&layer_looks)
        .chain(
            plan.cut_outlines
                .iter()
                .map(|line| &line.curve)
                .zip(&cut_looks),
        );
    for (line, line_look) in curves {
        for piece in clipped_curve(line, &cuts, None) {
            // A curve a cut has trimmed is sampled, as it was before; only a whole one keeps its arc.
            let whole = piece == *line;
            for points in shape_lines(&Shape::Curve(piece.clone())) {
                let arc = whole
                    .then(|| look.placing.arc_of(Some(&piece), &points))
                    .flatten();
                let runs = look.placing.line(&points);
                push_lines_arc(runs, object.id, line_look, arc, marks);
            }
        }
    }
    below_marks(look, object, plan, style, marks);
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
    let placed = placed_plans_kept(
        keeper,
        state,
        &objects,
        cut,
        &in_frame,
        joint_rule(cut_style),
    );
    let live: std::collections::HashSet<u64> =
        state.objects.iter().map(|object| object.id).collect();
    keeper.keep_only(&|id| live.contains(&id));
    let north_arrow = cut_style.as_ref().is_some_and(|style| style.north_arrow);
    let look = PlanLook {
        state,
        cuts,
        cut,
        placing: &placing,
        denominator,
        colour_mode,
        cut_style,
    };
    let mut marks = Vec::new();
    for ((object, layer), plan) in shown.into_iter().zip(placed) {
        let Some(plan) = plan else {
            continue;
        };
        let style = style_of(state, object, layer, colour_mode);
        plan_marks_of(&look, object, &style, &plan, &mut marks);
    }
    if north_arrow {
        let arrow = super::north_arrow::marks(&marks, colour_mode.ink([0.0; 3]));
        marks.extend(arrow);
    }
    marks
}

/// The plan's own marks on a plan detail (#987), for the objects it shows: each region in its
/// material, then the lines the plan adds (a swing, a jamb, the outline of each region), cut by the
/// planes. They print as the plan draws them, so no solid hides them. A detail's scale is paper per
/// model, so the sheet's denominator is its reciprocal.
pub(super) fn plan_marks(
    state: &State,
    scope: &Scope<'_>,
    cuts: &[PlaneCut],
    placing: &Placing<'_>,
    colour_mode: PrintColour,
    cut_style: Option<CutStyle>,
    marks: &mut Vec<Mark>,
) -> Vec<String> {
    let denominator = scope
        .scale
        .map_or(MODEL_VIEW_DENOMINATOR, |scale| 1.0 / scale);
    // The annotation that belongs to another view is not printed (§2.2a), as the sections print it.
    let view = scope.view;
    // The objects this detail draws: a joint is left out only between objects it shows, so a hidden
    // or off-layer neighbour cannot remove a line.
    let shown: Vec<_> = state
        .objects
        .iter()
        .filter(|o| o.space.is_none() && state.annotation_shows(o.id, view))
        .filter_map(|entry| {
            let object: &Object = entry;
            prints(state, object, scope.hidden_layers).map(|layer| (object, layer))
        })
        .collect();
    let objects: Vec<&Object> = shown.iter().map(|(object, _)| *object).collect();
    // Only what the frame shows counts: an object whose outline lies wholly outside it cannot
    // remove a line from its neighbour.
    let in_frame = |points: &[Point]| inside_frame(points, placing);
    let placed = placed_plans(
        state,
        &objects,
        plan_cut(cuts),
        &in_frame,
        joint_rule(cut_style),
    );
    let look = PlanLook {
        state,
        cuts,
        cut: plan_cut(cuts),
        placing,
        denominator,
        colour_mode,
        cut_style,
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

#[cfg(test)]
mod beyond_tests {
    use super::*;
    use curva_document::Document;
    use curva_document::style::{Beyond, ViewStyle};
    use curva_kernel::Body;

    fn beyond(shown: bool, depth: f32) -> Beyond {
        let mut beyond = ViewStyle::built_in("Wireframe").unwrap().drawings.beyond;
        beyond.shown = shown;
        beyond.depth = depth;
        beyond
    }

    /// The marks of a plan whose cut lies 1500 units above a box that tops out at 1000: the whole box is
    /// below the cut, so its lines are the beyond lines, drawn with `beyond`.
    fn marks_with(beyond: Beyond) -> usize {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [1000.0; 3]).unwrap());
        let state = doc.state();
        let mut keeper = plan_keeper(state);
        let project = |p: Point| Some([p[0], p[1]]);
        let mut cut_style = CutStyle::of_view(&ViewStyle::built_in("Wireframe").unwrap());
        cut_style.beyond = Some(beyond);
        plan_page(
            &mut keeper,
            state,
            1500.0,
            &[],
            &project,
            None,
            crate::page_hatch::MODEL_VIEW_DENOMINATOR,
            PrintColour::Display,
            Some(cut_style),
        )
        .len()
    }

    /// With the style's beyond off, the lines below the cut are left out.
    #[test]
    fn beyond_off_hides_the_lines_below_the_cut() {
        assert!(marks_with(beyond(false, 10.0)) < marks_with(beyond(true, 10.0)));
    }

    /// A part lower than the beyond depth is left out: a shallow depth keeps fewer lines than a deep one.
    #[test]
    fn beyond_depth_leaves_out_parts_lower_than_it() {
        assert!(marks_with(beyond(true, 0.01)) < marks_with(beyond(true, 1.0)));
    }
}

#[cfg(test)]
mod shadow_tests {
    use super::*;
    use curva_document::Document;
    use curva_document::style::{ShadowEdge, Shadows, Sun};
    use curva_kernel::Body;

    fn shadows(shown: bool) -> Shadows {
        Shadows {
            shown,
            edge: ShadowEdge::Crisp,
            colour: curva_document::style::Colour([128, 128, 128]),
            strength: 0.5,
            softness: 0.0,
            ground_only: false,
        }
    }

    fn look<'a>(shadows: &'a Shadows, sun: &'a Sun) -> ShadowLook<'a> {
        ShadowLook {
            shadows,
            sun,
            floor: 0.0,
            cut: 2000.0,
            colour_mode: PrintColour::Display,
            scale: 1.0,
        }
    }

    /// A box under an overhead sun casts one shadow, a non-zero fill of its footprint, when the style
    /// shows shadows; with them off it casts none.
    #[test]
    fn a_box_casts_one_non_zero_shadow_when_shadows_show() {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([0.0; 3], [1000.0; 3]).unwrap());
        let sun = Sun {
            compass: 0.0,
            height: 90.0,
        };
        let project = |p: Point| Some([p[0], p[1]]);
        let (on, off) = (shadows(true), shadows(false));
        let mut keeper = ShadowKeeper::default();
        let shown = plan_shadows(&mut keeper, doc.state(), &[], &look(&on, &sun), &project);
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert!(matches!(
            shown[0],
            Mark::Fill {
                source: Some(s),
                rule: curva_document::drawing::FillRule::NonZero,
                ..
            } if s == block
        ));
        assert!(
            plan_shadows(&mut keeper, doc.state(), &[], &look(&off, &sun), &project).is_empty()
        );
    }

    /// The keeper gives an object's shadow again while its signature holds, and makes a new one when the
    /// sun moves.
    #[test]
    fn a_kept_shadow_is_given_again_until_the_sun_moves() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0; 3], [1000.0; 3]).unwrap());
        let on = shadows(true);
        let overhead = Sun {
            compass: 0.0,
            height: 90.0,
        };
        let project = |p: Point| Some([p[0], p[1]]);
        let mut keeper = ShadowKeeper::default();
        let first = plan_shadows(
            &mut keeper,
            doc.state(),
            &[],
            &look(&on, &overhead),
            &project,
        );
        let again = plan_shadows(
            &mut keeper,
            doc.state(),
            &[],
            &look(&on, &overhead),
            &project,
        );
        assert_eq!(first, again);
        let low = Sun {
            compass: 0.0,
            height: 45.0,
        };
        let moved = plan_shadows(&mut keeper, doc.state(), &[], &look(&on, &low), &project);
        assert_ne!(first, moved, "a moved sun makes a new shadow");
    }
}

#[cfg(test)]
mod opening_tests {
    use super::*;
    use curva_document::Document;
    use curva_document::clipping::SectionFill;
    use curva_kernel::Body;

    fn plane(keep: Point) -> PlaneCut {
        PlaneCut {
            frame: 0,
            origin: [0.0; 3],
            keep,
            section: SectionFill::None,
        }
    }

    /// The level plane (keeping what lies below a horizontal cut) is left out; a vertical plane stays.
    #[test]
    fn without_level_planes_keeps_only_the_vertical_planes() {
        let cuts = [plane([0.0, 0.0, 1.0]), plane([1.0, 0.0, 0.0])];
        let kept = without_level_planes(&cuts);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].keep, [1.0, 0.0, 0.0]);
    }

    /// A plain solid above the cut is not an opening, so it is not drawn dashed.
    #[test]
    fn a_plain_solid_above_the_cut_is_not_an_opening() {
        let mut doc = Document::default();
        doc.add_body(Body::cuboid([0.0, 0.0, 600.0], [1000.0; 3]).unwrap());
        let state = doc.state();
        assert!(!above_the_cut(state, &state.objects[0], 500.0));
    }
}

#[cfg(test)]
mod shadow_strength_tests {
    use super::shadow_ink;

    /// Full strength keeps the shadow's colour; none makes it white; between lightens it evenly.
    #[test]
    fn strength_lightens_the_shadow_toward_white() {
        let ink = [0.2, 0.4, 0.6];
        assert_eq!(shadow_ink(ink, 1.0), ink);
        assert_eq!(shadow_ink(ink, 0.0), [1.0; 3]);
        let half = shadow_ink(ink, 0.5);
        assert!((half[0] - 0.6).abs() < 1e-6 && (half[2] - 0.8).abs() < 1e-6);
    }

    /// A strength outside 0 to 1 is held to that range.
    #[test]
    fn strength_is_held_to_its_range() {
        assert_eq!(shadow_ink([0.0; 3], 2.0), [0.0; 3]);
        assert_eq!(shadow_ink([0.0; 3], -1.0), [1.0; 3]);
    }
}

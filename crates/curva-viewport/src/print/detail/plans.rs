//! A plan detail's own marks (#987): the plan's objects, cut by the planes that cut the detail and
//! kept from one frame to the next, and the page a plan viewport draws. Split out of `detail.rs`;
//! the behaviour is unchanged.

use super::*;
use crate::shadow::{solid_shadow_rings, sun_travel};

/// The crisp shadows of a plan's solids (spec `live-plans.md` §11): each solid's triangles are cast
/// along the sun onto the floor at `floor`, as one non-zero fill per solid, so overlaps fill once. The
/// marks come first, so the lines lie over them. Empty when the style's shadows do not show.
#[must_use]
pub fn plan_shadows(
    state: &State,
    hidden_layers: &[u64],
    shadows: &curva_document::style::Shadows,
    sun: &curva_document::style::Sun,
    [floor, cut]: [f64; 2],
    project: &dyn Fn(Point) -> Option<[f64; 2]>,
    colour_mode: PrintColour,
) -> Vec<Mark> {
    if !shadows.shown {
        return Vec::new();
    }
    let travel = sun_travel(f64::from(sun.compass), f64::from(sun.height));
    let mut marks = Vec::new();
    for object in state.objects.iter().filter(|o| o.space.is_none()) {
        if prints(state, object, hidden_layers).is_none() {
            continue;
        }
        let Shape::Body(body) = &object.shape else {
            continue;
        };
        let Ok(mesh) = body.mesh() else {
            continue;
        };
        let tris: Vec<[Point; 3]> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| mesh.positions[i as usize]))
            .collect();
        let contours: Vec<Vec<[f64; 2]>> = solid_shadow_rings(&tris, travel, floor, cut)
            .into_iter()
            .filter_map(|ring| {
                ring.iter()
                    .map(|p| project([p[0], p[1], floor]))
                    .collect::<Option<Vec<[f64; 2]>>>()
            })
            .collect();
        if contours.is_empty() {
            continue;
        }
        marks.push(Mark::Fill {
            contours,
            colour: colour_mode.ink(shadows.colour.to_f32()),
            source: Some(object.id),
            rule: curva_document::drawing::FillRule::NonZero,
        });
    }
    marks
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
}

/// The cut lines' width and colour from a view's style, for a plan on screen (live-plans spec §1), so
/// the screen and the PDF can take them from the same style. `None` keeps the paper weights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutStyle {
    /// The cut lines' width, in millimetres on the page.
    pub width: f64,
    /// The cut lines' colour, as the screen draws it.
    pub colour: [f32; 3],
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
    // Layer lines and cut outlines, each in its Paper weight.
    let layer_look = Style {
        colour: style.colour,
        width: super::paper_weights::LAYER_MM,
        dashes: style.dashes.clone(),
    };
    let cut_look = match look.cut_style {
        Some(cut) => Style {
            colour: cut.colour,
            width: cut.width,
            dashes: style.dashes.clone(),
        },
        None => Style {
            colour: style.colour,
            width: super::paper_weights::CUT_OUTLINE_MM,
            dashes: style.dashes.clone(),
        },
    };
    for (curves, line_look) in [(&plan.lines, &layer_look), (&plan.cut_outlines, &cut_look)] {
        for line in curves {
            for piece in clipped_curve(line, look.cuts, None) {
                for points in shape_lines(&Shape::Curve(piece)) {
                    push_lines(look.placing.line(&points), object.id, line_look, marks);
                }
            }
        }
    }
    // Parts wholly below the cut height print thinner than the cut (#987 plan, Below).
    let thin = Style {
        colour: style.colour,
        width: style.width * BELOW_WIDTH,
        dashes: style.dashes.clone(),
    };
    for line in &plan.below {
        for piece in clipped_curve(line, look.cuts, None) {
            for points in shape_lines(&Shape::Curve(piece)) {
                push_lines(look.placing.line(&points), object.id, &thin, marks);
            }
        }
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
    let placed = placed_plans(state, &objects, plan_cut(cuts), &in_frame);
    let look = PlanLook {
        state,
        cuts,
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
        let shown = plan_shadows(
            doc.state(),
            &[],
            &shadows(true),
            &sun,
            [0.0, 2000.0],
            &project,
            PrintColour::Display,
        );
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
            plan_shadows(
                doc.state(),
                &[],
                &shadows(false),
                &sun,
                [0.0, 2000.0],
                &project,
                PrintColour::Display,
            )
            .is_empty()
        );
    }
}

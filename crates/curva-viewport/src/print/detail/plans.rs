//! A plan detail's own marks (#987): the plan's objects, cut by the planes that cut the detail and
//! kept from one frame to the next, and the page a plan viewport draws. Split out of `detail.rs`;
//! the behaviour is unchanged.

use super::*;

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
    /// How the view fills cut solids. `Empty` leaves a region with its outline only, whatever its material.
    pub fill: curva_document::style::CutFill,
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

/// The marks of one object's placed plan, each with the object as its source.
fn plan_marks_of(
    look: &PlanLook<'_>,
    object: &Object,
    style: &Style,
    plan: &plan::Placed,
    marks: &mut Vec<Mark>,
) {
    // The view's Empty fill wins over a material's hatch, as someone chose it: the regions keep their
    // outlines only. Other fills take the material's hatch, as before.
    let outline_only = look
        .cut_style
        .is_some_and(|cut| cut.fill == curva_document::style::CutFill::Empty);
    let outlines: Vec<_> = if outline_only {
        plan.regions
            .iter()
            .cloned()
            .map(|mut region| {
                region.hatch.spec = None;
                region
            })
            .collect()
    } else {
        Vec::new()
    };
    let regions = if outline_only {
        &outlines
    } else {
        &plan.regions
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
    let placed = placed_plans_kept(keeper, state, &objects, cut, &in_frame);
    let live: std::collections::HashSet<u64> =
        state.objects.iter().map(|object| object.id).collect();
    keeper.keep_only(&|id| live.contains(&id));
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

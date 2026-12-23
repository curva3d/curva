use super::super::{LayoutDrawing, layout_drawing, layout_page};
use super::*;
use curva_document::Document;
use curva_document::blocks::moved_by;
use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
use curva_document::drawing::Page;
use curva_document::fields::FieldContext;
use curva_document::layouts::Detail;
use curva_document::opo::{OpoObject, Rebuilt};
use curva_document::plan::{HatchDef, PlanCurve, PlanPart, PlanRole};
use curva_kernel::Body;

/// A sheet with one detail framed at 50 to 150 mm, showing the model from above at 1 to 100 drawn
/// as `display`. Returns the sheet and the detail's frame.
fn sheet_with_detail_as(doc: &mut Document, display: &str) -> (u64, u64) {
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
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 4000.0,
            scale: Some(0.01),
            display: display.to_owned(),
            locked: false,
            overhead: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    doc.set_space(None);
    (sheet, frame)
}

/// A wireframe detail, as [`sheet_with_detail_as`].
fn sheet_with_detail(doc: &mut Document) -> (u64, u64) {
    sheet_with_detail_as(doc, "Wireframe")
}

/// A level plane at `height` that cuts the detail with frame `frame`, so the detail is a plan.
fn level_plane(doc: &mut Document, frame: u64, height: f64) {
    let plane = doc.add(
        Curve::polyline(
            vec![
                [-100.0, -100.0, height],
                [1100.0, -100.0, height],
                [1100.0, 1100.0, height],
                [-100.0, 1100.0, height],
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
    // A plan keeps what stands below its plane: the solids and lines it draws lie there.
    if doc.plane_cut_of(plane).is_some_and(|cut| cut.keep[2] > 0.0) {
        doc.change_clipping_plane(plane, |clip| clip.flipped = true);
    }
}

fn printed(doc: &Document, sheet: u64) -> Vec<Mark> {
    let page: Page =
        layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    page.marks
}

fn lines_from(marks: &[Mark], object: u64) -> usize {
    marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Line { source: Some(s), .. } if *s == object))
        .count()
}

/// The x of every point of the lines `object` prints on the sheet.
fn line_xs(marks: &[Mark], object: u64) -> Vec<f64> {
    marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                points,
                source: Some(s),
                ..
            } if *s == object => Some(points.iter().map(|p| p[0]).collect::<Vec<f64>>()),
            _ => None,
        })
        .flatten()
        .collect()
}

fn fill_colours_from(marks: &[Mark], object: u64) -> Vec<[f32; 3]> {
    marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Fill {
                colour,
                source: Some(s),
                ..
            } if *s == object => Some(*colour),
            _ => None,
        })
        .collect()
}

fn square(side: f64) -> Curve {
    Curve::polyline(
        vec![
            [0.0, 0.0, 0.0],
            [side, 0.0, 0.0],
            [side, side, 0.0],
            [0.0, side, 0.0],
        ],
        true,
    )
    .unwrap()
}

fn plan_curve(curve: Curve, role: PlanRole) -> PlanCurve {
    PlanCurve {
        curve,
        role,
        category: "symbol".to_owned(),
        level: Level::Medium,
        hatch: None,
    }
}

fn part(name: &str, category: &str, shape: usize) -> PlanPart {
    PlanPart {
        name: name.to_owned(),
        category: category.to_owned(),
        level: Level::Medium,
        shape,
    }
}

/// The built copy of each object, the same shapes and plan for every one of them.
fn rebuilt(objects: &[u64], shapes: Vec<Shape>, plan: PlanData) -> Vec<Rebuilt> {
    objects
        .iter()
        .map(|&object| Rebuilt {
            object,
            key: "test door".to_owned(),
            shapes: Some(shapes.clone()),
            plan: Some(plan.clone()),
            ..Rebuilt::default()
        })
        .collect()
}

/// The same built copies, placed 1 m along X as a host would place them.
fn moved_1m(mut built: Vec<Rebuilt>) -> Vec<Rebuilt> {
    for copy in &mut built {
        copy.placement = Some(moved_by([1000.0, 0.0, 0.0]));
    }
    built
}

/// The medium-detail solid plan of object `object` in `doc`.
fn solid_plan_of(doc: &Document, object: u64) -> Option<SolidPlan> {
    let state = doc.state();
    let entry = state.objects.iter().find(|o| o.id == object)?;
    solid_plan(state, entry)
}

// The categories of OPO proposal 0005, plan column at medium detail: one test each.

#[test]
fn structure_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("structure"), Shown::Show);
}

#[test]
fn insulation_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("insulation"), Shown::Show);
}

#[test]
fn finish_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("finish"), Shown::Show);
}

#[test]
fn membrane_is_hidden_in_a_medium_plan() {
    assert_eq!(medium_plan("membrane"), Shown::Hide);
}

#[test]
fn frame_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("frame"), Shown::Show);
}

#[test]
fn leaf_is_a_symbol_in_a_medium_plan() {
    assert_eq!(medium_plan("leaf"), Shown::Symbol);
}

#[test]
fn sash_is_a_symbol_in_a_medium_plan() {
    assert_eq!(medium_plan("sash"), Shown::Symbol);
}

#[test]
fn glass_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("glass"), Shown::Show);
}

#[test]
fn panel_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("panel"), Shown::Show);
}

#[test]
fn trim_is_hidden_in_a_medium_plan() {
    assert_eq!(medium_plan("trim"), Shown::Hide);
}

#[test]
fn sill_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("sill"), Shown::Show);
}

#[test]
fn lintel_is_hidden_in_a_medium_plan() {
    assert_eq!(medium_plan("lintel"), Shown::Hide);
}

#[test]
fn hardware_is_hidden_in_a_medium_plan() {
    assert_eq!(medium_plan("hardware"), Shown::Hide);
}

#[test]
fn tread_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("tread"), Shown::Show);
}

#[test]
fn railing_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("railing"), Shown::Show);
}

#[test]
fn other_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("other"), Shown::Show);
}

#[test]
fn a_category_the_table_does_not_name_is_shown_in_a_medium_plan() {
    assert_eq!(medium_plan("something new"), Shown::Show);
}

// Which solids a medium plan draws, hides and leaves out.

/// A door's copy with a leaf, hardware, a wall core, a stop and a frame no part names; its jamb is
/// a plan line, so the copy's overlay is there to draw the leaf in its place.
fn door_with_parts(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let solids = [
        Body::cuboid([0.0; 3], [10.0; 3]).unwrap(),
        Body::cuboid([20.0, 0.0, 0.0], [10.0; 3]).unwrap(),
        Body::cuboid([40.0, 0.0, 0.0], [10.0; 3]).unwrap(),
        Body::cuboid([60.0, 0.0, 0.0], [10.0; 3]).unwrap(),
        Body::cuboid([80.0, 0.0, 0.0], [10.0; 3]).unwrap(),
    ];
    let jamb = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![plan_curve(jamb, PlanRole::Cut)],
        parts: vec![
            part("Leaf", "leaf", 0),
            part("Hardware", "hardware", 1),
            part("Core", "structure", 2),
            part("Stop", "trim", 3),
        ],
        ..PlanData::default()
    };
    rebuilt(objects, solids.map(Shape::Body).to_vec(), plan)
}

#[test]
fn a_plan_leaves_out_what_its_table_hides_and_draws_the_rest() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(door_with_parts));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let solids = solid_plan_of(&doc, door).unwrap();
    assert_eq!(solids.drawn, [2]);
    // The frame (4) is in neither list: it hides, and its jambs are the plan's lines.
    assert_eq!(solids.left_out, [0, 1, 3]);
}

/// A copy whose only part is its leaf, with no plan line or region to draw in its place.
fn leaf_alone(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let leaf = Body::cuboid([0.0; 3], [10.0; 3]).unwrap();
    let plan = PlanData {
        parts: vec![part("Leaf", "leaf", 0)],
        ..PlanData::default()
    };
    rebuilt(objects, vec![Shape::Body(leaf)], plan)
}

#[test]
fn a_symbol_with_nothing_drawn_in_its_place_is_shown() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(leaf_alone));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let solids = solid_plan_of(&doc, door).unwrap();
    assert_eq!(solids.drawn, [0]);
    assert!(solids.left_out.is_empty());
}

/// A copy whose parts and lines are at high detail only, which is not built yet.
fn high_parts_only(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let leaf = Body::cuboid([0.0; 3], [10.0; 3]).unwrap();
    let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![PlanCurve {
            level: Level::High,
            ..plan_curve(swing, PlanRole::Swing)
        }],
        parts: vec![PlanPart {
            level: Level::High,
            ..part("Leaf", "leaf", 0)
        }],
        ..PlanData::default()
    };
    rebuilt(objects, vec![Shape::Body(leaf)], plan)
}

#[test]
fn a_copy_with_no_plan_at_medium_has_no_solid_plan() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(high_parts_only));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    assert_eq!(solid_plan_of(&doc, door), None);
}

// The door's and wall's marks on a plan.

/// A door whose swing and jamb are plan lines, which the copy's shapes carry too.
fn swing_and_jamb(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let jamb = Curve::line([-400.0, 0.0, 0.0], [-400.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![
            plan_curve(swing.clone(), PlanRole::Swing),
            plan_curve(jamb.clone(), PlanRole::Cut),
        ],
        ..PlanData::default()
    };
    rebuilt(objects, vec![Shape::Curve(swing), Shape::Curve(jamb)], plan)
}

/// A door whose swing is a plan curve only, placed 1 m along X.
fn placed_swing(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![plan_curve(swing, PlanRole::Swing)],
        ..PlanData::default()
    };
    moved_1m(rebuilt(objects, Vec::new(), plan))
}

/// A door whose open leaf is a region in a solid material, with no shapes of its own.
fn solid_leaf(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let region = PlanHatch {
        category: String::new(),
        loops: vec![square(1000.0)],
        layer: 0,
        level: Level::Medium,
        hatch: HatchDef {
            material: "leaf".to_owned(),
            spec: Some(HatchSpec::Solid {
                colour: "#ff0000".to_owned(),
            }),
        },
    };
    let plan = PlanData {
        hatches: vec![region],
        ..PlanData::default()
    };
    rebuilt(objects, Vec::new(), plan)
}

/// The same open leaf, placed 1 m along X.
fn placed_leaf(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let region = PlanHatch {
        category: String::new(),
        loops: vec![square(1000.0)],
        layer: 0,
        level: Level::Medium,
        hatch: HatchDef {
            material: "leaf".to_owned(),
            spec: Some(HatchSpec::Solid {
                colour: "#ff0000".to_owned(),
            }),
        },
    };
    let plan = PlanData {
        hatches: vec![region],
        ..PlanData::default()
    };
    moved_1m(rebuilt(objects, Vec::new(), plan))
}

/// Two walls, each its own object, whose plaster layers meet at a 45 degree joint, in millimetres:
/// the first wall's top plaster and the second wall's left plaster. Each wall is built alone.
fn joined_walls(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let plaster = |points: Vec<[f64; 3]>| PlanHatch {
        category: String::new(),
        loops: vec![Curve::polyline(points, true).unwrap()],
        layer: 0,
        level: Level::Medium,
        hatch: HatchDef {
            material: "plaster".to_owned(),
            spec: Some(HatchSpec::Solid {
                colour: "#ffffff".to_owned(),
            }),
        },
    };
    let top = plaster(vec![
        [0.0, 100.0, 0.0],
        [900.0, 100.0, 0.0],
        [885.0, 115.0, 0.0],
        [0.0, 115.0, 0.0],
    ]);
    let left = plaster(vec![
        [885.0, 115.0, 0.0],
        [900.0, 100.0, 0.0],
        [900.0, 160.0, 0.0],
        [885.0, 160.0, 0.0],
    ]);
    objects
        .iter()
        .enumerate()
        .map(|(i, &object)| Rebuilt {
            object,
            key: format!("wall {i}"),
            shapes: Some(Vec::new()),
            plan: Some(PlanData {
                hatches: vec![if i == 0 { top.clone() } else { left.clone() }],
                ..PlanData::default()
            }),
            ..Rebuilt::default()
        })
        .collect()
}

thread_local! {
    /// The rectangles `rect_walls` draws, one for each object, as [x0, y0, x1, y1].
    static RECTS: std::cell::RefCell<Vec<[f64; 4]>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A chain wall: 1000 mm long from x `x0`, with its tint: 0 white, 1 red. Its path and tint are its
/// own inputs, so the builder finds them by object id, and moving or restyling one wall rebuilds
/// only that wall.
fn chain_wall(x0: f64, tint: f64) -> OpoObject {
    OpoObject::new("wall")
        .with_input("path", chain_path(x0))
        .with_input("tint", vec![[tint, 0.0, 0.0]])
}

fn chain_path(x0: f64) -> Vec<[f64; 3]> {
    vec![[x0, 0.0, 0.0], [x0 + 1000.0, 0.0, 0.0]]
}

/// Sets one input of a wall, and so changes what the builder makes of it.
fn set_input(doc: &mut Document, id: u64, slot: &str, points: Vec<[f64; 3]>) {
    let slot = slot.to_owned();
    doc.edit_opo(id, |o| {
        o.inputs.insert(slot, points);
    });
}

/// Builds each chain wall from its own inputs, found by its id.
fn chained_walls(doc: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    objects
        .iter()
        .map(|&object| {
            let found = doc.opo_object(object).unwrap();
            let x0 = found.inputs["path"][0][0];
            let tint = found.inputs["tint"][0][0];
            let colour = if tint > 0.5 { "#ff0000" } else { "#ffffff" };
            let plaster = PlanHatch {
                category: String::new(),
                loops: vec![
                    Curve::polyline(
                        vec![
                            [x0, 0.0, 0.0],
                            [x0 + 1000.0, 0.0, 0.0],
                            [x0 + 1000.0, 100.0, 0.0],
                            [x0, 100.0, 0.0],
                        ],
                        true,
                    )
                    .unwrap(),
                ],
                layer: 0,
                level: Level::Medium,
                hatch: HatchDef {
                    material: "plaster".to_owned(),
                    spec: Some(HatchSpec::Solid {
                        colour: colour.to_owned(),
                    }),
                },
            };
            Rebuilt {
                object,
                key: format!("chain {object} {x0} {tint}"),
                shapes: Some(Vec::new()),
                plan: Some(PlanData {
                    hatches: vec![plaster],
                    ..PlanData::default()
                }),
                ..Rebuilt::default()
            }
        })
        .collect()
}

/// Draws one plaster rectangle for each object, from `RECTS`, for the joint tests.
fn rect_walls(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let rects = RECTS.with(|r| r.borrow().clone());
    objects
        .iter()
        .enumerate()
        .map(|(i, &object)| {
            let [x0, y0, x1, y1] = rects[i];
            let plaster = PlanHatch {
                category: String::new(),
                loops: vec![
                    Curve::polyline(
                        vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
                        true,
                    )
                    .unwrap(),
                ],
                layer: 0,
                level: Level::Medium,
                hatch: HatchDef {
                    material: "plaster".to_owned(),
                    spec: Some(HatchSpec::Solid {
                        colour: "#ffffff".to_owned(),
                    }),
                },
            };
            Rebuilt {
                object,
                key: format!("rect {i} {:?}", rects[i]),
                shapes: Some(Vec::new()),
                plan: Some(PlanData {
                    hatches: vec![plaster],
                    ..PlanData::default()
                }),
                ..Rebuilt::default()
            }
        })
        .collect()
}

/// Asserts that the kept sheet for `ids` gives what the full run gives, object by object.
fn assert_kept_sheet_matches(
    keeper: &mut ShapeKeeper<(u128, Option<Placed>)>,
    state: &State,
    ids: &[u64],
) {
    let find = |id: u64| state.objects.iter().find(|o| o.id == id).unwrap();
    let sheet: Vec<&Object> = ids.iter().map(|&id| find(id).as_ref()).collect();
    let keep = |_: &[Point]| true;
    let kept = placed_sheet_kept(keeper, Viewpoint::plan(0.0), state, &sheet, &keep);
    let full = placed_sheet(state, None, &sheet, &keep);
    for (index, (a, b)) in kept.iter().zip(&full).enumerate() {
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "object {index} differs");
    }
}

/// The full run's placed plan of the chain's second wall, as text.
fn b_text(state: &State, ids: &[u64]) -> String {
    let find = |id: u64| state.objects.iter().find(|o| o.id == id).unwrap();
    let sheet: Vec<&Object> = ids.iter().map(|&id| find(id).as_ref()).collect();
    let keep = |_: &[Point]| true;
    format!("{:?}", placed_sheet(state, None, &sheet, &keep)[1])
}

/// The chain as it changes: C overlaps B less, then clears it; then B changes colour; then C is
/// deleted. At each step B's full run must change where the change reaches it, and the kept sheet
/// must match the full run, with A and B both.
#[test]
fn a_chain_of_walls_keeps_what_a_full_run_gives_as_it_changes() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(chained_walls));
    let ids: Vec<u64> = [(0.0, 0.0), (900.0, 0.0), (1800.0, 0.0)]
        .iter()
        .map(|&(x0, tint)| doc.add_opo(chain_wall(x0, tint)))
        .collect();
    doc.refresh_history();
    let mut keeper = ShapeKeeper::new(1000.0);
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);
    let before = b_text(doc.state(), &ids);

    // C moves to 1850: it overlaps B by 50 mm now, less than the 100 mm before: the corner changes.
    set_input(&mut doc, ids[2], "path", chain_path(1850.0));
    doc.refresh_history();
    let partial = b_text(doc.state(), &ids);
    assert_ne!(
        before, partial,
        "B's full run must change when C overlaps it less"
    );
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);

    // C moves to 2100: clear of B, so their joint goes.
    set_input(&mut doc, ids[2], "path", chain_path(2100.0));
    doc.refresh_history();
    let clear = b_text(doc.state(), &ids);
    assert_ne!(partial, clear, "B's full run must change when C clears it");
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);

    // B turns red: a material change alone changes its own result.
    set_input(&mut doc, ids[1], "tint", vec![[1.0, 0.0, 0.0]]);
    doc.refresh_history();
    assert_ne!(
        clear,
        b_text(doc.state(), &ids),
        "B's full run must change when B is restyled"
    );
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);

    // C is deleted: the sheet holds A and B only.
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids[..2]);
}

/// The L, T and butt joints of the print checks, as plaster rectangles: each is run through the
/// kept sheet and the full run, fresh and read again without a change.
#[test]
fn the_l_t_and_butt_joints_keep_what_a_full_run_gives() {
    let joints: [Vec<[f64; 4]>; 3] = [
        // L: a wall along x and one up y, overlapping at the corner (5000, 0).
        vec![
            [0.0, -100.0, 5000.0, 100.0],
            [4900.0, -100.0, 5100.0, 3000.0],
        ],
        // T: a short wall standing on the middle of a long one, at x 3000.
        vec![[0.0, -100.0, 6000.0, 100.0], [2900.0, 0.0, 3100.0, 2000.0]],
        // Butt: two walls end to end, sharing the end at x 5000 with no overlap.
        vec![
            [0.0, -100.0, 5000.0, 100.0],
            [5000.0, -100.0, 10000.0, 100.0],
        ],
    ];
    for rects in joints {
        RECTS.with(|r| *r.borrow_mut() = rects.clone());
        let mut doc = Document::default();
        doc.set_opo_builder(Some(rect_walls));
        let ids: Vec<u64> = rects
            .iter()
            .map(|_| doc.add_opo(OpoObject::new("wall")))
            .collect();
        doc.refresh_history();
        let mut keeper = ShapeKeeper::new(1000.0);
        assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);
        assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);
    }
}

/// Builds each rectangle from its own `rect` input, found by its id; one with a `noplan` input gets
/// no plan. Built by id, so moving one rebuilds only that one.
fn counted_rects(doc: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    objects
        .iter()
        .map(|&object| {
            let found = doc.opo_object(object).unwrap();
            let [x0, y0, _] = found.inputs["rect"][0];
            let [x1, y1, _] = found.inputs["rect"][1];
            let plan = if found.inputs.contains_key("noplan") {
                None
            } else {
                Some(PlanData {
                    hatches: vec![PlanHatch {
                        category: String::new(),
                        loops: vec![
                            Curve::polyline(
                                vec![[x0, y0, 0.0], [x1, y0, 0.0], [x1, y1, 0.0], [x0, y1, 0.0]],
                                true,
                            )
                            .unwrap(),
                        ],
                        layer: 0,
                        level: Level::Medium,
                        hatch: HatchDef {
                            material: "plaster".to_owned(),
                            spec: Some(HatchSpec::Solid {
                                colour: "#ffffff".to_owned(),
                            }),
                        },
                    }],
                    ..PlanData::default()
                })
            };
            Rebuilt {
                object,
                key: format!("counted {object} {x0} {y0} {x1} {y1}"),
                shapes: Some(Vec::new()),
                plan,
                ..Rebuilt::default()
            }
        })
        .collect()
}

/// Makes the kept sheet of 2,000 touching rectangles, some without a plan, and counts what it makes
/// again: each planned object once at a first fill, none on a second read, and after one moves, the
/// moved one with the objects near it, not all of them.
#[test]
fn a_kept_sheet_remakes_only_what_a_change_reaches() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(counted_rects));
    for index in 0..2000 {
        let (x0, y0) = ((index % 50) as f64 * 1000.0, (index / 50) as f64 * 1000.0);
        let mut object = OpoObject::new("wall")
            .with_input("rect", vec![[x0, y0, 0.0], [x0 + 1000.0, y0 + 1000.0, 0.0]]);
        if index % 7 == 3 {
            object = object.with_input("noplan", vec![[0.0, 0.0, 0.0]]);
        }
        doc.add_opo(object);
    }
    doc.refresh_history();
    let planned = (0..2000).filter(|index| index % 7 != 3).count();
    let keep = |_: &[Point]| true;
    let view = Viewpoint::plan(0.0);
    let mut keeper = ShapeKeeper::new(1000.0);
    let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();

    let check = |doc: &Document, keeper: &mut ShapeKeeper<(u128, Option<Placed>)>| {
        let state = doc.state();
        let objects: Vec<&Object> = state.objects.iter().map(|o| o.as_ref()).collect();
        MADE.with(|made| made.set(0));
        let kept = placed_sheet_kept(keeper, view, state, &objects, &keep);
        let made = MADE.with(std::cell::Cell::get);
        let full = placed_sheet(state, None, &objects, &keep);
        for (index, (a, b)) in kept.iter().zip(&full).enumerate() {
            assert_eq!(format!("{a:?}"), format!("{b:?}"), "object {index} differs");
        }
        made
    };
    assert_eq!(
        check(&doc, &mut keeper),
        planned,
        "a first fill makes each planned object once"
    );
    assert_eq!(check(&doc, &mut keeper), 0, "a second read makes none");

    // The object at index 1000 moves 100 mm along x: it stays in its cell and still touches its
    // neighbours, so the joints around it change.
    let moved = ids[1000];
    doc.edit_opo(moved, |o| {
        o.inputs.insert(
            "rect".to_owned(),
            vec![[100.0, 20_000.0, 0.0], [1100.0, 21_000.0, 0.0]],
        );
    });
    doc.refresh_history();
    let made = check(&doc, &mut keeper);
    assert!(
        (1..=20).contains(&made),
        "a move remade {made} objects; expected the moved one and its neighbours"
    );
}

/// The kept sheet gives what the whole sheet gives: built fresh, read again without a change, and
/// after an object leaves the sheet. Compared by their debug text, since the placed plans hold curves.
#[test]
fn a_kept_sheet_gives_what_the_whole_sheet_gives() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(joined_walls));
    let ids: Vec<u64> = (0..3)
        .map(|_| doc.add_opo(OpoObject::new("wall")))
        .collect();
    doc.refresh_history();
    let state = doc.state();
    let find = |id: u64| state.objects.iter().find(|o| o.id == id).unwrap();
    let pick = |list: &[u64]| list.iter().map(|&id| find(id).as_ref()).collect::<Vec<_>>();
    let keep = |_: &[Point]| true;
    let view = Viewpoint::plan(0.0);
    let mut keeper = ShapeKeeper::new(1000.0);
    let text = |placed: &[Option<Placed>]| format!("{placed:?}");

    let sheet = pick(&ids);
    let want = text(&placed_sheet(state, None, &sheet, &keep));
    assert_eq!(
        text(&placed_sheet_kept(&mut keeper, view, state, &sheet, &keep)),
        want
    );
    assert_eq!(
        text(&placed_sheet_kept(&mut keeper, view, state, &sheet, &keep)),
        want
    );

    let fewer = pick(&ids[..2]);
    assert_eq!(
        text(&placed_sheet_kept(&mut keeper, view, state, &fewer, &keep)),
        text(&placed_sheet(state, None, &fewer, &keep))
    );
}

#[test]
fn two_walls_that_meet_share_no_outline_at_their_joint() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(joined_walls));
    let first = doc.add_opo(OpoObject::new("wall"));
    let second = doc.add_opo(OpoObject::new("wall"));
    doc.refresh_history();
    let state = doc.state();
    let find = |id: u64| state.objects.iter().find(|o| o.id == id).unwrap();
    let placed = placed_sheet(
        state,
        None,
        &[find(first), find(second)],
        &|_: &[Point]| true,
    );
    // The joint is the line x + y = 1000 between (900, 100) and (885, 115): no outline of the first
    // wall runs along it, though the second wall's plaster lies on its other side.
    let on_joint =
        |p: &Point| (p[0] + p[1] - 1000.0).abs() < 1.0e-6 && p[0] > 884.0 && p[0] < 901.0;
    let mut report = Vec::new();
    for (index, entry) in placed.iter().enumerate() {
        let outlines = &entry.as_ref().expect("each wall has a plan").cut_outlines;
        report.push(format!("wall {index}: {} outlines", outlines.len()));
        for outline in outlines {
            let points = outline.curve.sample().expect("a sampled outline");
            if points
                .windows(2)
                .any(|w| on_joint(&w[0]) && on_joint(&w[1]))
            {
                report.push(format!("  joint in wall {index}: {points:?}"));
            }
        }
    }
    assert!(
        report.iter().all(|line| !line.contains("joint in")),
        "{report:#?}"
    );
}

/// A door whose open leaf is a region hatched with a family of lines 2 mm apart on the sheet.
fn hatched_leaf(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let family = LineFamily {
        angle: 0.0,
        origin: [0.0, 0.0],
        offset: [0.0, 0.002],
        dashes: Vec::new(),
    };
    let region = PlanHatch {
        category: String::new(),
        loops: vec![square(1000.0)],
        layer: 0,
        level: Level::Medium,
        hatch: HatchDef {
            material: "leaf".to_owned(),
            spec: Some(HatchSpec::Lines {
                scale: ScaleMode::Paper,
                families: vec![family],
            }),
        },
    };
    let plan = PlanData {
        hatches: vec![region],
        ..PlanData::default()
    };
    rebuilt(objects, Vec::new(), plan)
}

/// A door whose plan has its lines and regions at high detail only, which is not built yet.
fn high_detail_only(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![PlanCurve {
            level: Level::High,
            ..plan_curve(swing, PlanRole::Swing)
        }],
        ..PlanData::default()
    };
    rebuilt(objects, Vec::new(), plan)
}

/// A door whose frame is a solid no part names, and whose jamb is a plan line the copy carries.
fn frame_and_jamb(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let frame = Body::cuboid([-450.0, -50.0, 0.0], [50.0, 500.0, 2000.0]).unwrap();
    let jamb = Curve::line([-400.0, 0.0, 0.0], [-400.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![plan_curve(jamb.clone(), PlanRole::Cut)],
        ..PlanData::default()
    };
    rebuilt(objects, vec![Shape::Body(frame), Shape::Curve(jamb)], plan)
}

/// A door with a casing the table hides, 1 m from its stop, and a stop, which a core part shows.
fn casing_and_stop(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let casing = Body::cuboid([-900.0, 0.0, 0.0], [100.0, 100.0, 2000.0]).unwrap();
    let stop = Body::cuboid([0.0, 0.0, 0.0], [100.0, 100.0, 2000.0]).unwrap();
    let plan = PlanData {
        parts: vec![part("Casing", "trim", 0), part("Core", "structure", 1)],
        ..PlanData::default()
    };
    rebuilt(objects, vec![Shape::Body(casing), Shape::Body(stop)], plan)
}

/// A wall-like copy: two solid layers, 100 mm each, 3 m high, with each layer's plan region at its
/// base, in the layer's material.
fn wall_layers(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let layer_a = Body::cuboid([0.0, 0.0, 0.0], [100.0, 1000.0, 3000.0]).unwrap();
    let layer_b = Body::cuboid([100.0, 0.0, 0.0], [100.0, 1000.0, 3000.0]).unwrap();
    let rect = |x0: f64, x1: f64| {
        Curve::polyline(
            vec![
                [x0, 0.0, 0.0],
                [x1, 0.0, 0.0],
                [x1, 1000.0, 0.0],
                [x0, 1000.0, 0.0],
            ],
            true,
        )
        .unwrap()
    };
    let region = |loops: Curve, material: &str, colour: &str| PlanHatch {
        category: String::new(),
        loops: vec![loops],
        layer: 0,
        level: Level::Medium,
        hatch: HatchDef {
            material: material.to_owned(),
            spec: Some(HatchSpec::Solid {
                colour: colour.to_owned(),
            }),
        },
    };
    let plan = PlanData {
        hatches: vec![
            region(rect(0.0, 100.0), "concrete", "#808080"),
            region(rect(100.0, 200.0), "brick", "#ff0000"),
        ],
        ..PlanData::default()
    };
    rebuilt(
        objects,
        vec![Shape::Body(layer_a), Shape::Body(layer_b)],
        plan,
    )
}

/// A view's cut style, as the screen and the sheet both take it, reaches the printed cut lines: every
/// line in the cut colour takes the cut width, not a paper weight (live-plans spec §1).
/// A view whose cut lines are 0.7 mm and blue, the colour of [`CUT_BLUE`].
fn blue_cut_view() -> curva_document::style::ViewStyle {
    let mut view = curva_document::style::ViewStyle::default();
    view.drawings.cut.width = 0.7;
    view.drawings.cut.colour = curva_document::style::Colour([0, 0, 255]);
    view
}

/// The colour [`blue_cut_view`] gives its cut lines, as a page draws it.
const CUT_BLUE: [f32; 3] = [0.0, 0.0, 1.0];

/// The widths of the lines of `marks` in `colour`.
fn cut_line_widths(marks: &[curva_document::drawing::Mark], colour: [f32; 3]) -> Vec<f64> {
    marks
        .iter()
        .filter_map(|mark| match mark {
            curva_document::drawing::Mark::Line {
                colour: line_colour,
                width,
                ..
            } if *line_colour == colour => Some(*width),
            _ => None,
        })
        .collect()
}

/// A printed cut line takes the view's cut width, not a paper weight. The fixture is a wall, which
/// draws cut outlines: the test first checks that there are cut lines in the view's colour at all,
/// so it cannot pass on a page with none (live-plans spec §1).
#[test]
fn a_printed_cut_line_takes_the_views_cut_style() {
    let view = blue_cut_view();
    let mut doc = Document::default();
    doc.set_opo_builder(Some(wall_layers));
    doc.add_opo(OpoObject::new("wall"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let page = crate::print::layout_drawing_styled(
        &doc,
        sheet,
        &FieldContext::default(),
        crate::print::PrintColour::Display,
        Some(&view),
    )
    .expect("the sheet has a page");
    let widths = cut_line_widths(&page.page.marks, CUT_BLUE);
    assert!(
        !widths.is_empty(),
        "the wall prints no cut line in the view's colour: {:?}",
        page.page.marks
    );
    assert!(
        widths.iter().all(|width| (width - 0.7).abs() < 1e-6),
        "{widths:?}"
    );
}

/// The screen and the PDF of one view draw its cut lines alike: the same colour and the same width,
/// both taken from the one style by [`crate::print::CutStyle::of_view`].
#[test]
fn the_screen_and_the_pdf_draw_the_cut_lines_alike() {
    let view = blue_cut_view();
    let mut doc = Document::default();
    doc.set_opo_builder(Some(wall_layers));
    doc.add_opo(OpoObject::new("wall"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let printed = crate::print::layout_drawing_styled(
        &doc,
        sheet,
        &FieldContext::default(),
        crate::print::PrintColour::Display,
        Some(&view),
    )
    .expect("the sheet has a page");
    let state = doc.state();
    let mut keeper = crate::print::plan_keeper(state);
    let project = |point: curva_kernel::Point| Some([point[0], point[1]]);
    let shown = crate::print::plan_page(
        &mut keeper,
        state,
        500.0,
        &[],
        &project,
        None,
        crate::page_hatch::MODEL_VIEW_DENOMINATOR,
        crate::print::PrintColour::Display,
        Some(crate::print::CutStyle::of_view(&view)),
    );
    let on_paper = cut_line_widths(&printed.page.marks, CUT_BLUE);
    let on_screen = cut_line_widths(&shown, CUT_BLUE);
    assert!(
        !on_paper.is_empty() && !on_screen.is_empty(),
        "paper {on_paper:?}, screen {on_screen:?}"
    );
    assert!(
        on_paper
            .iter()
            .chain(&on_screen)
            .all(|width| (width - 0.7).abs() < 1e-6),
        "paper {on_paper:?}, screen {on_screen:?}"
    );
}

#[test]
fn a_plan_line_the_copy_also_carries_is_drawn_once() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(swing_and_jamb));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    // The swing and the jamb, each once: the copy's curves and the plan's are the same lines.
    assert_eq!(lines_from(&marks, door), 2, "{marks:?}");
}

#[test]
fn a_placed_door_prints_its_plan_where_it_stands() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(placed_swing));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    // 1 m along X is 10 mm on the sheet at 1 to 100, from the sheet's centre at 100 mm.
    let xs = line_xs(&marks, door);
    assert!(!xs.is_empty(), "{marks:?}");
    assert!(xs.iter().all(|x| (x - 110.0).abs() < 1e-6), "{xs:?}");
}

#[test]
fn a_region_of_a_plan_prints_in_its_material_on_a_plan() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(solid_leaf));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    assert_eq!(
        fill_colours_from(&marks, door),
        vec![[1.0, 0.0, 0.0]],
        "{marks:?}"
    );
}

#[test]
fn a_placed_region_fills_where_it_stands() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(placed_leaf));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    // The leaf runs from 1 m to 2 m along X: 110 to 120 mm on the sheet.
    let xs: Vec<f64> = marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Fill {
                contours,
                source: Some(s),
                ..
            } if *s == door => Some(
                contours
                    .iter()
                    .flatten()
                    .map(|p| p[0])
                    .collect::<Vec<f64>>(),
            ),
            _ => None,
        })
        .flatten()
        .collect();
    assert!(!xs.is_empty(), "{marks:?}");
    assert!(
        xs.iter().all(|x| (110.0 - 1e-6..=120.0 + 1e-6).contains(x)),
        "{xs:?}"
    );
}

/// A plan whose regions are made-up materials with no hatch definition, each with its outline.
fn regions_without_hatches(materials: &[&str]) -> PlanData {
    let hatches = materials
        .iter()
        .map(|material| PlanHatch {
            category: String::new(),
            loops: vec![square(1000.0)],
            layer: 0,
            level: Level::Medium,
            hatch: HatchDef {
                material: (*material).to_owned(),
                spec: None,
            },
        })
        .collect();
    PlanData {
        hatches,
        ..PlanData::default()
    }
}

fn one_made_up_material(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    rebuilt(
        objects,
        Vec::new(),
        regions_without_hatches(&["made_up_one"]),
    )
}

fn two_made_up_materials(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let materials = ["made_up_two", "made_up_one", "made_up_two"];
    rebuilt(objects, Vec::new(), regions_without_hatches(&materials))
}

fn drawing_of(doc: &Document, sheet: u64) -> LayoutDrawing {
    layout_drawing(doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap()
}

#[test]
fn a_made_up_material_is_named_and_its_outline_still_prints() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(one_made_up_material));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let drawing = drawing_of(&doc, sheet);
    assert_eq!(drawing.unhatched, vec!["made_up_one".to_owned()]);
    assert!(
        lines_from(&drawing.page.marks, door) > 0,
        "{:?}",
        drawing.page.marks
    );
    assert!(fill_colours_from(&drawing.page.marks, door).is_empty());
}

#[test]
fn two_made_up_materials_are_named_sorted_and_each_once() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(two_made_up_materials));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let drawing = drawing_of(&doc, sheet);
    assert_eq!(
        drawing.unhatched,
        vec!["made_up_one".to_owned(), "made_up_two".to_owned()]
    );
    assert!(
        lines_from(&drawing.page.marks, door) > 0,
        "{:?}",
        drawing.page.marks
    );
}

#[test]
fn a_drawing_whose_materials_all_have_hatches_names_none() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(hatched_leaf));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let drawing = drawing_of(&doc, sheet);
    assert!(drawing.unhatched.is_empty(), "{:?}", drawing.unhatched);
    assert!(
        lines_from(&drawing.page.marks, door) > 2,
        "{:?}",
        drawing.page.marks
    );
}

#[test]
fn a_hatched_region_prints_lines_inside_its_outline_on_a_plan() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(hatched_leaf));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    // Its outline, and the lines of its hatch: more than the outline alone.
    assert!(lines_from(&marks, door) > 2, "{marks:?}");
}

#[test]
fn a_plan_at_a_level_not_built_yet_draws_nothing_from_it() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(high_detail_only));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    assert_eq!(lines_from(&marks, door), 0, "{marks:?}");
    assert!(fill_colours_from(&marks, door).is_empty(), "{marks:?}");
}

#[test]
fn a_jamb_prints_once_and_its_frame_is_not_cut_on_a_plan() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(frame_and_jamb));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, sheet);
    assert_eq!(lines_from(&marks, door), 1, "{marks:?}");
}

#[test]
fn a_hidden_part_prints_nothing_and_a_shown_part_prints_its_cut() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(casing_and_stop));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_with_detail(&mut doc);
    level_plane(&mut doc, frame, 500.0);
    let xs = line_xs(&printed(&doc, sheet), door);
    // The core's cut, at 100 to 101 mm on the sheet; the casing, at 91 to 92 mm, is left out.
    assert!(!xs.is_empty());
    assert!(xs.iter().all(|x| *x > 99.0), "{xs:?}");
}

#[test]
fn a_wall_prints_its_layers_and_their_outlines_on_a_plan_in_either_display() {
    for display in ["Wireframe", "Shaded"] {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(wall_layers));
        let wall = doc.add_opo(OpoObject::new("wall"));
        doc.refresh_history();
        let (sheet, frame) = sheet_with_detail_as(&mut doc, display);
        level_plane(&mut doc, frame, 500.0);
        let marks = printed(&doc, sheet);
        // Each layer's outline once, and each layer's fill in its material.
        assert_eq!(lines_from(&marks, wall), 2, "{display}: {marks:?}");
        let fills = fill_colours_from(&marks, wall);
        assert_eq!(fills.len(), 2, "{display}: {marks:?}");
        assert_eq!(fills[1], [1.0, 0.0, 0.0], "{display}");
    }
}

#[test]
fn a_wall_still_hides_what_is_behind_it_on_a_shaded_plan() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(wall_layers));
    let wall = doc.add_opo(OpoObject::new("wall"));
    doc.refresh_history();
    // A line under the wall, wholly hidden from above.
    let under = doc.add(Curve::line([50.0, 500.0, -100.0], [150.0, 500.0, -100.0]).unwrap());
    let (shaded, frame) = sheet_with_detail_as(&mut doc, "Shaded");
    level_plane(&mut doc, frame, 500.0);
    let marks = printed(&doc, shaded);
    assert_eq!(lines_from(&marks, under), 0, "{marks:?}");
    assert_eq!(lines_from(&marks, wall), 2, "{marks:?}");
    // The same line in a wireframe, which hides nothing, does print.
    let (wire, frame) = sheet_with_detail_as(&mut doc, "Wireframe");
    level_plane(&mut doc, frame, 500.0);
    assert_eq!(lines_from(&printed(&doc, wire), under), 1);
}

#[test]
fn a_plan_text_is_its_paper_height_at_its_scale() {
    // 2.5 mm on the sheet: 125 mm in a millimetre model at 1:50, and 0.125 in a metre model.
    assert!((text_model_height(2.5, 50.0, 1.0) - 125.0).abs() < 1e-9);
    assert!((text_model_height(2.5, 50.0, 1000.0) - 0.125).abs() < 1e-9);
    // At 1:100 it is twice as big in the model.
    assert!((text_model_height(2.5, 100.0, 1.0) - 250.0).abs() < 1e-9);
    assert!((text_model_height(2.5, 100.0, 1000.0) - 0.25).abs() < 1e-9);
}

#[test]
fn a_plan_shows_the_highest_level_at_or_below_its_cut() {
    let mut doc = Document::default();
    let ground = doc.add_level("Ground", 0.0).expect("ground");
    let first = doc.add_level("First", 3000.0).expect("first");
    assert_eq!(shown_level(&doc.state().levels, 0.0), Some(ground));
    assert_eq!(shown_level(&doc.state().levels, 2999.0), Some(ground));
    assert_eq!(shown_level(&doc.state().levels, 3000.0), Some(first));
    assert_eq!(shown_level(&doc.state().levels, -1.0), None);
}

#[test]
fn a_plan_on_two_levels_is_two_store_keys() {
    use curva_document::shape_store::Viewpoint;
    assert_ne!(
        Viewpoint::plan_on(3000.0, Some(1)),
        Viewpoint::plan_on(3000.0, Some(2))
    );
    assert_eq!(Viewpoint::plan(0.0), Viewpoint::plan_on(0.0, None));
    assert_eq!(Viewpoint::plan_on(0.0, Some(7)).shown_level(), Some(7));
}

#[test]
fn the_edges_looked_at_per_room_stay_the_same_as_the_sheet_grows() {
    fn looked_per_room(rooms: usize) -> f64 {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(counted_rects));
        let side = (rooms as f64).sqrt().ceil() as usize;
        for index in 0..rooms {
            let (x0, y0) = (
                (index % side) as f64 * 1000.0,
                (index / side) as f64 * 1000.0,
            );
            doc.add_opo(
                OpoObject::new("wall")
                    .with_input("rect", vec![[x0, y0, 0.0], [x0 + 1000.0, y0 + 1000.0, 0.0]]),
            );
        }
        doc.refresh_history();
        let state = doc.state();
        let objects: Vec<&Object> = state.objects.iter().map(|o| o.as_ref()).collect();
        let keep = |_: &[Point]| true;
        EDGES_LOOKED.with(|looked| looked.set(0));
        let _ = placed_sheet(state, None, &objects, &keep);
        EDGES_LOOKED.with(std::cell::Cell::get) as f64 / rooms as f64
    }
    let (small, large) = (looked_per_room(100), looked_per_room(400));
    assert!(
        large < small * 1.5,
        "{small:.1} edges per room at 100 rooms, {large:.1} at 400"
    );
}

/// One object's plan parts with a value in every field the fingerprint hashes.
fn parts_with_every_field() -> Parts {
    let line = |end: f64| Curve::Line {
        start: [0.0; 3],
        end: [end, 0.0, 0.0],
    };
    Parts {
        regions: vec![PlanHatch {
            category: String::new(),
            loops: vec![line(1.0)],
            layer: 0,
            level: Level::Medium,
            hatch: curva_document::plan::HatchDef {
                material: "plaster".to_owned(),
                spec: Some(HatchSpec::Solid {
                    colour: "#ffffff".to_owned(),
                }),
            },
        }],
        samples: vec![vec![Some(vec![[0.0; 3], [1.0, 0.0, 0.0]])]],
        lines: vec![PlanLine {
            curve: line(2.0),
            role: PlanRole::Cut,
            category: "structure".to_owned(),
        }],
        below: Vec::new(),
        texts: vec![Text {
            content: "UP".to_owned(),
            origin: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            height: 2.5,
            font: None,
            align: curva_document::annotation::TextAlign::Left,
            style: 0,
        }],
    }
}

#[test]
fn a_change_to_any_field_changes_the_fingerprint() {
    use curva_document::annotation::TextAlign;
    let base = fingerprint(&Some(parts_with_every_field()));
    type Change = fn(&mut Parts);
    let changes: &[(&str, Change)] = &[
        ("hatch material", |p| {
            p.regions[0].hatch.material = "brick".to_owned()
        }),
        ("hatch colour", |p| {
            p.regions[0].hatch.spec = Some(HatchSpec::Solid {
                colour: "#000000".to_owned(),
            });
        }),
        ("hatch spec kind", |p| {
            p.regions[0].hatch.spec = Some(HatchSpec::Lines {
                scale: ScaleMode::Model,
                families: Vec::new(),
            });
        }),
        ("hatch spec removed", |p| p.regions[0].hatch.spec = None),
        ("region layer", |p| p.regions[0].layer = 1),
        ("region level", |p| p.regions[0].level = Level::High),
        ("region loop point", |p| {
            p.regions[0].loops[0] = Curve::Line {
                start: [0.0; 3],
                end: [1.5, 0.0, 0.0],
            };
        }),
        ("sample point", |p| {
            p.samples[0][0] = Some(vec![[0.0; 3], [2.0, 0.0, 0.0]]);
        }),
        ("sample missing", |p| p.samples[0][0] = None),
        ("line point", |p| {
            p.lines[0].curve = Curve::Line {
                start: [0.0; 3],
                end: [2.5, 0.0, 0.0],
            }
        }),
        ("line removed", |p| p.lines.clear()),
        ("line role", |p| p.lines[0].role = PlanRole::Projected),
        ("line category", |p| p.lines[0].category = "beam".to_owned()),
        ("below removed", |p| p.below.clear()),
        ("text content", |p| p.texts[0].content = "DN".to_owned()),
        ("text origin", |p| p.texts[0].origin = [0.5, 0.0, 0.0]),
        ("text x axis", |p| p.texts[0].x = [0.0, 1.0, 0.0]),
        ("text y axis", |p| p.texts[0].y = [-1.0, 0.0, 0.0]),
        ("text height", |p| p.texts[0].height = 3.0),
        ("text font", |p| p.texts[0].font = Some("Arial".to_owned())),
        ("text align", |p| p.texts[0].align = TextAlign::Right),
        ("text style", |p| p.texts[0].style = 1),
    ];
    for (what, change) in changes {
        let mut parts = parts_with_every_field();
        change(&mut parts);
        assert_ne!(fingerprint(&Some(parts)), base, "{what} did not change it");
    }
    assert_ne!(
        fingerprint(&None),
        base,
        "no plan is not the same as a plan"
    );
}

#[test]
fn the_kept_sheet_matches_the_full_run_when_a_join_appears_and_goes() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(counted_rects));
    let rect = |x0: f64| vec![[x0, 0.0, 0.0], [x0 + 1000.0, 1000.0, 0.0]];
    let a = doc.add_opo(OpoObject::new("wall").with_input("rect", rect(0.0)));
    let b = doc.add_opo(OpoObject::new("wall").with_input("rect", rect(1200.0)));
    let c = doc.add_opo(OpoObject::new("wall").with_input("rect", rect(2200.0)));
    doc.refresh_history();
    let ids = [a, b, c];
    let mut keeper = ShapeKeeper::new(1000.0);
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);
    // b moves against a: a join appears, and a's result must show it.
    set_input(&mut doc, b, "rect", rect(1000.0));
    doc.refresh_history();
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);
    // b moves away from a: the join goes, and a's result must lose it.
    set_input(&mut doc, b, "rect", rect(5000.0));
    doc.refresh_history();
    assert_kept_sheet_matches(&mut keeper, doc.state(), &ids);
}

/// Prints which objects one wall's move makes stale and which the kept sheet makes again, with their
/// boxes. Run with `--nocapture`; it asserts only that the moved wall is stale.
#[test]
fn one_move_lists_the_stale_and_the_needed_objects() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(counted_rects));
    let mut ids = Vec::new();
    for row in 0..10 {
        for column in 0..10 {
            let (x, y) = (column as f64 * 4200.0, row as f64 * 4200.0);
            for [x0, y0, x1, y1] in [
                [x, y, x + 4000.0, y + 100.0],
                [x + 3900.0, y, x + 4000.0, y + 4000.0],
                [x, y + 3900.0, x + 4000.0, y + 4000.0],
                [x, y, x + 100.0, y + 4000.0],
            ] {
                ids.push(doc.add_opo(
                    OpoObject::new("wall").with_input("rect", vec![[x0, y0, 0.0], [x1, y1, 0.0]]),
                ));
            }
        }
    }
    doc.refresh_history();
    let keep = |_: &[Point]| true;
    let view = Viewpoint::plan(0.0);
    let mut keeper = ShapeKeeper::new(1000.0);
    {
        let state = doc.state();
        let objects: Vec<&Object> = state.objects.iter().map(|o| o.as_ref()).collect();
        let _ = placed_sheet_kept(&mut keeper, view, state, &objects, &keep);
    }
    // The bottom wall of the room at row 5, column 5 moves 500 mm along x.
    let moved = ids[(5 * 10 + 5) * 4];
    let (x, y) = (5.0 * 4200.0, 5.0 * 4200.0);
    set_input(
        &mut doc,
        moved,
        "rect",
        vec![[x + 500.0, y, 0.0], [x + 4500.0, y + 100.0, 0.0]],
    );
    doc.refresh_history();
    {
        let state = doc.state();
        let objects: Vec<&Object> = state.objects.iter().map(|o| o.as_ref()).collect();
        let _ = placed_sheet_kept(&mut keeper, view, state, &objects, &keep);
    }
    let (stale, needed) = STALE_LOG.with(|log| log.borrow().clone());
    let rect = |id: u64| {
        doc.opo_object(id)
            .and_then(|o| o.inputs.get("rect").cloned())
    };
    println!("stale {} objects, needed {}", stale.len(), needed.len());
    for id in &stale {
        println!("stale {id} {:?}", rect(*id));
    }
    for id in needed.iter().filter(|id| !stale.contains(id)) {
        println!("needed {id} {:?}", rect(*id));
    }
    assert!(stale.contains(&moved), "the moved wall is stale");
}

/// Once an object's outlines are sampled, a kept sheet with nothing changed samples nothing again.
#[test]
fn sample_outlines_are_kept_for_objects_that_did_not_change() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(counted_rects));
    for i in 0..3 {
        let x = f64::from(i) * 4200.0;
        doc.add_opo(
            OpoObject::new("wall")
                .with_input("rect", vec![[x, 0.0, 0.0], [x + 4000.0, 100.0, 0.0]]),
        );
    }
    doc.refresh_history();
    let keep = |_: &[Point]| true;
    let view = Viewpoint::plan(0.0);
    let mut keeper = ShapeKeeper::new(1000.0);
    let run = |keeper: &mut ShapeKeeper<(u128, Option<Placed>)>| {
        let state = doc.state();
        let objects: Vec<&Object> = state.objects.iter().map(|o| o.as_ref()).collect();
        format!(
            "{:?}",
            placed_sheet_kept(keeper, view, state, &objects, &keep)
        )
    };
    let first = run(&mut keeper);
    let sampled = SAMPLES.with(|known| known.borrow().len());
    assert_eq!(sampled, 3, "each object's outlines are sampled once");
    let second = run(&mut keeper);
    assert_eq!(SAMPLES.with(|known| known.borrow().len()), sampled);
    assert_eq!(first, second);
}

/// A sheet with one detail at `scale` (paper per model) on a frame of 100 mm, as the tests above draw it.
fn sheet_at_scale(doc: &mut Document, scale: f64) -> (u64, u64) {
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
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 1.0,
            scale: Some(scale),
            display: "Wireframe".to_owned(),
            locked: false,
            overhead: false,
            hidden_layers: Vec::new(),
            look: None,
        },
    );
    (sheet, frame)
}

/// A door whose leaf is a cut leaf, whose swing is a swing and whose glass is a cut glass, each a plan
/// line of its own role and category.
fn leaf_swing_and_glass(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let leaf = Curve::line([-400.0, 0.0, 0.0], [-400.0, 400.0, 0.0]).unwrap();
    let swing = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let glass = Curve::line([-200.0, 0.0, 0.0], [-200.0, 400.0, 0.0]).unwrap();
    let curve = |curve: Curve, role: PlanRole, category: &str| PlanCurve {
        curve,
        role,
        category: category.to_owned(),
        level: Level::Medium,
        hatch: None,
    };
    let plan = PlanData {
        curves: vec![
            curve(leaf.clone(), PlanRole::Cut, "leaf"),
            curve(swing.clone(), PlanRole::Swing, "leaf"),
            curve(glass.clone(), PlanRole::Cut, "glass"),
        ],
        ..PlanData::default()
    };
    rebuilt(
        objects,
        vec![Shape::Curve(leaf), Shape::Curve(swing), Shape::Curve(glass)],
        plan,
    )
}

#[test]
fn a_door_at_1_50_prints_its_leaf_at_frame_weight_and_its_swing_and_glass_at_the_thinnest() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(leaf_swing_and_glass));
    let door = doc.add_opo(OpoObject::new("door"));
    doc.refresh_history();
    let (sheet, frame) = sheet_at_scale(&mut doc, 0.02);
    level_plane(&mut doc, frame, 500.0);
    let page = layout_page(&doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    let mut widths: Vec<f64> = page
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                source: Some(source),
                width,
                ..
            } if *source == door => Some(*width),
            _ => None,
        })
        .collect();
    widths.sort_by(f64::total_cmp);
    widths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let weight = |want: f64| widths.iter().any(|w| (w - want).abs() < 1e-9);
    assert!(
        weight(crate::print::paper_weights::FRAME_MM),
        "the cut leaf at 0.25 mm: {widths:?}"
    );
    assert!(
        weight(crate::print::paper_weights::SWING_MM),
        "the swing and glass at 0.13 mm: {widths:?}"
    );
    assert_eq!(widths.len(), 2, "two weights, no other: {widths:?}");
}

/// A wall at 1:50: a region of its own, the category of a wall, with no shapes of its own.
fn wall_region(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    rebuilt(objects, Vec::new(), region_plan("wall"))
}

/// A window at 1:50: a region of a window's frame category.
fn window_region(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    rebuilt(objects, Vec::new(), region_plan("window"))
}

/// A plan whose one region is a square of `category`.
fn region_plan(category: &str) -> PlanData {
    PlanData {
        hatches: vec![PlanHatch {
            loops: vec![square(1000.0)],
            layer: 0,
            level: Level::Medium,
            hatch: HatchDef {
                material: "plaster".to_owned(),
                spec: Some(HatchSpec::Solid {
                    colour: "#ffffff".to_owned(),
                }),
            },
            category: category.to_owned(),
        }],
        ..PlanData::default()
    }
}

/// The distinct widths, in millimetres on paper, of the lines `object` prints on the sheet at 1:50.
fn widths_at_1_50(doc: &mut Document, object: u64) -> Vec<f64> {
    let (sheet, frame) = sheet_at_scale(doc, 0.02);
    level_plane(doc, frame, 500.0);
    let page = layout_page(doc, sheet, &FieldContext::default(), PrintColour::Display).unwrap();
    let mut widths: Vec<f64> = page
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Line {
                source: Some(source),
                width,
                ..
            } if *source == object => Some(*width),
            _ => None,
        })
        .collect();
    widths.sort_by(f64::total_cmp);
    widths.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    widths
}

#[test]
fn a_wall_at_1_50_prints_its_cut_outline_at_the_heavy_weight() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(wall_region));
    let wall = doc.add_opo(OpoObject::new("wall"));
    doc.refresh_history();
    let widths = widths_at_1_50(&mut doc, wall);
    assert!(!widths.is_empty(), "the wall prints its outline");
    assert!(
        widths
            .iter()
            .all(|w| (w - crate::print::paper_weights::CUT_OUTLINE_MM).abs() < 1e-9),
        "a wall's outline at 0.50 mm: {widths:?}"
    );
}

#[test]
fn a_window_frame_at_1_50_prints_its_outline_at_the_frame_weight() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(window_region));
    let window = doc.add_opo(OpoObject::new("window"));
    doc.refresh_history();
    let widths = widths_at_1_50(&mut doc, window);
    assert!(!widths.is_empty(), "the window prints its outline");
    assert!(
        widths
            .iter()
            .all(|w| (w - crate::print::paper_weights::FRAME_MM).abs() < 1e-9),
        "a window's outline at 0.25 mm: {widths:?}"
    );
/// A beam over the cut: a projected line of a beam, which lies above the plan's plane.
fn beam_over_the_cut(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let beam = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![PlanCurve {
            curve: beam,
            role: PlanRole::Projected,
            category: "beam".to_owned(),
            level: Level::Medium,
            hatch: None,
        }],
        ..PlanData::default()
    };
    rebuilt(objects, Vec::new(), plan)
}

#[test]
fn an_overhead_beam_prints_only_when_its_detail_shows_overhead() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(beam_over_the_cut));
    let beam = doc.add_opo(OpoObject::new("beam"));
    doc.refresh_history();
    let (sheet, frame) = sheet_at_scale(&mut doc, 0.02);
    level_plane(&mut doc, frame, 500.0);
    let hidden = printed(&doc, sheet);
    assert_eq!(lines_from(&hidden, beam), 0, "off by default: {hidden:?}");
    doc.change_detail(frame, |d| d.overhead = true);
    let shown = printed(&doc, sheet);
    assert!(lines_from(&shown, beam) > 0, "on: {shown:?}");
}

/// Furniture below the cut: a part wholly below the plane, of the furniture category.
fn furniture_below_the_cut(_: &Document, objects: &[u64]) -> Vec<Rebuilt> {
    let table = Curve::line([0.0, 0.0, 0.0], [0.0, 400.0, 0.0]).unwrap();
    let plan = PlanData {
        curves: vec![PlanCurve {
            curve: table,
            role: PlanRole::Below,
            category: "furniture".to_owned(),
            level: Level::Medium,
            hatch: None,
        }],
        ..PlanData::default()
    };
    rebuilt(objects, Vec::new(), plan)
}

#[test]
fn furniture_below_the_cut_prints_at_its_own_thin_weight_at_1_50() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(furniture_below_the_cut));
    let table = doc.add_opo(OpoObject::new("table"));
    doc.refresh_history();
    let widths = widths_at_1_50(&mut doc, table);
    assert!(!widths.is_empty(), "the table prints");
    assert!(
        widths
            .iter()
            .all(|w| (w - crate::print::paper_weights::SWING_MM).abs() < 1e-9),
        "furniture below the cut at 0.13 mm: {widths:?}"
    );
}

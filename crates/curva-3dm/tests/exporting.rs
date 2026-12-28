//! Curva models written as `.3dm` and read back (spec `docs/specs/3dm-files.md` §4, round trips).

use curva_document::blocks::{BlockDefinition, Instance};
use curva_document::{Layer, Linetype, Object, PrintWidth, Shape, State};
use curva_kernel::{Body, Curve};

fn object(id: u64, shape: Shape, layer: u64) -> Object {
    Object {
        space: None,
        id,
        shape,
        layer,
        hidden: false,
        name: String::new(),
        recipe: None,
        print_width: PrintWidth::ByLayer,
        locked: false,
        group: None,
        live: None,
        input_of: None,
        colour: None,
        linetype: Linetype::ByLayer,
        user_text: Default::default(),
        section: None,
        ties: Vec::new(),
        out_of_date: None,
    }
}

fn layer(id: u64, name: &str, colour: [f32; 3]) -> Layer {
    Layer {
        id,
        name: name.to_owned(),
        colour,
        visible: true,
        locked: false,
        print_width: None,
        linetype: Linetype::Continuous,
        parent: None,
        collapsed: false,
        section: None,
        print_colour: None,
        off_in_new_details: false,
    }
}

/// A model with a little of everything §2 lists.
pub fn sample() -> State {
    let mut state = State {
        layers: vec![
            layer(0, "Default", curva_document::STANDARD_COLOUR),
            layer(1, "Walls", [1.0, 0.0, 0.0]),
            layer(2, "Openings", [0.0, 0.0, 1.0]),
        ],
        next_layer: 3,
        ..State::default()
    };
    state.layers[1].locked = false;
    state.layers[2].visible = false;
    state.layers[2].print_width = Some(0.35);
    state.layers[2].print_colour = Some([0.0, 0.0, 1.0]);
    // A sublayer (spec `sublayers.md`): Rhino's nested layer, both ways.
    state.layers[2].parent = Some(1);
    let circle = Curve::circle([0.0; 3], 2.0).unwrap();
    let arc = Curve::arc(
        [0.0, 0.0, -3.0],
        [3.0, 0.0, 0.0],
        [0.0, 0.0, 3.0],
        [1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
    )
    .unwrap();
    let shapes = vec![
        (
            Shape::Curve(Curve::Point {
                at: [1.0, 2.0, 3.0],
            }),
            0,
        ),
        (
            Shape::Curve(Curve::line([0.0; 3], [3.0, 4.0, 0.0]).unwrap()),
            1,
        ),
        (Shape::Curve(circle.clone()), 1),
        (Shape::Curve(arc.clone()), 2),
        (
            Shape::Curve(Curve::Polyline {
                points: vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0]],
                closed: true,
            }),
            0,
        ),
        (
            Shape::Curve(
                Curve::control_point(
                    vec![[0.0; 3], [1.0, 2.0, 0.0], [3.0, -1.0, 1.0], [5.0, 0.0, 0.0]],
                    3,
                    false,
                )
                .unwrap(),
            ),
            0,
        ),
        (
            Shape::Body(Body::cuboid([10.0, 0.0, 0.0], [1.0, 2.0, 3.0]).unwrap()),
            1,
        ),
        (
            Shape::Body(Body::extruded(&[circle], [0.0, 0.0, 1.0], 5.0, true).unwrap()),
            1,
        ),
        (
            Shape::Body(
                Body::revolved(
                    &[arc],
                    [0.0; 3],
                    [0.0, 0.0, 1.0],
                    std::f64::consts::TAU,
                    false,
                )
                .unwrap(),
            ),
            2,
        ),
    ];
    for (shape, layer) in shapes {
        let id = state.next_id;
        state.next_id += 1;
        state.objects.push(object(id, shape, layer).into());
    }
    std::sync::Arc::make_mut(&mut state.objects[1]).name = "line".to_owned();
    std::sync::Arc::make_mut(&mut state.objects[1]).group = Some(7);
    std::sync::Arc::make_mut(&mut state.objects[2]).group = Some(7);
    state.group_names.insert(7, "Pair".to_owned());
    std::sync::Arc::make_mut(&mut state.objects[2]).print_width = PrintWidth::Millimetres(0.5);
    std::sync::Arc::make_mut(&mut state.objects[3]).hidden = true;
    std::sync::Arc::make_mut(&mut state.objects[4]).locked = true;
    std::sync::Arc::make_mut(&mut state.objects[6])
        .user_text
        .insert("Material".to_owned(), "Oak".to_owned());

    // A block of one box, placed twice.
    state.blocks.push(BlockDefinition {
        id: 0,
        name: "Box".to_owned(),
        description: String::new(),
        objects: vec![object(
            100,
            Shape::Body(Body::cuboid([0.0; 3], [1.0, 1.0, 1.0]).unwrap()),
            0,
        )],
        linked: None,
        opo: None,
        plan: None,
    });
    state.next_block = 1;
    for dx in [20.0, 25.0] {
        let id = state.next_id;
        state.next_id += 1;
        let mut placement = [[0.0; 4]; 4];
        for (i, row) in placement.iter_mut().enumerate() {
            row[i] = 1.0;
        }
        placement[3][0] = dx;
        state.objects.push(
            object(
                id,
                Shape::Instance(Instance {
                    definition: 0,
                    placement,
                }),
                0,
            )
            .into(),
        );
    }
    state
}

#[test]
fn a_block_description_goes_out_and_comes_back() {
    // A block's description is kept with it in a 3dm file, and read back (#1184).
    let mut state = sample();
    state
        .blocks
        .iter_mut()
        .find(|b| b.name == "Box")
        .expect("the sample's block")
        .description = "Hinged, 900 mm".to_owned();
    let back = round_trip(&state);
    let block = back
        .blocks
        .iter()
        .find(|b| b.name == "Box")
        .expect("the block comes back");
    assert_eq!(block.description, "Hinged, 900 mm");
}

fn round_trip(state: &State) -> State {
    let (model, report) = curva_3dm::export::export(state, None);
    assert!(report.skipped.is_empty(), "{}", report.summary());
    let bytes = curva_3dm::write::write(&model);
    // For opening in Rhino by hand.
    if let Ok(path) = std::env::var("CURVA_3DM_SAMPLE") {
        std::fs::write(path, &bytes).unwrap();
    }
    let back = curva_3dm::read::read(&bytes).unwrap();
    let (doc, report) = curva_3dm::import::open(&back);
    assert!(report.skipped.is_empty(), "{}", report.summary());
    doc.state().clone()
}

fn measure(shape: &Shape) -> (f64, f64) {
    match shape {
        Shape::Curve(Curve::Point { at }) => (at.iter().sum(), 0.0),
        Shape::Curve(c) => (c.length().unwrap(), 0.0),
        Shape::Body(b) => (b.area().unwrap(), b.volume().unwrap_or(0.0)),
        Shape::Instance(i) => (i.placement[3][0], i.definition as f64),
        Shape::Annotation(_) => unreachable!("the sample has no annotation"),
        Shape::Opo(_) => unreachable!("the sample has no OPO object"),
        Shape::Mesh(m) => (m.area(), m.volume().unwrap_or(0.0)),
        Shape::SubD(s) => (s.cage().area(), s.cage().volume().unwrap_or(0.0)),
    }
}

#[test]
fn a_curva_model_comes_back_the_same() {
    let before = sample();
    let after = round_trip(&before);

    let names: Vec<String> = after
        .layers
        .iter()
        .map(|l| after.layer_path(l.id))
        .collect();
    assert_eq!(names, ["Default", "Walls", "Walls::Openings"]);
    for (a, b) in after.layers.iter().zip(&before.layers) {
        assert_eq!(a.visible, b.visible, "{}", a.name);
        assert_eq!(a.locked, b.locked, "{}", a.name);
        assert_eq!(a.print_width, b.print_width, "{}", a.name);
        assert_eq!(a.print_colour, b.print_colour, "{}", a.name);
        for k in 0..3 {
            assert!((a.colour[k] - b.colour[k]).abs() < 0.01, "{}", a.name);
        }
    }

    assert_eq!(after.objects.len(), before.objects.len());
    for (a, b) in after.objects.iter().zip(&before.objects) {
        let what = format!("object {} ({:?})", b.id, std::mem::discriminant(&b.shape));
        let layer_name = |s: &State, id: u64| s.layer_path(id);
        assert_eq!(
            layer_name(&after, a.layer),
            layer_name(&before, b.layer),
            "{what}"
        );
        assert_eq!(a.name, b.name, "{what}");
        assert_eq!(a.hidden, b.hidden, "{what}");
        assert_eq!(a.locked, b.locked, "{what}");
        assert_eq!(a.print_width, b.print_width, "{what}");
        assert_eq!(a.user_text, b.user_text, "{what}");
        assert_eq!(a.group.is_some(), b.group.is_some(), "{what}");
        let (ma, mb) = (measure(&a.shape), measure(&b.shape));
        assert!(
            (ma.0 - mb.0).abs() < 1e-6 * mb.0.abs().max(1.0)
                && (ma.1 - mb.1).abs() < 1e-6 * mb.1.abs().max(1.0),
            "{what}: {ma:?} against {mb:?}"
        );
    }
    assert_eq!(after.objects[1].group, after.objects[2].group);
    // Groups keep their names, which Rhino finds them by (#851).
    let group = after.objects[1].group.unwrap();
    assert_eq!(after.group_name(group), "Pair");
    assert_eq!(after.blocks.len(), 1);
    assert_eq!(after.blocks[0].name, "Box");
    assert_eq!(after.blocks[0].objects.len(), 1);
}

#[test]
fn circles_and_arcs_on_an_inch_sheet_are_scaled_to_millimetres_and_stay_exact() {
    use curva_document::layouts::{Layout, PaperUnit};
    let mut state = State::default();
    // A circle of radius half an inch and a quarter arc of radius one inch.
    let circle = Curve::circle([1.0, 1.0, 0.0], 0.5).unwrap();
    let arc = Curve::arc(
        [3.0, 1.0, 0.0],
        [4.0, 1.0, 0.0],
        [3.0, 2.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
    )
    .unwrap();
    for (id, curve) in [(0, circle), (1, arc)] {
        let mut o = object(id, Shape::Curve(curve), 0);
        o.space = Some(0);
        state.objects.push(o.into());
    }
    state.layouts = vec![Layout {
        id: 0,
        name: "Notes".to_owned(),
        size: [17.0, 11.0],
        unit: PaperUnit::Inches,
        details: Vec::new(),
        user_text: Default::default(),
        revisions: Vec::new(),
    }];
    state.next_layout = 1;
    state.next_id = 2;
    let back = round_trip(&state);
    let on_sheet: Vec<&Curve> = back
        .objects
        .iter()
        .filter(|o| o.space == Some(0))
        .filter_map(|o| o.curve())
        .collect();
    assert_eq!(on_sheet.len(), 2);
    // Neither comes back as a NURBS curve, and both are in millimetres.
    assert!(on_sheet.iter().all(|c| !matches!(c, Curve::Nurbs { .. })));
    let mut lengths: Vec<f64> = on_sheet.iter().map(|c| c.length().unwrap()).collect();
    lengths.sort_by(f64::total_cmp);
    let mut expected = [
        std::f64::consts::FRAC_PI_2 * 25.4,
        std::f64::consts::TAU * 12.7,
    ];
    expected.sort_by(f64::total_cmp);
    for (got, want) in lengths.iter().zip(expected) {
        assert!((got - want).abs() < 1e-6, "{got} is not {want}");
    }
}

#[test]
fn exporting_the_selection_takes_only_it_and_its_blocks() {
    let state = sample();
    let last = state.objects.last().unwrap().id;
    let (model, _) = curva_3dm::export::export(&state, Some(&[1, last]));
    let top = model
        .objects
        .iter()
        .filter(|o| o.attributes.mode != 3)
        .count();
    assert_eq!(top, 2);
    assert_eq!(model.blocks.len(), 1);
}

#[test]
fn a_group_goes_out_under_its_number_until_it_is_named() {
    // Rhino calls a group by its number, Group01 for the first, until it is named (#851).
    let mut state = sample();
    state.group_names.clear();
    let (model, _) = curva_3dm::export::export(&state, None);
    let names: Vec<&str> = model.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["Group08"]);
}

#[test]
fn an_imported_group_whose_name_is_taken_takes_the_next_free_number() {
    let state = sample();
    let (model, _) = curva_3dm::export::export(&state, None);
    let mut doc = curva_document::Document::default();
    let ids = [0.0, 1.0].map(|y| doc.add(Curve::line([0.0, y, 0.0], [1.0, y, 0.0]).unwrap()));
    doc.group(&ids);
    doc.name_groups(&ids, "Pair");
    curva_3dm::import::import(&model, &mut doc);
    let names: Vec<String> = doc
        .state()
        .groups()
        .into_iter()
        .map(|g| doc.state().group_name(g))
        .collect();
    assert_eq!(names, ["Pair", "Group02"]);
}

/// Where a written curve is at the ends of `span`, for the curves edges are written as.
fn ends(c: &curva_3dm::model::Curve, span: [f64; 2]) -> [[f64; 3]; 2] {
    use curva_3dm::model::Curve as C;
    match c {
        C::Line { ends, domain } => {
            assert_eq!(*domain, span, "an edge on part of its line");
            *ends
        }
        C::Arc {
            plane,
            radius,
            angles,
            domain,
        } => {
            assert_eq!(*domain, span, "an edge on part of its arc");
            angles.map(|a| {
                std::array::from_fn(|k| {
                    plane.origin[k] + radius * (a.cos() * plane.x[k] + a.sin() * plane.y[k])
                })
            })
        }
        C::Nurbs(n) => {
            let full = [n.knots[n.order - 2], n.knots[n.points.len() - 1]];
            assert_eq!(full, span, "an edge on part of its NURBS");
            let at = |p: [f64; 4]| [p[0] / p[3], p[1] / p[3], p[2] / p[3]];
            [at(n.points[0]), at(n.points[n.points.len() - 1])]
        }
        other => panic!("an edge written as {other:?}"),
    }
}

#[test]
fn every_edge_runs_between_its_vertices() {
    let (model, _) = curva_3dm::export::export(&sample(), None);
    let mut checked = 0;
    for o in &model.objects {
        let curva_3dm::model::Geometry::Brep(b) = &o.geometry else {
            continue;
        };
        for e in &b.edges {
            let curve = b.curves3[e.curve as usize].as_ref().unwrap();
            let [start, end] = ends(curve, e.proxy_domain);
            for (p, v) in [(start, e.vertices[0]), (end, e.vertices[1])] {
                let q = b.vertices[v as usize].point;
                let gap = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt();
                assert!(gap < 1e-9, "an edge {gap} from its vertex");
            }
            checked += 1;
        }
    }
    assert!(checked > 20);
}

#[test]
fn named_views_and_construction_planes_come_back() {
    use curva_document::{Document, SavedCPlane, SavedView};
    let mut doc = Document::default();
    doc.restore(sample());
    let views = [
        SavedView {
            shows_above: true,
            level: None,
            name: "Corner".to_owned(),
            kind: "Perspective".to_owned(),
            target: [1.0, 2.0, 3.0],
            yaw: -1.0,
            pitch: 0.6,
            distance: 150.0,
            axes: None,
            parallel: false,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
        },
        SavedView {
            shows_above: true,
            level: None,
            name: "Plan".to_owned(),
            kind: "Top".to_owned(),
            target: [10.0, 5.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: 330.0,
            axes: Some([[0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]),
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
        },
        SavedView {
            shows_above: true,
            level: None,
            name: "Elevation".to_owned(),
            kind: "Front".to_owned(),
            target: [0.0, 0.0, 4.0],
            yaw: 0.0,
            pitch: 0.0,
            distance: 80.0,
            axes: Some([[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]),
            parallel: true,
            lens: None,
            style: None,
            hidden_layers: None,
            sun: None,
            locked: false,
            id: 0,
            crop: None,
            folder: None,
            scale: None,
            section_cut: None,
        },
    ];
    for v in &views {
        doc.save_view(v.clone());
    }
    let planes = [
        SavedCPlane {
            name: "Level 2".to_owned(),
            origin: [0.0, 0.0, 3.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
        },
        SavedCPlane {
            name: "Slope".to_owned(),
            origin: [5.0, 0.0, 0.0],
            x: [0.0, 1.0, 0.0],
            y: [-0.6, 0.0, 0.8],
        },
    ];
    for p in &planes {
        doc.save_cplane(p.clone());
    }

    let (model, _) = curva_3dm::export::export_document(&doc, None);
    let bytes = curva_3dm::write::write(&model);
    if let Ok(path) = std::env::var("CURVA_3DM_VIEWS") {
        std::fs::write(path, &bytes).unwrap();
    }
    let (back, report) = curva_3dm::import::open(&curva_3dm::read::read(&bytes).unwrap());
    assert!(report.skipped.is_empty(), "{}", report.summary());

    let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);
    assert_eq!(back.views().len(), views.len());
    for (a, b) in back.views().iter().zip(&views) {
        assert_eq!(a.name, b.name);
        assert_eq!(a.kind, b.kind, "{}", b.name);
        assert_eq!(a.parallel, b.parallel, "{}", b.name);
        assert!(near(&a.target, &b.target), "{}: {:?}", b.name, a.target);
        assert!(
            (a.distance - b.distance).abs() < 1e-9,
            "{}: {}",
            b.name,
            a.distance
        );
        match (a.axes, b.axes) {
            (None, None) => {
                assert!((a.yaw - b.yaw).abs() < 1e-9 && (a.pitch - b.pitch).abs() < 1e-9);
            }
            (Some(x), Some(y)) => {
                for k in 0..3 {
                    assert!(near(&x[k], &y[k]), "{}: {x:?}", b.name);
                }
            }
            other => panic!("{}: {other:?}", b.name),
        }
    }
    assert_eq!(back.cplanes().len(), planes.len());
    for (a, b) in back.cplanes().iter().zip(&planes) {
        assert_eq!(a.name, b.name);
        assert!(
            near(&a.origin, &b.origin) && near(&a.x, &b.x) && near(&a.y, &b.y),
            "{a:?}"
        );
    }
}

#[test]
fn rhinos_own_named_view_comes_in() {
    let path = format!("{}/tests/files/v5_teacup.3dm", env!("CARGO_MANIFEST_DIR"));
    let model = curva_3dm::read::read(&std::fs::read(path).unwrap()).unwrap();
    let (doc, _) = curva_3dm::import::open(&model);
    let view = doc
        .saved_view("Perspective1")
        .expect("the teacup's named view");
    assert!(!view.parallel && view.distance > 0.0);
}

#[test]
fn named_views_and_planes_saved_by_rhino_come_in() {
    let path = format!(
        "{}/tests/files/v7_named_views.3dm",
        env!("CARGO_MANIFEST_DIR")
    );
    let model = curva_3dm::read::read(&std::fs::read(path).unwrap()).unwrap();
    let (doc, report) = curva_3dm::import::open(&model);
    assert!(report.skipped.is_empty(), "{}", report.summary());
    let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9);

    // A flat view looking down: Curva's Top, its zoom from Rhino's frustum height.
    let plan = doc.saved_view("Plan from above").unwrap();
    assert_eq!(plan.kind, "Top");
    assert!(plan.parallel);
    assert!(near(&plan.target, &[50.0, 20.0, 0.0]));
    let axes = plan.axes.unwrap();
    assert!(near(&axes[0], &[0.0, 0.0, -1.0]) && near(&axes[2], &[0.0, 1.0, 0.0]));
    let half = 128.124_939_024_375_66;
    assert!((plan.distance - half / 0.35f64.tan()).abs() < 1e-6);

    // An upright perspective view: yaw and pitch, from the same eye.
    let bird = doc.saved_view("Bird's eye").unwrap();
    assert_eq!(bird.kind, "Perspective");
    assert!(bird.axes.is_none() && !bird.parallel);
    let eye: Vec<f64> = (0..3)
        .map(|k| {
            let (cp, sp) = (bird.pitch.cos(), bird.pitch.sin());
            bird.target[k] + bird.distance * [cp * bird.yaw.cos(), cp * bird.yaw.sin(), sp][k]
        })
        .collect();
    assert!(near(&eye, &[300.0, -400.0, 250.0]), "{eye:?}");

    let level = doc.saved_cplane("Level 1").unwrap();
    assert!(near(&level.origin, &[0.0, 0.0, 3000.0]));
    let wall = doc.saved_cplane("Wall A").unwrap();
    assert!(near(&wall.y, &[0.0, 0.0, 1.0]));
}

#[test]
fn dots_come_back_with_their_words_height_and_font() {
    use curva_document::annotation::{Annotation, Dot};
    let mut state = State::default();
    let dot = Dot {
        at: [1.0, 2.0, 3.0],
        content: "Room 101".to_owned(),
        secondary: "Storage".to_owned(),
        height: 14.0,
        font: Some("Arial".to_owned()),
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Dot(dot.clone())), 0).into());
    state.next_id = 1;
    let back = round_trip(&state);
    assert_eq!(back.objects.len(), 1);
    assert_eq!(
        back.objects[0].shape,
        Shape::Annotation(Annotation::Dot(dot))
    );
}

#[test]
fn hatches_come_back_with_their_pattern_scale_and_holes() {
    use curva_document::annotation::{Annotation, Hatch};
    let mut state = State::default();
    let outline = Curve::polyline(
        vec![
            [0.0, 0.0, 5.0],
            [100.0, 0.0, 5.0],
            [100.0, 50.0, 5.0],
            [0.0, 50.0, 5.0],
        ],
        true,
    )
    .unwrap();
    let hole = Curve::circle([50.0, 25.0, 5.0], 10.0).unwrap();
    let hatch = |pattern: &str| Hatch {
        loops: vec![outline.clone(), hole.clone()],
        pattern: pattern.to_owned(),
        scale: 2.5,
        rotation: 0.4,
        base: [0.0, 0.0, 5.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Hatch(hatch("ANSI31"))), 0).into());
    state
        .objects
        .push(object(1, Shape::Annotation(Annotation::Hatch(hatch("Solid"))), 0).into());
    state.next_id = 2;
    let back = round_trip(&state);
    let hatches: Vec<Hatch> = back
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Hatch(h)) => Some(h.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(hatches.len(), 2);
    assert_eq!(hatches[0].pattern, "ANSI31");
    assert!(
        (hatches[0].scale - 2.5).abs() < 1e-9,
        "{}",
        hatches[0].scale
    );
    assert!((hatches[0].rotation - 0.4).abs() < 1e-12);
    assert_eq!(hatches[0].loops.len(), 2, "the hole stays");
    // The hole comes back as the same circle (as an exact NURBS circle).
    for p in hatches[0].loops[1].sample().unwrap() {
        let r = ((p[0] - 50.0).powi(2) + (p[1] - 25.0).powi(2)).sqrt();
        assert!(
            (r - 10.0).abs() < 1e-9 && (p[2] - 5.0).abs() < 1e-9,
            "{p:?}"
        );
    }
    assert!(
        hatches[0].loops[0]
            .sample()
            .unwrap()
            .iter()
            .all(|p| (p[2] - 5.0).abs() < 1e-9),
        "at its height"
    );
    assert_eq!(hatches[1].pattern, "Solid");
}

#[test]
fn a_circular_hatch_loop_comes_back_as_a_circle() {
    use curva_document::annotation::{Annotation, Hatch};
    let mut state = State::default();
    let hatch = Hatch {
        loops: vec![Curve::circle([50.0, 25.0, 5.0], 10.0).unwrap()],
        pattern: "Solid".to_owned(),
        scale: 1.0,
        rotation: 0.0,
        base: [0.0, 0.0, 5.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Hatch(hatch)), 0).into());
    state.next_id = 1;
    let back = round_trip(&state);
    let loops: Vec<Curve> = back
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Hatch(h)) => Some(h.loops.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(loops.len(), 1);
    // Written as an arc and read back as the same circle, not as a spline through its points.
    let Curve::Circle { centre, radius, .. } = &loops[0] else {
        panic!("the circle came back as {:?}", loops[0]);
    };
    assert!((*radius - 10.0).abs() < 1e-9, "{radius}");
    assert!((centre[0] - 50.0).abs() < 1e-9, "{centre:?}");
    assert!((centre[1] - 25.0).abs() < 1e-9, "{centre:?}");
    assert!((centre[2] - 5.0).abs() < 1e-9, "{centre:?}");
}

#[test]
fn notes_come_back_with_their_words_height_alignment_and_place() {
    use curva_document::annotation::{Annotation, Text, TextAlign};
    let mut state = State::default();
    let (s, c) = 0.5_f64.sin_cos();
    let note = |words: &str, height: f64, align: TextAlign, origin: [f64; 3]| Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        content: words.to_owned(),
        origin,
        x: [c, s, 0.0],
        y: [-s, c, 0.0],
        height,
        font: None,
        align,
        style: 0,
    };
    let notes = [
        note("Hall", 3.5, TextAlign::Left, [10.0, 20.0, 0.0]),
        note(
            "Ground floor\nPlan",
            5.0,
            TextAlign::Centre,
            [50.0, 0.0, 2.0],
        ),
        note("%<PageName()>%", 3.5, TextAlign::Right, [0.0, -30.0, 0.0]),
    ];
    for (i, n) in notes.iter().enumerate() {
        state
            .objects
            .push(object(i as u64, Shape::Annotation(Annotation::Text(n.clone())), 0).into());
    }
    state.next_id = 3;
    let back = round_trip(&state);
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
    for (o, wanted) in back.objects.iter().zip(&notes) {
        let Shape::Annotation(Annotation::Text(t)) = &o.shape else {
            panic!("not a note");
        };
        assert_eq!(t.content, wanted.content);
        assert!((t.height - wanted.height).abs() < 1e-12);
        assert_eq!(t.align, wanted.align);
        assert!(near(t.origin, wanted.origin), "{:?}", t.origin);
        assert!(near(t.x, wanted.x) && near(t.y, wanted.y));
    }
}

#[test]
fn linear_dimensions_come_back_measuring_the_same() {
    use curva_document::annotation::{Annotation, Dimension, DimensionKind};
    let mut state = State::default();
    let dim = |kind, second: [f64; 3], text: Option<&str>| Dimension {
        kind,
        first: [10.0, 10.0, 0.0],
        second,
        line: [20.0, 40.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: text.map(str::to_owned),
        text_offset: None,
    };
    let dims = [
        dim(DimensionKind::Horizontal, [60.0, 30.0, 0.0], None),
        dim(DimensionKind::Vertical, [60.0, 30.0, 0.0], None),
        dim(DimensionKind::Aligned, [60.0, 30.0, 0.0], Some("<> clear")),
        dim(DimensionKind::Rotated(0.3), [60.0, 30.0, 0.0], None),
    ];
    for (i, d) in dims.iter().enumerate() {
        state.objects.push(
            object(
                i as u64,
                Shape::Annotation(Annotation::Dimension(d.clone())),
                0,
            )
            .into(),
        );
    }
    state.next_id = 4;
    let back = round_trip(&state);
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
    for (o, wanted) in back.objects.iter().zip(&dims) {
        let Shape::Annotation(Annotation::Dimension(d)) = &o.shape else {
            panic!("not a dimension");
        };
        assert!(
            (d.value() - wanted.value()).abs() < 1e-9,
            "{:?}",
            wanted.kind
        );
        assert!(near(d.first, wanted.first) && near(d.second, wanted.second));
        assert_eq!(d.text, wanted.text);
        // The dimension line passes the same distance from the measured points.
        let side = |x: &Dimension| {
            let dir = x.direction();
            let v: Vec<f64> = (0..3).map(|k| x.line[k] - x.first[k]).collect();
            let across = [-dir[1], dir[0], 0.0];
            (0..3).map(|k| v[k] * across[k]).sum::<f64>()
        };
        assert!((side(d) - side(wanted)).abs() < 1e-9, "{:?}", wanted.kind);
    }
}

#[test]
fn radial_and_angle_dimensions_and_leaders_come_back() {
    use curva_document::annotation::{AngleDimension, Annotation, Leader, RadialDimension};
    let mut state = State::default();
    let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let radial = |diameter| RadialDimension {
        diameter,
        centre: [10.0, 10.0, 0.0],
        on_curve: [13.0, 14.0, 0.0],
        text_at: [20.0, 25.0, 0.0],
        x,
        y,
        style: 0,
        text: None,
    };
    let angle = AngleDimension {
        apex: [0.0, 0.0, 0.0],
        first: [10.0, 0.0, 0.0],
        second: [0.0, 5.0, 0.0],
        arc_at: [3.0, 3.0, 0.0],
        x,
        y,
        style: 0,
        text: Some("<> min".to_owned()),
    };
    let leader = Leader {
        points: vec![[0.0, 0.0, 0.0], [10.0, 10.0, 0.0], [20.0, 10.0, 0.0]],
        content: "Oak floor\nOiled".to_owned(),
        x,
        y,
        landing: true,
        style: 0,
    };
    let shapes = [
        Annotation::Radial(radial(false)),
        Annotation::Radial(radial(true)),
        Annotation::Angle(angle.clone()),
        Annotation::Leader(leader.clone()),
    ];
    for (i, a) in shapes.iter().enumerate() {
        state
            .objects
            .push(object(i as u64, Shape::Annotation(a.clone()), 0).into());
    }
    state.next_id = 4;
    let back = round_trip(&state);
    let near = |a: [f64; 3], b: [f64; 3]| (0..3).all(|i| (a[i] - b[i]).abs() < 1e-9);
    let got: Vec<&Annotation> = back
        .objects
        .iter()
        .map(|o| match &o.shape {
            Shape::Annotation(a) => a,
            _ => panic!("not annotation"),
        })
        .collect();
    for (a, wanted) in got.iter().zip(&shapes) {
        match (a, wanted) {
            (Annotation::Radial(a), Annotation::Radial(w)) => {
                assert_eq!(a.diameter, w.diameter);
                assert!((a.value() - w.value()).abs() < 1e-9);
                assert!(near(a.on_curve, w.on_curve) && near(a.text_at, w.text_at));
                assert_eq!(a.text, w.text);
            }
            (Annotation::Angle(a), Annotation::Angle(w)) => {
                assert!(
                    (a.value() - w.value()).abs() < 1e-9,
                    "{} {}",
                    a.value(),
                    w.value()
                );
                assert!(near(a.first, w.first) && near(a.second, w.second));
                assert!(near(a.arc_at, w.arc_at));
                assert_eq!(a.text, w.text);
            }
            (Annotation::Leader(a), Annotation::Leader(w)) => {
                assert_eq!(a.content, w.content);
                assert_eq!(a.points.len(), w.points.len());
                for (p, q) in a.points.iter().zip(&w.points) {
                    assert!(near(*p, *q));
                }
            }
            _ => panic!("came back as another kind"),
        }
    }
}

#[test]
fn dimensions_go_out_as_rhino_keeps_them() {
    use curva_3dm::model::{Geometry, SOLID_TRIANGLE};
    use curva_document::annotation::{
        AngleDimension, Annotation, Dimension, DimensionKind, RadialDimension,
    };
    // Rhino 8 found no arrowheads on Curva's dimensions (their style named a block of the
    // user's), angles to no places, and no mark on radii (#1045).
    let mut state = State::default();
    let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    let radial = |diameter, text: Option<&str>| RadialDimension {
        diameter,
        centre: [20.0, 0.0, 0.0],
        on_curve: [22.0, 0.0, 0.0],
        text_at: [25.0, 3.0, 0.0],
        x,
        y,
        style: 0,
        text: text.map(str::to_owned),
    };
    let shapes = [
        Annotation::Dimension(Dimension {
            kind: DimensionKind::Horizontal,
            first: [0.0, 0.0, 0.0],
            second: [10.0, 0.0, 0.0],
            line: [5.0, -3.0, 0.0],
            x,
            y,
            style: 0,
            text: None,
            text_offset: None,
        }),
        Annotation::Radial(radial(false, None)),
        Annotation::Radial(radial(true, None)),
        Annotation::Radial(radial(false, Some("Hole <>"))),
        Annotation::Angle(AngleDimension {
            apex: [40.0, 0.0, 0.0],
            first: [50.0, 0.0, 0.0],
            second: [40.0, 10.0, 0.0],
            arc_at: [45.0, 5.0, 0.0],
            x,
            y,
            style: 0,
            text: None,
        }),
    ];
    for (i, a) in shapes.iter().enumerate() {
        state
            .objects
            .push(object(i as u64, Shape::Annotation(a.clone()), 0).into());
    }
    state.next_id = shapes.len() as u64;
    // Rhino's text for each, `<>` standing for the value, and the text as Curva shows it.
    let wanted = [
        ("<>", "10.00"),
        ("R<>", "R2.00"),
        ("Ø<>", "Ø4.00"),
        ("Hole R<>", "Hole R2.00"),
        ("<>", "90.00°"),
    ];
    let (model, report) = curva_3dm::export::export(&state, None);
    assert!(report.skipped.is_empty(), "{}", report.summary());
    let bytes = curva_3dm::write::write(&model);
    // For opening in Rhino by hand.
    if let Ok(path) = std::env::var("CURVA_3DM_SAMPLE") {
        std::fs::write(path, &bytes).unwrap();
    }
    let back = curva_3dm::read::read(&bytes).unwrap();
    for m in [&model, &back] {
        assert!(!m.dim_styles.is_empty());
        for s in &m.dim_styles {
            assert_eq!(s.arrows, [SOLID_TRIANGLE; 3], "{}", s.name);
            assert_eq!(s.angle_resolution, s.length_resolution, "{}", s.name);
        }
        let texts: Vec<(&str, &str)> = m
            .objects
            .iter()
            .map(|o| match &o.geometry {
                Geometry::Dimension(d) => (d.text.as_str(), d.shown.as_str()),
                Geometry::Radial(d) => (d.text.as_str(), d.shown.as_str()),
                Geometry::Angular(d) => (d.text.as_str(), d.shown.as_str()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(texts, wanted);
    }
    // Back in Curva, a radius's text is its own again.
    let (doc, _) = curva_3dm::import::open(&back);
    let typed: Vec<Option<&str>> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Radial(r)) => Some(r.text.as_deref()),
            _ => None,
        })
        .collect();
    assert_eq!(typed, [None, None, Some("Hole <>")]);
}

#[test]
fn layouts_come_back_with_their_details_and_sheet_drawing() {
    use curva_document::layouts::{Detail, Layout, PaperUnit};
    let mut state = State::default();
    let on_sheet = |id: u64, curve: Curve, space: Option<u64>| {
        let mut o = object(id, Shape::Curve(curve), 0);
        o.space = space;
        o
    };
    let frame = Curve::polyline(
        vec![
            [20.0, 20.0, 0.0],
            [220.0, 20.0, 0.0],
            [220.0, 170.0, 0.0],
            [20.0, 170.0, 0.0],
        ],
        true,
    )
    .unwrap();
    let note = Curve::line([250.0, 20.0, 0.0], [400.0, 20.0, 0.0]).unwrap();
    // An imperial sheet too: its drawing goes out in millimetres and comes back in them.
    let small = Curve::line([1.0, 1.0, 0.0], [2.0, 1.0, 0.0]).unwrap();
    state.objects.push(
        on_sheet(
            0,
            Curve::line([0.0; 3], [10_000.0, 0.0, 0.0]).unwrap(),
            None,
        )
        .into(),
    );
    state.objects.push(on_sheet(1, frame, Some(0)).into());
    state.objects.push(on_sheet(2, note, Some(0)).into());
    state.objects.push(on_sheet(3, small, Some(1)).into());
    state.next_id = 4;
    let detail = Detail {
        frame: 1,
        projection: "Top".to_owned(),
        target: [5000.0, 0.0, 0.0],
        distance: 100.0,
        scale: Some(0.02),
        display: "Wireframe".to_owned(),
        locked: false,
        hidden_layers: Vec::new(),
        look: None,
    };
    state.layouts = vec![
        Layout {
            id: 0,
            name: "Plan".to_owned(),
            size: [420.0, 297.0],
            unit: PaperUnit::Millimetres,
            details: vec![detail],
            user_text: Default::default(),
            revisions: Vec::new(),
        },
        Layout {
            id: 1,
            name: "Notes".to_owned(),
            size: [17.0, 11.0],
            unit: PaperUnit::Inches,
            details: Vec::new(),
            user_text: Default::default(),
            revisions: Vec::new(),
        },
    ];
    state.next_layout = 2;
    // Every flat view comes back as itself (#478: Back and Left came in as perspectives).
    for key in ["Bottom", "Front", "Back", "Right", "Left"] {
        let mut turned = state.clone();
        turned.layouts[0].details[0].projection = key.to_owned();
        assert_eq!(round_trip(&turned).layouts[0].details[0].projection, key);
    }
    // A detail turned another way comes back looking that way (#873), flat or in perspective.
    let isometric = [-1.0, 1.0, -1.0];
    for (scale, lens) in [(Some(0.02), None), (None, Some(35.0))] {
        let mut turned = state.clone();
        let detail = &mut turned.layouts[0].details[0];
        detail.projection = "Perspective".to_owned();
        detail.scale = scale;
        detail.look = curva_document::layouts::DetailLook::new(isometric, [0.0, 0.0, 1.0], lens);
        let (sent, back) = (detail.clone(), round_trip(&turned));
        let back = &back.layouts[0].details[0];
        let (was, is) = (sent.look.unwrap(), back.look.unwrap());
        assert!(curva_kernel::gap(was.direction, is.direction) < 1e-9);
        assert!(curva_kernel::gap(was.up, is.up) < 1e-9);
        assert!(curva_kernel::gap(sent.target, back.target) < 1e-6);
        match (scale, lens) {
            (Some(scale), _) => assert!((back.scale.unwrap() - scale).abs() < 1e-12),
            (None, lens) => {
                assert!(back.scale.is_none());
                assert!((is.lens.unwrap() - lens.unwrap()).abs() < 1e-9);
                assert!((back.distance - 100.0).abs() < 1e-6, "{}", back.distance);
            }
        }
    }
    // Rhino keeps page units per model unit (#478): 1:50 is 0.02 in millimetres, 20 in metres.
    let ratio_written = |state: &State| {
        let (model, _) = curva_3dm::export::export(state, None);
        model
            .objects
            .iter()
            .find_map(|o| match &o.geometry {
                curva_3dm::model::Geometry::Detail(d) => Some(d.ratio),
                _ => None,
            })
            .unwrap()
    };
    assert!((ratio_written(&state) - 0.02).abs() < 1e-12);
    let mut metres = state.clone();
    metres.unit = curva_document::Unit::Metres;
    assert!((ratio_written(&metres) - 20.0).abs() < 1e-9);
    let scale_back = round_trip(&metres).layouts[0].details[0].scale.unwrap();
    assert!((scale_back - 0.02).abs() < 1e-12, "{scale_back}");
    let back = round_trip(&state);
    assert_eq!(back.layouts.len(), 2);
    let plan = &back.layouts[0];
    assert_eq!((plan.name.as_str(), plan.size), ("Plan", [420.0, 297.0]));
    let d = &plan.details[0];
    assert_eq!(d.projection, "Top");
    assert!((d.scale.unwrap() - 0.02).abs() < 1e-12);
    assert!((d.target[0] - 5000.0).abs() < 1e-9);
    let frame = back.objects.iter().find(|o| o.id == d.frame).unwrap();
    assert_eq!(frame.space, Some(plan.id));
    let (low, high) = frame.shape.bounds().unwrap();
    assert!((low[0] - 20.0).abs() < 1e-9 && (high[0] - 220.0).abs() < 1e-9);
    let notes = &back.layouts[1];
    assert_eq!(notes.size, [17.0 * 25.4, 11.0 * 25.4], "in millimetres");
    let small = back
        .objects
        .iter()
        .find(|o| o.space == Some(notes.id))
        .unwrap();
    assert!((small.curve().unwrap().length().unwrap() - 25.4).abs() < 1e-9);
    assert_eq!(
        back.objects.iter().filter(|o| o.space.is_none()).count(),
        1,
        "the model's line stays in the model"
    );
}

#[test]
fn arc_length_dimensions_go_out_as_their_plain_drawing() {
    use curva_document::annotation::{Annotation, ArcLengthDimension};
    let mut state = State::default();
    let dimension = ArcLengthDimension {
        centre: [0.0; 3],
        start: [10.0, 0.0, 0.0],
        end: [0.0, 10.0, 0.0],
        arc_at: [10.0, 10.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: None,
        partial: false,
        leader: false,
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::ArcLength(dimension)), 0).into());
    state.next_id = 1;
    let back = round_trip(&state);
    // Rhino has no arc length dimension: its lines, two arrowheads and its value, grouped.
    let lines = back
        .objects
        .iter()
        .filter(|o| matches!(o.shape, Shape::Curve(_)))
        .count();
    let heads = back
        .objects
        .iter()
        .filter(|o| matches!(o.shape, Shape::Annotation(Annotation::Hatch(_))))
        .count();
    let words: Vec<String> = back
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
            _ => None,
        })
        .collect();
    assert!(lines > 32, "{lines}");
    assert_eq!(heads, 2);
    assert_eq!(words, vec!["15.71".to_owned()]);
    let group = back.objects[0].group;
    assert!(group.is_some() && back.objects.iter().all(|o| o.group == group));
}

#[test]
fn scale_bars_and_tables_go_out_as_their_plain_drawing() {
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::layouts::{Detail, Layout, PaperUnit};
    use curva_document::sheet::{ScaleBar, Table, TableKind};
    let mut state = State::default();
    let place = Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        content: String::new(),
        origin: [250.0, 100.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 2.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    };
    let frame = Curve::polyline(
        vec![
            [20.0, 20.0, 0.0],
            [220.0, 20.0, 0.0],
            [220.0, 170.0, 0.0],
            [20.0, 170.0, 0.0],
        ],
        true,
    )
    .unwrap();
    let mut on = |id: u64, shape: Shape| {
        let mut o = object(id, shape, 0);
        o.space = Some(0);
        state.objects.push(o.into());
    };
    on(0, Shape::Curve(frame));
    on(
        1,
        Shape::Annotation(Annotation::ScaleBar(ScaleBar {
            at: place.clone(),
            detail: 0,
            length: None,
            divisions: 0,
        })),
    );
    on(
        2,
        Shape::Annotation(Annotation::Table(Table {
            at: Text {
                origin: [250.0, 280.0, 0.0],
                ..place
            },
            kind: TableKind::SheetIndex,
            headings: vec![
                "No.".into(),
                "Sheet".into(),
                "Title".into(),
                "Scale".into(),
                "Date".into(),
            ],
            title: None,
            width: None,
            unnamed: None,
        })),
    );
    state.next_id = 3;
    state.layouts = vec![Layout {
        id: 0,
        name: "Plan".to_owned(),
        size: [420.0, 297.0],
        unit: PaperUnit::Millimetres,
        details: vec![Detail {
            frame: 0,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(0.02),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }],
        user_text: Default::default(),
        revisions: Vec::new(),
    }];
    state.next_layout = 1;
    let back = round_trip(&state);
    let on_sheet: Vec<_> = back.objects.iter().filter(|o| o.space == Some(0)).collect();
    let texts: Vec<String> = on_sheet
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
            _ => None,
        })
        .collect();
    // The bar's numbers and scale, the index's headings and its one sheet.
    for wanted in ["0", "2 m", "1:50", "No.", "Sheet", "1", "Plan"] {
        assert!(texts.iter().any(|t| t == wanted), "{wanted} in {texts:?}");
    }
    let solid = on_sheet
        .iter()
        .filter(
            |o| matches!(&o.shape, Shape::Annotation(Annotation::Hatch(h)) if h.pattern == "Solid"),
        )
        .count();
    assert!(solid >= 2, "the bar's filled blocks");
    assert!(
        on_sheet
            .iter()
            .any(|o| matches!(o.shape, Shape::Curve(_)) && o.group.is_some())
    );
}

#[test]
fn fields_rhino_works_out_stay_fields_and_their_text_comes_along() {
    use curva_document::annotation::{Annotation, Text, TextAlign};
    let mut state = State::default();
    state
        .document_text
        .insert("Project".to_owned(), "Harbour Library".to_owned());
    state
        .document_text
        .insert("Client".to_owned(), "City of Porto".to_owned());
    state.notes = "Issued for planning\nSecond line".to_owned();
    let note = Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        content: "%<DocumentText(\"Project\")>% / %<PageName()>% / %<Notes()>%".to_owned(),
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 2.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Text(note)), 0).into());
    state.next_id = 1;
    let back = round_trip(&state);
    let Shape::Annotation(Annotation::Text(t)) = &back.objects[0].shape else {
        panic!("not a note");
    };
    // Rhino works these out itself from the file's document text and notes.
    assert_eq!(
        t.content,
        "%<DocumentText(\"Project\")>% / %<PageName()>% / %<Notes()>%"
    );
    assert_eq!(back.document_text, state.document_text);
    assert_eq!(back.notes, state.notes);
}

#[test]
fn layout_user_text_and_its_fields_come_back() {
    use curva_document::annotation::{Annotation, Text, TextAlign};
    use curva_document::layouts::{Layout, PaperUnit};
    let mut state = State::default();
    for id in [0, 1] {
        state.layouts.push(Layout {
            id,
            name: format!("Sheet {id}"),
            size: [420.0, 297.0],
            unit: PaperUnit::Millimetres,
            details: Vec::new(),
            user_text: [("Revision".to_owned(), format!("R{id}"))].into(),
            revisions: Vec::new(),
        });
    }
    state.next_layout = 2;
    let note = |content: &str| Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        content: content.to_owned(),
        origin: [10.0, 10.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 2.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    };
    let mut on_first = object(
        0,
        Shape::Annotation(Annotation::Text(note(
            "%<LayoutUserText(\"Revision\")>% of %<LayoutUserText(\"1\",\"Revision\")>%",
        ))),
        0,
    );
    on_first.space = Some(0);
    state.objects.push(on_first.into());
    state.next_id = 1;
    let back = round_trip(&state);
    assert_eq!(back.layouts.len(), 2);
    for (sheet, was) in back.layouts.iter().zip(&state.layouts) {
        assert_eq!(sheet.user_text, was.user_text);
    }
    let o = &back.objects[0];
    let Shape::Annotation(Annotation::Text(t)) = &o.shape else {
        panic!("not a note");
    };
    let second = back.layouts[1].id;
    assert_eq!(
        t.content,
        format!(
            "%<LayoutUserText(\"Revision\")>% of %<LayoutUserText(\"{second}\",\"Revision\")>%"
        )
    );
    let shown = curva_document::fields::resolve(
        &t.content,
        &back,
        o.space,
        &curva_document::fields::FieldContext::default(),
    );
    assert_eq!(shown, "R0 of R1");
}

#[test]
fn fields_measuring_an_object_go_out_naming_it_as_rhino_does_and_come_back() {
    use curva_document::annotation::{Annotation, Leader, Text, TextAlign};
    let mut state = State::default();
    let mut square = object(
        3,
        Shape::Curve(
            Curve::polyline(
                vec![
                    [0.0; 3],
                    [20.0, 0.0, 0.0],
                    [20.0, 20.0, 0.0],
                    [0.0, 20.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        ),
        0,
    );
    square.name = "Room".to_owned();
    let note = Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        content: "Edge %<CurveLength(\"3\")>% m, twice %<CurveLength(\"3\")*2>%".to_owned(),
        origin: [30.0, 0.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 2.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    };
    let leader = Leader {
        points: vec![[10.0, 10.0, 0.0], [30.0, 30.0, 0.0]],
        content: "%<Area(\"3\")>%".to_owned(),
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        landing: false,
        style: 0,
    };
    // The notes come before the curve they measure, as a file may hold them.
    state
        .objects
        .push(object(1, Shape::Annotation(Annotation::Text(note)), 0).into());
    state
        .objects
        .push(object(2, Shape::Annotation(Annotation::Leader(leader)), 0).into());
    state.objects.push(square.into());
    state.next_id = 4;

    // Going out, the fields name the curve by its Rhino id.
    let (model, _) = curva_3dm::export::export(&state, None);
    let room = model
        .objects
        .iter()
        .find(|o| o.attributes.name == "Room")
        .unwrap()
        .attributes
        .id
        .text();
    let words: Vec<String> = model
        .objects
        .iter()
        .filter_map(|o| match &o.geometry {
            curva_3dm::model::Geometry::Text(t) => Some(t.rich.clone()),
            curva_3dm::model::Geometry::Leader(l) => Some(l.rich.clone()),
            _ => None,
        })
        .collect();
    let edge = format!("%<CurveLength(\"{room}\")>% m, twice %<CurveLength(\"{room}\")*2>%");
    assert!(words.iter().any(|w| w.contains(&edge)), "{words:?}");
    let area = format!("%<Area(\"{room}\")>%");
    assert!(words.iter().any(|w| w.contains(&area)), "{words:?}");

    // Coming back, they name it by Curva's number again, whatever it is now.
    let back = round_trip(&state);
    let room = back.objects.iter().find(|o| o.name == "Room").unwrap().id;
    let contents: Vec<String> = back
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Text(t)) => Some(t.content.clone()),
            Shape::Annotation(Annotation::Leader(l)) => Some(l.content.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        contents,
        vec![
            format!("Edge %<CurveLength(\"{room}\")>% m, twice %<CurveLength(\"{room}\")*2>%"),
            format!("%<Area(\"{room}\")>%"),
        ]
    );
}

#[test]
fn fields_only_curva_can_work_out_go_out_worked_out() {
    use curva_document::annotation::{Annotation, Text, TextAlign};
    let mut state = State::default();
    let mut wall = object(
        0,
        Shape::Curve(Curve::line([0.0; 3], [5000.0, 0.0, 0.0]).unwrap()),
        0,
    );
    wall.name = "North wall".to_owned();
    state.objects.push(wall.into());
    let note = Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        // An object named by Curva's number, which Rhino cannot follow, beside Rhino's own field.
        content: "%<ObjectName(\"0\")>% / %<PageName()>%".to_owned(),
        origin: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 2.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    };
    state
        .objects
        .push(object(1, Shape::Annotation(Annotation::Text(note)), 0).into());
    state.next_id = 2;
    let back = round_trip(&state);
    let Shape::Annotation(Annotation::Text(t)) = &back.objects[1].shape else {
        panic!("not a note");
    };
    assert_eq!(t.content, "North wall / %<PageName()>%");
}

#[test]
fn linetypes_come_back_on_layers_and_objects() {
    let mut state = State {
        layers: vec![
            Layer {
                linetype: Linetype::Hidden,
                ..layer(0, "Hidden lines", [0.5, 0.5, 0.5])
            },
            Layer {
                linetype: Linetype::Center,
                ..layer(1, "Axes", [0.0, 0.0, 1.0])
            },
            layer(2, "Plain", [0.0, 0.0, 0.0]),
        ],
        ..State::default()
    };
    let line = |y: f64| Shape::Curve(Curve::line([0.0, y, 0.0], [100.0, y, 0.0]).unwrap());
    state.objects.push(object(0, line(0.0), 0).into());
    state.objects.push(
        Object {
            linetype: Linetype::Border,
            ..object(1, line(10.0), 1)
        }
        .into(),
    );
    state.objects.push(
        Object {
            linetype: Linetype::Continuous,
            ..object(2, line(20.0), 0)
        }
        .into(),
    );
    state.next_id = 3;
    state.next_layer = 3;
    let (model, _) = curva_3dm::export::export(&state, None);
    let names: Vec<&str> = model.linetypes.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Hidden", "Center", "Border"], "only the ones used");
    assert_eq!(
        model.linetypes[0].segments,
        [(1.5, true), (1.0, false)],
        "Curva's pattern"
    );
    let back = round_trip(&state);
    let by_name = |n: &str| back.layers.iter().find(|l| l.name == n).unwrap().linetype;
    assert_eq!(by_name("Hidden lines"), Linetype::Hidden);
    assert_eq!(by_name("Axes"), Linetype::Center);
    assert_eq!(by_name("Plain"), Linetype::Continuous);
    let kinds: Vec<Linetype> = back.objects.iter().map(|o| o.linetype).collect();
    assert_eq!(
        kinds,
        [Linetype::ByLayer, Linetype::Border, Linetype::Continuous]
    );
}

#[test]
fn object_colours_and_the_documents_own_linetypes_come_back() {
    let mut state = State {
        layers: vec![layer(0, "Walls", [0.5, 0.5, 0.5])],
        ..State::default()
    };
    let wall = state.add_linetype("Wall dash", &[8.0, 2.0, 1.0, 2.0]);
    state.layers[0].linetype = wall;
    let line = |y: f64| Shape::Curve(Curve::line([0.0, y, 0.0], [100.0, y, 0.0]).unwrap());
    state.objects.push(
        Object {
            colour: Some([1.0, 0.0, 0.0]),
            ..object(0, line(0.0), 0)
        }
        .into(),
    );
    state.objects.push(
        Object {
            linetype: wall,
            ..object(1, line(10.0), 0)
        }
        .into(),
    );
    state.next_id = 2;
    state.next_layer = 1;
    let back = round_trip(&state);
    assert_eq!(back.objects[0].colour, Some([1.0, 0.0, 0.0]));
    assert_eq!(back.objects[1].colour, None, "by layer");
    let wall_back = back.linetype_named("Wall dash").expect("the linetype");
    assert_eq!(back.linetype_pattern(wall_back), [8.0, 2.0, 1.0, 2.0]);
    assert_eq!(back.layers[0].linetype, wall_back);
    assert_eq!(back.objects[1].linetype, wall_back);
}

#[test]
fn annotation_styles_go_out_and_come_back_with_their_looks() {
    use curva_document::annotation::{
        Annotation, AnnotationStyle, Dimension, DimensionKind, Text, TextAlign, standard_styles,
    };
    // Sizes as the style gives them on paper, as before the drawing scale; the scale has its own tests.
    let mut state = State {
        annotation_scale: 1.0,
        ..State::default()
    };
    let mut styles = standard_styles(false);
    styles.push(AnnotationStyle {
        id: 40,
        name: "Plans".to_owned(),
        font: Some("Arial".to_owned()),
        text_height: 3.5,
        imperial: false,
        arrow_size: Some(2.0),
        extension_offset: Some(1.0),
        extension_extension: Some(1.5),
        text_gap: Some(0.8),
        linear_resolution: Some(1),
    });
    state.annotation_styles = styles;
    let dimension = Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0; 3],
        second: [5000.0, 0.0, 0.0],
        line: [0.0, 800.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 40,
        text: None,
        text_offset: None,
    };
    let note = |height: f64, align| Text {
        columns: Vec::new(),
        heading_rows: 0,
        total_rows: 0,
        content: "Kitchen".to_owned(),
        origin: [0.0, 2000.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height,
        font: None,
        align,
        style: 40,
    };
    let shapes = [
        Shape::Annotation(Annotation::Dimension(dimension)),
        Shape::Annotation(Annotation::Text(note(3.5, TextAlign::Left))),
        Shape::Annotation(Annotation::Text(note(7.0, TextAlign::Centre))),
    ];
    for (i, shape) in shapes.into_iter().enumerate() {
        state.objects.push(object(i as u64, shape, 0).into());
    }
    state.next_id = 3;
    let (model, _) = curva_3dm::export::export(&state, None);
    let plans = model
        .dim_styles
        .iter()
        .find(|s| s.name == "Plans")
        .expect("the style under its own name");
    assert_eq!(plans.font.as_deref(), Some("Arial"));
    assert_eq!(
        (
            plans.arrow_size,
            plans.extension_offset,
            plans.extension_extension
        ),
        (2.0, 1.0, 1.5)
    );
    assert_eq!((plans.text_gap, plans.length_resolution), (0.8, 1));
    // The note of another height and alignment overrides them in the style, as Rhino's notes do,
    // rather than getting a style of its own.
    assert_eq!(
        model
            .dim_styles
            .iter()
            .filter(|s| s.name.starts_with("Plans"))
            .count(),
        1
    );
    let owns: Vec<Option<(f64, u32)>> = model
        .objects
        .iter()
        .filter_map(|o| match &o.geometry {
            curva_3dm::model::Geometry::Text(t) => {
                assert_eq!(t.style, plans.id);
                Some(t.own.as_ref().map(|s| (s.text_height, s.h_align)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(owns, [None, Some((7.0, 1))]);
    let back = round_trip(&state);
    let held: Vec<&AnnotationStyle> = back
        .annotation_styles
        .iter()
        .filter(|s| s.name == "Plans")
        .collect();
    assert_eq!(
        held.len(),
        1,
        "one style, the note's own folded back into it"
    );
    let style = held[0];
    assert_eq!(style.font.as_deref(), Some("Arial"));
    assert_eq!(style.text_height, 3.5);
    assert_eq!(style.arrow_size, Some(2.0));
    assert_eq!(style.extension_offset, Some(1.0));
    assert_eq!(style.extension_extension, Some(1.5));
    assert_eq!(style.text_gap, Some(0.8));
    assert_eq!(style.linear_resolution, Some(1));
    for o in &back.objects {
        let Shape::Annotation(a) = &o.shape else {
            panic!("annotation");
        };
        assert_eq!(a.style(), style.id, "everything names the style");
    }
}

#[test]
fn details_keep_their_display_mode_and_lock() {
    use curva_document::layouts::{Detail, Layout, PaperUnit};
    let mut state = State::default();
    let frame = |x: f64| {
        Curve::polyline(
            vec![
                [x, 20.0, 0.0],
                [x + 150.0, 20.0, 0.0],
                [x + 150.0, 170.0, 0.0],
                [x, 170.0, 0.0],
            ],
            true,
        )
        .unwrap()
    };
    for (id, x) in [(0, 20.0), (1, 200.0)] {
        let mut o = object(id, Shape::Curve(frame(x)), 0);
        o.space = Some(0);
        state.objects.push(o.into());
    }
    state.next_id = 2;
    let detail = |frame: u64, display: &str, locked: bool| Detail {
        frame,
        projection: "Top".to_owned(),
        target: [0.0; 3],
        distance: 100.0,
        scale: Some(0.01),
        display: display.to_owned(),
        locked,
        hidden_layers: Vec::new(),
        look: None,
    };
    state.layouts = vec![Layout {
        id: 0,
        name: "Plan".to_owned(),
        size: [420.0, 297.0],
        unit: PaperUnit::Millimetres,
        details: vec![detail(0, "Ghosted", true), detail(1, "Technical", false)],
        user_text: Default::default(),
        revisions: Vec::new(),
    }];
    state.next_layout = 1;
    let back = round_trip(&state);
    let mut got: Vec<(String, bool)> = back.layouts[0]
        .details
        .iter()
        .map(|d| (d.display.clone(), d.locked))
        .collect();
    got.sort();
    assert_eq!(
        got,
        [
            ("Ghosted".to_owned(), true),
            ("Technical".to_owned(), false)
        ]
    );
}

#[test]
fn layers_turned_off_in_a_detail_stay_off_in_it() {
    use curva_document::layouts::{Detail, Layout, PaperUnit};
    let mut state = State {
        layers: vec![
            layer(0, "Default", curva_document::STANDARD_COLOUR),
            layer(1, "Furniture", [0.0, 0.5, 0.0]),
        ],
        next_layer: 2,
        ..State::default()
    };
    let frame = |x: f64| {
        Curve::polyline(
            vec![
                [x, 20.0, 0.0],
                [x + 150.0, 20.0, 0.0],
                [x + 150.0, 170.0, 0.0],
                [x, 170.0, 0.0],
            ],
            true,
        )
        .unwrap()
    };
    for (id, x) in [(0, 20.0), (1, 200.0)] {
        let mut o = object(id, Shape::Curve(frame(x)), 0);
        o.space = Some(0);
        state.objects.push(o.into());
    }
    state.objects.push(
        object(
            2,
            Shape::Curve(Curve::line([0.0; 3], [1000.0, 0.0, 0.0]).unwrap()),
            1,
        )
        .into(),
    );
    state.next_id = 3;
    let detail = |frame: u64, hidden: Vec<u64>| Detail {
        frame,
        projection: "Top".to_owned(),
        target: [0.0; 3],
        distance: 100.0,
        scale: Some(0.01),
        display: "Wireframe".to_owned(),
        locked: false,
        hidden_layers: hidden,
        look: None,
    };
    state.layouts = vec![Layout {
        id: 0,
        name: "Plan".to_owned(),
        size: [420.0, 297.0],
        unit: PaperUnit::Millimetres,
        details: vec![detail(0, vec![1]), detail(1, Vec::new())],
        user_text: Default::default(),
        revisions: Vec::new(),
    }];
    state.next_layout = 1;
    let back = round_trip(&state);
    let furniture = back
        .layers
        .iter()
        .find(|l| l.name == "Furniture")
        .unwrap()
        .id;
    let frame_x = |d: &Detail| {
        back.objects
            .iter()
            .find(|o| o.id == d.frame)
            .and_then(|o| o.shape.bounds())
            .map(|(low, _)| low[0])
            .unwrap()
    };
    let details = &back.layouts[0].details;
    let left = details.iter().find(|d| frame_x(d) < 100.0).unwrap();
    let right = details.iter().find(|d| frame_x(d) > 100.0).unwrap();
    assert_eq!(left.hidden_layers, [furniture], "off in the left detail");
    assert!(right.hidden_layers.is_empty(), "on in the right one");
}

#[test]
fn clipping_planes_come_back_cutting_the_same_side_in_the_same_views() {
    use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
    use curva_document::layouts::{Detail, Layout, PaperUnit};
    let mut state = State::default();
    // A rectangle at z = 1000 running counter-clockwise seen from above, flipped: it keeps
    // what is below it.
    let rectangle = Curve::polyline(
        vec![
            [0.0, 0.0, 1000.0],
            [4000.0, 0.0, 1000.0],
            [4000.0, 3000.0, 1000.0],
            [0.0, 3000.0, 1000.0],
        ],
        true,
    )
    .unwrap();
    state
        .objects
        .push(object(0, Shape::Curve(rectangle), 0).into());
    let mut detail_frame = object(
        1,
        Shape::Curve(
            Curve::polyline(
                vec![
                    [20.0, 20.0, 0.0],
                    [170.0, 20.0, 0.0],
                    [170.0, 170.0, 0.0],
                    [20.0, 170.0, 0.0],
                ],
                true,
            )
            .unwrap(),
        ),
        0,
    );
    detail_frame.space = Some(0);
    state.objects.push(detail_frame.into());
    state.next_id = 2;
    state.layouts = vec![Layout {
        id: 0,
        name: "Plan".to_owned(),
        size: [420.0, 297.0],
        unit: PaperUnit::Millimetres,
        details: vec![Detail {
            frame: 1,
            projection: "Top".to_owned(),
            target: [0.0; 3],
            distance: 100.0,
            scale: Some(0.01),
            display: "Wireframe".to_owned(),
            locked: false,
            hidden_layers: Vec::new(),
            look: None,
        }],
        user_text: Default::default(),
        revisions: Vec::new(),
    }];
    state.next_layout = 1;
    state.clipping_planes = vec![ClippingPlane {
        frame: 0,
        flipped: true,
        views: vec![
            ClipView::Viewport(0),
            ClipView::Viewport(1),
            ClipView::Detail(1),
        ],
        section: SectionFill::default(),
        hatch: None,
    }];
    let back = round_trip(&state);
    assert_eq!(back.clipping_planes.len(), 1);
    let clip = &back.clipping_planes[0];
    let frame = back.objects.iter().find(|o| o.id == clip.frame).unwrap();
    let mut points = frame.curve().unwrap().sample().unwrap();
    points.pop();
    let mut normal_z = 0.0;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        normal_z += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let keeps_below = (normal_z < 0.0) != clip.flipped;
    assert!(keeps_below, "still keeps what is below it");
    assert!(points.iter().all(|p| (p[2] - 1000.0).abs() < 1e-9));
    let detail = back.layouts[0].details[0].frame;
    let mut views = clip.views.clone();
    views.sort_by_key(|v| format!("{v:?}"));
    let mut wanted = vec![
        ClipView::Viewport(0),
        ClipView::Viewport(1),
        ClipView::Detail(detail),
    ];
    wanted.sort_by_key(|v| format!("{v:?}"));
    assert_eq!(views, wanted);
}

#[test]
fn ordinate_dimensions_come_back_measuring_the_same() {
    use curva_document::annotation::{Annotation, OrdinateAxis, OrdinateDimension};
    let mut state = State::default();
    let ordinate = |leader, axis, kinks| OrdinateDimension {
        base: [10.0, 10.0, 0.0],
        point: [40.0, 25.0, 0.0],
        leader,
        axis,
        kinks,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: None,
    };
    let shapes = [
        ordinate([45.0, 60.0, 0.0], OrdinateAxis::X, Some([2.0, 3.0])),
        ordinate([0.0, 20.0, 0.0], OrdinateAxis::Y, None),
    ];
    for (i, d) in shapes.iter().enumerate() {
        state.objects.push(
            object(
                i as u64,
                Shape::Annotation(Annotation::Ordinate(d.clone())),
                0,
            )
            .into(),
        );
    }
    state.next_id = 2;
    let back = round_trip(&state);
    let got: Vec<OrdinateDimension> = back
        .objects
        .iter()
        .filter_map(|o| match &o.shape {
            Shape::Annotation(Annotation::Ordinate(d)) => Some(d.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(got.len(), 2);
    for (a, w) in got.iter().zip(&shapes) {
        assert_eq!(a.axis, w.axis);
        assert_eq!(a.kinks, w.kinks, "unset kinks stay unset");
        assert!((a.value() - w.value()).abs() < 1e-9);
        assert_eq!(a.kink_points(1.0), w.kink_points(1.0));
    }
}

#[test]
fn section_styles_come_back_on_objects_layers_and_clipping_planes() {
    use curva_document::clipping::{ClipView, ClippingPlane, SectionFill};
    use curva_document::section::{SectionHatch, SectionStyle};
    let mut state = State {
        layers: vec![layer(0, "Walls", [0.5, 0.5, 0.5])],
        ..State::default()
    };
    state.layers[0].section = Some(SectionStyle {
        fill: SectionFill::Solid([0.0, 0.0, 1.0]),
        hatch: Some(SectionHatch::new("Hatch1")),
    });
    let own = SectionStyle {
        fill: SectionFill::Solid([1.0, 0.0, 0.0]),
        hatch: Some(SectionHatch {
            pattern: "Grid".to_owned(),
            scale: 2.0,
            rotation: 0.5,
        }),
    };
    let mut wall = object(
        0,
        Shape::Body(Body::cuboid([0.0; 3], [10.0, 10.0, 10.0]).unwrap()),
        0,
    );
    wall.section = Some(own.clone());
    state.objects.push(wall.into());
    // A second solid with no style of its own: it takes its layer's.
    state.objects.push(
        object(
            1,
            Shape::Body(Body::cuboid([20.0, 0.0, 0.0], [30.0, 10.0, 10.0]).unwrap()),
            0,
        )
        .into(),
    );
    let rectangle = Curve::polyline(
        vec![
            [-5.0, -5.0, 5.0],
            [35.0, -5.0, 5.0],
            [35.0, 15.0, 5.0],
            [-5.0, 15.0, 5.0],
        ],
        true,
    )
    .unwrap();
    state
        .objects
        .push(object(2, Shape::Curve(rectangle), 0).into());
    state.next_id = 3;
    state.clipping_planes = vec![ClippingPlane {
        frame: 2,
        flipped: false,
        views: vec![ClipView::Viewport(0)],
        section: SectionFill::None,
        hatch: Some(SectionHatch::new("Plus")),
    }];
    let back = round_trip(&state);
    let body = |x: f64| {
        back.objects
            .iter()
            .find(|o| {
                o.shape.body().is_some()
                    && o.shape
                        .bounds()
                        .is_some_and(|(lo, _)| (lo[0] - x).abs() < 1e-6)
            })
            .unwrap()
    };
    assert_eq!(body(0.0).section, Some(own));
    assert_eq!(body(20.0).section, None, "its layer's, not its own");
    let walls = back.layers.iter().find(|l| l.name == "Walls").unwrap();
    assert_eq!(
        walls.section,
        Some(SectionStyle {
            fill: SectionFill::Solid([0.0, 0.0, 1.0]),
            hatch: Some(SectionHatch::new("Hatch1")),
        })
    );
    let clip = &back.clipping_planes[0];
    assert_eq!(clip.section, SectionFill::None);
    assert_eq!(clip.hatch, Some(SectionHatch::new("Plus")));
    let frame = back.objects.iter().find(|o| o.id == clip.frame).unwrap();
    assert_eq!(frame.section, None, "the plane's style is the plane's");
}

/// A mesh and a SubD written to `.3dm` and read back are the same objects (#266).
#[test]
fn meshes_and_subds_come_back_the_same() {
    use curva_mesh::{Frame, Mesh, SubD};
    let mesh = Mesh::mesh_box(&Frame::world(), [2.0, 3.0, 4.0], [2, 1, 1]);
    let subd = SubD::subd_box(&Frame::world(), [1.0, 1.0, 1.0], [1, 1, 1]);
    let mut state = State::default();
    let layer = state.layers[0].id;
    state.objects = vec![
        object(1, Shape::Mesh(mesh.clone()), layer).into(),
        object(2, Shape::SubD(subd.clone()), layer).into(),
    ];
    let back = round_trip(&state);
    let meshes: Vec<_> = back.objects.iter().filter_map(|o| o.shape.mesh()).collect();
    let subds: Vec<_> = back.objects.iter().filter_map(|o| o.shape.subd()).collect();
    assert_eq!(meshes.len(), 1);
    // A box keeps its hard edges unwelded, as Rhino stores its own (#690), so its points come
    // back as they went; welded, both are the same twelve places.
    let back_mesh = meshes[0];
    assert_eq!(back_mesh.faces().count(), mesh.faces().count());
    assert_eq!(back_mesh.vertex_count(), mesh.vertex_count());
    assert_eq!(
        back_mesh.welded(0.0).0.vertex_count(),
        mesh.welded(0.0).0.vertex_count()
    );
    assert!(back_mesh.is_closed());
    assert!((back_mesh.area() - mesh.area()).abs() < 1e-9);
    assert!((back_mesh.volume().unwrap() - mesh.volume().unwrap()).abs() < 1e-9);
    assert_eq!(subds.len(), 1);
    assert_eq!(subds[0].cage().vertices(), subd.cage().vertices());
}

#[test]
fn a_sphere_comes_back_with_its_whole_bounding_box() {
    // Rhino 8 gives this sphere the box 12,22,0 to 16,26,4 (issue #1046).
    let mut state = State {
        layers: vec![layer(0, "Default", curva_document::STANDARD_COLOUR)],
        next_layer: 1,
        ..State::default()
    };
    state.objects.push(
        object(
            1,
            Shape::Body(Body::sphere([14.0, 24.0, 2.0], 2.0).unwrap()),
            0,
        )
        .into(),
    );
    let back = round_trip(&state);
    let Shape::Body(b) = &back.objects[0].shape else {
        panic!("a body comes back as a body");
    };
    let (lo, hi) = b.bounds().unwrap();
    for k in 0..3 {
        let want = [[12.0, 16.0], [22.0, 26.0], [0.0, 4.0]][k];
        assert!((lo[k] - want[0]).abs() < 1e-6, "min {k}: {}", lo[k]);
        assert!((hi[k] - want[1]).abs() < 1e-6, "max {k}: {}", hi[k]);
    }
}

#[test]
fn a_dimension_style_at_1_100_keeps_its_paper_size_and_draws_scaled() {
    use curva_document::annotation::{
        Annotation, AnnotationStyle, Dimension, DimensionKind, standard_styles,
    };
    let mut state = State {
        annotation_scale: 100.0,
        ..State::default()
    };
    let mut styles = standard_styles(false);
    styles.push(AnnotationStyle {
        id: 40,
        name: "Plans".to_owned(),
        font: None,
        text_height: 3.5,
        imperial: false,
        arrow_size: Some(2.0),
        extension_offset: Some(1.0),
        extension_extension: Some(1.5),
        text_gap: Some(0.8),
        linear_resolution: Some(1),
    });
    state.annotation_styles = styles;
    let dimension = Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0; 3],
        second: [5000.0, 0.0, 0.0],
        line: [0.0, 800.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 40,
        text: None,
        text_offset: None,
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Dimension(dimension)), 0).into());
    state.next_id = 1;
    // On paper the text is 3.5 and the arrows 2.0; at 1:100 they are drawn 100 times larger.
    let back = round_trip(&state);
    let style = back
        .annotation_styles
        .iter()
        .find(|s| s.name == "Plans")
        .expect("the style comes back");
    assert_eq!(style.text_height, 350.0);
    assert_eq!(style.arrow_size, Some(200.0));
    assert_eq!(style.extension_offset, Some(100.0));
}

#[test]
fn a_section_line_keeps_its_depth_flip_reference_and_marked_arrows_in_a_3dm_file() {
    use curva_document::Document;
    use curva_document::section_line::{VIEWER_KEY, settings_of};
    let mut doc = Document::default();
    let line = doc
        .add_section_line(vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]], 3000.0, "A")
        .expect("a line");
    doc.flip_section_line(line);
    let state = doc.state().clone();
    let back = round_trip(&state);
    let id = back
        .objects
        .iter()
        .find(|o| o.user_text.contains_key(VIEWER_KEY))
        .expect("the line comes back")
        .id;
    let found = settings_of(&back, id).expect("its settings");
    assert_eq!(
        (
            found.depth,
            found.flip,
            found.reference.as_str(),
            found.arrows_stored
        ),
        (3000.0, true, "A", false)
    );
}

#[test]
fn a_dimension_style_at_1_100_in_a_metre_model_comes_back_as_it_does_in_millimetres() {
    use curva_document::Unit;
    use curva_document::annotation::{
        Annotation, AnnotationStyle, Dimension, DimensionKind, standard_styles,
    };
    let mut state = State {
        annotation_scale: 100.0,
        unit: Unit::Metres,
        ..State::default()
    };
    let mut styles = standard_styles(false);
    styles.push(AnnotationStyle {
        id: 40,
        name: "Plans".to_owned(),
        font: None,
        text_height: 3.5,
        imperial: false,
        arrow_size: Some(2.0),
        extension_offset: Some(1.0),
        extension_extension: Some(1.5),
        text_gap: Some(0.8),
        linear_resolution: Some(1),
    });
    state.annotation_styles = styles;
    let dimension = Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0; 3],
        second: [5.0, 0.0, 0.0],
        line: [0.0, 0.8, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 40,
        text: None,
        text_offset: None,
    };
    state
        .objects
        .push(object(0, Shape::Annotation(Annotation::Dimension(dimension)), 0).into());
    state.next_id = 1;
    // The sizes are on paper, so a metre model draws them as a millimetre one does: 350 and 200.
    let back = round_trip(&state);
    let style = back
        .annotation_styles
        .iter()
        .find(|s| s.name == "Plans")
        .expect("the style comes back");
    assert!(
        (style.text_height - 350.0).abs() < 1e-9,
        "{}",
        style.text_height
    );
    assert!(
        (style.arrow_size.unwrap() - 200.0).abs() < 1e-9,
        "{:?}",
        style.arrow_size
    );
}

use super::*;
use curva_document::Document;

fn size() -> Size {
    Size {
        rise: 3000.0,
        width: 1000.0,
        going: None,
    }
}

fn bounds(solids: &[Body]) -> ([f64; 3], [f64; 3]) {
    solids
        .iter()
        .filter_map(|b| Shape::Body(b.clone()).bounds())
        .reduce(|(lo, hi), (a, b)| {
            (
                std::array::from_fn(|k| lo[k].min(a[k])),
                std::array::from_fn(|k| hi[k].max(b[k])),
            )
        })
        .expect("a solid")
}

#[test]
fn a_straight_stair_climbs_its_rise_along_its_path() {
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let mut v = values(size(), Style::Default, None);
    v.insert("railing_left".to_owned(), json!(false));
    let solids = solids(STRAIGHT, &path, &v, 1.0).expect("builds");
    assert!(!solids.is_empty());
    let (lo, hi) = bounds(&solids);
    assert!((hi[2] - lo[2] - 3000.0).abs() < 1.0, "{lo:?} {hi:?}");
    assert!(
        (hi[1] - lo[1] - 1000.0).abs() < 1.0,
        "1 m wide: {lo:?} {hi:?}"
    );
    assert!(hi[0] > 3000.0, "a run of metres: {hi:?}");
}

#[test]
fn a_stair_is_turned_and_lifted_to_where_it_is_drawn() {
    let mut v = values(size(), Style::Default, None);
    v.insert("railing_left".to_owned(), json!(false));
    let path = [[1000.0, 1000.0, 500.0], [1000.0, 5000.0, 500.0]];
    let solids = solids(STRAIGHT, &path, &v, 1.0).expect("builds");
    let (lo, hi) = bounds(&solids);
    assert!(
        (lo[2] - 500.0).abs() < 1.0 && (hi[2] - 3500.0).abs() < 1.0,
        "{lo:?} {hi:?}"
    );
    // Along y, centred on x = 1000.
    assert!(hi[1] - lo[1] > 3000.0, "{lo:?} {hi:?}");
    assert!(
        (lo[0] - 500.0).abs() < 1.0 && (hi[0] - 1500.0).abs() < 1.0,
        "{lo:?} {hi:?}"
    );
}

#[test]
fn the_going_typed_sets_the_run() {
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let mut v = values(
        Size {
            going: Some(250.0),
            ..size()
        },
        Style::Default,
        None,
    );
    v.insert("railing_left".to_owned(), json!(false));
    let treads = value(STRAIGHT, &path, &v, 1.0, "treads").expect("treads");
    let run = value(STRAIGHT, &path, &v, 1.0, "run")
        .expect("run")
        .as_f64()
        .expect("a number");
    let n = treads.as_f64().expect("a number");
    assert!((run - n * 0.25).abs() < 1e-6, "{run} {n}");
}

#[test]
fn an_l_shaped_stair_turns_a_quarter() {
    let path = [[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]];
    let mut v = values(size(), Style::Default, Some(true));
    v.insert("railing_outer".to_owned(), json!(false));
    let solids = solids(L_SHAPED, &path, &v, 1.0).expect("builds");
    let (lo, hi) = bounds(&solids);
    // The top tread is one riser below the floor: the L-shaped object has no top_points yet
    // (opo-format/library#289). 17 risers of 3000 / 17 mm.
    let riser = 3000.0 / 17.0;
    assert!(
        (hi[2] - lo[2] - (3000.0 - riser)).abs() < 1.0,
        "{lo:?} {hi:?}"
    );
    assert!(hi[1] - lo[1] > 1500.0, "it turns left: {lo:?} {hi:?}");
}

// Today a walkline stair with landings (Default style) is built along its walkline. Winders
// (Balanced) are refused by the command until OPO has winder soffits (opo-format/opo-rs#205).
#[test]
fn a_walkline_stair_with_landings_follows_its_walkline() {
    let path = [
        [0.0, 0.0, 0.0],
        [2400.0, 0.0, 0.0],
        [2400.0, 1800.0, 0.0],
        [1200.0, 1800.0, 0.0],
    ];
    let mut v = values(size(), Style::Default, None);
    v.insert("railing_left".to_owned(), json!(false));
    v.insert("railing_right".to_owned(), json!(false));
    let solids = solids(WALKLINE, &path, &v, 1.0).expect("builds");
    let (lo, hi) = bounds(&solids);
    assert!((hi[2] - lo[2]).abs() > 2000.0, "{lo:?} {hi:?}");
    assert!(hi[1] > 1800.0 && hi[0] > 2400.0, "{lo:?} {hi:?}");
}

#[test]
fn a_stair_object_in_a_document_is_built() {
    let mut doc = Document::default();
    doc.set_opo_builder(Some(crate::builder::rebuild));
    let mut object =
        OpoObject::new(STRAIGHT).with_input(PATH, vec![[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]]);
    object.values = values(size(), Style::Default, None);
    let id = doc.add_opo(object);
    doc.refresh_history();
    assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
}

#[test]
fn a_straight_stair_has_its_plan_from_opo() {
    // OPO's plan: the cut treads, the break line and the rest, in the model's frame (metres of
    // a 4 m run, so every point is within it).
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let v = values(size(), Style::Default, None);
    let plan = plan_curves(STRAIGHT, &path, &v, 1.0).expect("a plan");
    assert!(!plan.is_empty(), "OPO draws the stair in plan");
    assert!(plan.iter().any(|c| c.role == PlanRole::Cut));
    for c in &plan {
        let points = c.curve.sample().expect("samples");
        assert!(
            points.iter().all(|p| p[0] > -1.0 && p[0] < 4001.0),
            "{points:?}"
        );
    }
}

#[test]
fn a_stair_plan_says_up_at_its_walkline_start_when_turned() {
    // A walkline going along +y: the text reads along +y, and sits 150 mm to the left of it, which
    // is the -x side.
    let path = [[0.0, 0.0, 0.0], [0.0, 3000.0, 0.0]];
    let texts = plan_texts(&path, 1.0);
    assert_eq!(texts.len(), 1);
    let text = &texts[0].text;
    assert_eq!(text.content, "UP");
    assert!(
        text.x[0].abs() < 1e-9 && (text.x[1] - 1.0).abs() < 1e-9,
        "{:?}",
        text.x
    );
    assert!((text.origin[0] + 150.0).abs() < 1e-9, "{:?}", text.origin);
    assert!(text.origin[1].abs() < 1e-9, "{:?}", text.origin);
    // In metres the same 150 mm is 0.15 of a model unit.
    let metres = plan_texts(&path, 1000.0);
    assert!(
        (metres[0].text.origin[0] + 0.15).abs() < 1e-9,
        "{:?}",
        metres[0].text.origin
    );
}

#[test]
fn a_straight_stair_numbers_its_treads_from_the_first() {
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let mut v = values(size(), Style::Default, None);
    set_plan_numbers(&mut v, 1.0);
    let numbers = plan_numbers(STRAIGHT, &path, &v, 1.0).expect("numbers");
    assert!(numbers.len() >= 2, "{}", numbers.len());
    assert_eq!(numbers[0].text.content, "1");
    assert_eq!(numbers[1].text.content, "2");
    // Along the run, each one further on than the last.
    assert!(numbers[0].text.origin[0] > 0.0);
    assert!(numbers[1].text.origin[0] > numbers[0].text.origin[0]);
}

#[test]
fn the_tread_numbers_are_off_unless_set() {
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let v = values(size(), Style::Default, None);
    assert!(
        plan_numbers(STRAIGHT, &path, &v, 1.0)
            .expect("ok")
            .is_empty()
    );
}

#[test]
fn a_tread_number_falls_inside_its_own_tread() {
    // Checked against OPO's own tread lengths, in millimetres and in a metre model: a number that
    // is off by a factor of a thousand falls outside its tread.
    for unit in [1.0, 1000.0] {
        let run = 4000.0 / unit;
        let path = [[0.0, 0.0, 0.0], [run, 0.0, 0.0]];
        let mut v = values(size(), Style::Default, None);
        set_plan_numbers(&mut v, 1.0);
        let numbers = plan_numbers(STRAIGHT, &path, &v, unit).expect("numbers");
        let evaluated = evaluate(STRAIGHT, &path, &v, unit).expect("evaluates");
        let starts = evaluated.value("tread_x").expect("starts");
        let goings = evaluated.value("tread_d").expect("goings");
        let (starts, goings) = (
            starts.as_array().expect("list"),
            goings.as_array().expect("list"),
        );
        let half_width = 500.0 / unit;
        assert!(!numbers.is_empty(), "unit {unit}");
        for (i, number) in numbers.iter().enumerate() {
            // OPO's lengths are in metres; the model's units are millimetres over `unit`.
            let start = starts[i].as_f64().expect("start");
            let from = start * 1000.0 / unit;
            let to = (start + goings[i].as_f64().expect("going")) * 1000.0 / unit;
            let [x, y, _] = number.text.origin;
            assert!(
                x > from && x < to,
                "unit {unit}: number {i} at {x}, tread {from}..{to}"
            );
            assert!(
                y.abs() < half_width,
                "unit {unit}: number {i} at {y}, width {half_width}"
            );
        }
    }
}

#[test]
fn the_built_in_spiral_stair_loads_and_makes_a_solid_with_its_defaults() {
    // The OPO library's stair-spiral 0.4.0, built in, with no values given: OPO's own defaults.
    // The engine is called here with no values given, to check OPO's own defaults.
    let (library, object) = stair_type(SPIRAL).expect("the spiral is built in");
    let evaluated = object
        .evaluate(library, &Map::new(), &Map::new(), None)
        .expect("the spiral evaluates with its defaults");
    let mut report = Report::default();
    let mut solids = Vec::new();
    for part in evaluated.model(Detail::Medium.lod()).expect("a model") {
        if let Some(body) = convert::body(&part.body, &mut report).expect("a body") {
            solids.push(body);
        }
    }
    assert!(!solids.is_empty(), "the spiral makes at least one solid");
    assert!(solids.iter().all(|b| b.volume().unwrap_or(0.0) > 0.0));
    let (lo, hi) = bounds(&solids);
    // Default outer diameter 1.6 m: the footprint is about that wide in x and y.
    assert!(
        hi[0] - lo[0] > 1000.0 && hi[1] - lo[1] > 1000.0,
        "{lo:?} {hi:?}"
    );
}

#[test]
fn a_spiral_stair_from_its_centre_and_radius_stands_round_that_centre() {
    // The centre at the origin and a point 800 mm out, in millimetres: an outer diameter of 1.6 m,
    // a rise of 3 m, and the first tread starting along +x. A full turn over the treads is round the centre.
    let mut values = Map::new();
    values.insert("rise_mode".to_owned(), json!("value"));
    values.insert("rise_value".to_owned(), json!(3.0));
    values.insert("outer_diameter".to_owned(), json!(1.6));
    let path = [[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]];
    let made = solids(SPIRAL, &path, &values, 1.0).expect("the spiral makes solids");
    assert!(!made.is_empty(), "the spiral makes at least one solid");
    let (lo, hi) = bounds(&made);
    assert!(
        hi[0] - lo[0] > 1000.0 && hi[1] - lo[1] > 1000.0,
        "{lo:?} {hi:?}"
    );
    assert!(
        (lo[0] + hi[0]).abs() < 100.0 && (lo[1] + hi[1]).abs() < 100.0,
        "{lo:?} {hi:?}"
    );
}

#[test]
fn a_spiral_plan_says_up_at_the_middle_of_its_clear_width_in_millimetres() {
    // Outer diameter 1.6 m, column at its default 100 mm: the walking line is at 425 mm from the
    // centre, and the UP stands 150 mm to its left.
    let values = spiral_values(3000.0, 1600.0, None, true);
    let plan =
        plan_of(SPIRAL, &[[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]], &values, 1.0).expect("a plan");
    assert_eq!(plan.texts.len(), 1);
    assert_eq!(plan.texts[0].text.content, "UP");
    let origin = plan.texts[0].text.origin;
    assert!((origin[0] - 425.0).abs() < 1e-6, "{origin:?}");
    assert!((origin[1] - 150.0).abs() < 1e-6, "{origin:?}");
}

#[test]
fn a_spiral_plan_says_up_at_the_middle_of_its_clear_width_in_metres() {
    // The same stair in a model of metres: the walking line at 0.425 m, the UP at 0.15 m to its left.
    let values = spiral_values(3000.0, 1600.0, None, true);
    let plan =
        plan_of(SPIRAL, &[[0.0, 0.0, 0.0], [0.8, 0.0, 0.0]], &values, 1000.0).expect("a plan");
    let origin = plan.texts[0].text.origin;
    assert!((origin[0] - 0.425).abs() < 1e-9, "{origin:?}");
    assert!((origin[1] - 0.15).abs() < 1e-9, "{origin:?}");
}

#[test]
fn a_full_turn_and_three_quarters_both_have_a_plan() {
    // 15 risers: at 24 degrees a tread is a full turn; at 18 degrees, three quarters.
    for tread in [24.0, 18.0] {
        let mut values = spiral_values(3000.0, 1600.0, None, true);
        values.insert("tread_angle".to_owned(), json!(tread));
        let plan =
            plan_of(SPIRAL, &[[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]], &values, 1.0).expect("a plan");
        assert!(
            !plan.curves.is_empty(),
            "tread {tread}: the plan has its curves"
        );
    }
}

/// The angle, in degrees, from the first tread's start to the last tread's end, from OPO's own
/// derived lists, for a spiral of 14 treads at `tread_deg` each, in a model of `unit` millimetres.
fn spiral_sweep(unit: f64, tread_deg: f64) -> (f64, f64) {
    let mut values = spiral_values(3000.0, 1600.0, None, true);
    values.insert("tread_angle".to_owned(), json!(tread_deg));
    let path = if unit == 1.0 {
        vec![[0.0, 0.0, 0.0], [800.0, 0.0, 0.0]]
    } else {
        vec![[0.0, 0.0, 0.0], [0.8, 0.0, 0.0]]
    };
    let starts = value(SPIRAL, &path, &values, unit, "a0").expect("the tread starts");
    let ends = value(SPIRAL, &path, &values, unit, "a1").expect("the tread ends");
    let first = starts
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_f64)
        .expect("a first start");
    let last = ends
        .as_array()
        .and_then(|a| a.last())
        .and_then(Value::as_f64)
        .expect("a last end");
    let turn = value(SPIRAL, &path, &values, unit, "turn")
        .expect("the turn")
        .as_f64()
        .expect("a turn");
    (last - first, turn)
}

#[test]
fn a_full_turn_sweeps_360_degrees_from_its_first_tread_to_its_last_in_millimetres() {
    let (sweep, turn) = spiral_sweep(1.0, 360.0 / 14.0);
    assert!((sweep - 360.0).abs() < 1e-6, "sweep {sweep}");
    assert!((turn - 360.0).abs() < 1e-6, "turn {turn}");
}

#[test]
fn a_full_turn_sweeps_360_degrees_in_metres() {
    let (sweep, _) = spiral_sweep(1000.0, 360.0 / 14.0);
    assert!((sweep - 360.0).abs() < 1e-6, "sweep {sweep}");
}

#[test]
fn three_quarters_sweep_270_degrees_in_millimetres_and_metres() {
    let (sweep, turn) = spiral_sweep(1.0, 270.0 / 14.0);
    assert!(
        (sweep - 270.0).abs() < 1e-6 && (turn - 270.0).abs() < 1e-6,
        "sweep {sweep} turn {turn}"
    );
    let (sweep, _) = spiral_sweep(1000.0, 270.0 / 14.0);
    assert!((sweep - 270.0).abs() < 1e-6, "sweep {sweep}");
}

#[test]
fn the_floor_above_sees_the_stair_with_dn_at_its_upper_end_and_an_arrow_down() {
    // The stair runs along +x from 0 to 4 m, so its upper end is the far one.
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let v = values(size(), Style::Default, None);
    let data = plan_of(STRAIGHT, &path, &v, 1.0).expect("a plan");
    let dn = &data.from_above.texts;
    assert_eq!(dn.len(), 1);
    assert_eq!(dn[0].text.content, "DN");
    assert!(
        (dn[0].text.origin[0] - 4000.0).abs() < 1e-6 && (dn[0].text.origin[1] - 150.0).abs() < 1e-6,
        "{:?}",
        dn[0].text.origin
    );
    // The arrow: a shaft from the upper end one metre down the stair, and its head at the tip.
    let symbols: Vec<&PlanCurve> = data
        .from_above
        .curves
        .iter()
        .filter(|c| c.role == PlanRole::Symbol)
        .collect();
    assert_eq!(symbols.len(), 2, "a shaft and a head");
    let tip = symbols[0].curve.sample().expect("samples");
    assert!((tip[tip.len() - 1][0] - 3000.0).abs() < 1e-6, "{tip:?}");
}

#[test]
fn the_arrow_goes_when_arrows_are_off_and_the_dn_stays() {
    let path = [[0.0, 0.0, 0.0], [4000.0, 0.0, 0.0]];
    let mut v = values(size(), Style::Default, None);
    v.insert(PLAN_ARROWS.to_owned(), serde_json::json!(false));
    let data = plan_of(STRAIGHT, &path, &v, 1.0).expect("a plan");
    assert!(
        data.from_above
            .curves
            .iter()
            .all(|c| c.role != PlanRole::Symbol),
        "no arrow from above"
    );
    assert_eq!(data.from_above.texts[0].text.content, "DN");
}

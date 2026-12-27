use super::{STEP_RULE, comfort_range};
use crate::commands::run;
use curva_document::Document;
use curva_document::opo::{OpoObject, PATH};
use curva_kernel::Similarity;

fn stairs(doc: &Document) -> Vec<OpoObject> {
    doc.state()
        .objects
        .iter()
        .filter_map(|o| doc.opo_object(o.id))
        .cloned()
        .collect()
}

#[test]
fn two_points_and_enter_make_a_straight_stair() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["stair", "0,0", "4000,0", ""]);
    assert!(!processor.is_running());
    let stairs = stairs(&doc);
    assert_eq!(stairs.len(), 1);
    assert_eq!(stairs[0].opo_type, "stair-straight");
    assert_eq!(stairs[0].inputs["path"].len(), 2);
    assert_eq!(stairs[0].values["rise_value"], 3.0);
    assert!(stairs[0].built.is_some());
}

#[test]
fn the_drawn_run_is_shared_between_the_treads() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4000,0", ""]);
    let stair = stairs(&doc).remove(0);
    let going = stair.values["going"].as_f64().expect("a going");
    // A 3 m rise needs 17 steps under the 180 mm limit, so 16 treads share the 4 m run.
    assert!((going * 16.0 - 4.0).abs() < 1e-9, "{going}");
}

#[test]
fn the_steps_set_the_riser_and_the_stair_gives_that_many() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair", "height", "3000", "steps", "18", "0,0", "4000,0", "",
        ],
    );
    let stair = stairs(&doc).remove(0);
    // 3000 mm over 18 steps: about 167 mm risers, so the stair's limit is a hair over 0.1667 m.
    let limit = stair.values["max_riser"].as_f64().expect("a riser limit");
    assert!((limit - 3.0 / 18.0).abs() < 1e-6, "{limit}");
    let going = stair.values["going"].as_f64().expect("a going");
    assert!((going * 17.0 - 4.0).abs() < 1e-9, "{going}");
}

#[test]
fn a_stair_takes_the_fewest_steps_its_height_needs_under_the_riser_limit() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "height", "3000", "0,0", "4000,0", ""]);
    let stair = stairs(&doc).remove(0);
    // 3000 mm needs 17 risers to stay under 180 mm: about 176 mm each.
    let limit = stair.values["max_riser"].as_f64().expect("a riser limit");
    assert!((limit - 3.0 / 17.0).abs() < 1e-6, "{limit}");
}

#[test]
fn a_height_that_is_a_whole_number_of_risers_keeps_them_at_the_limit() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "height", "2700", "0,0", "4000,0", ""]);
    let stair = stairs(&doc).remove(0);
    // 2700 mm is 15 risers of exactly 180 mm, so the stair is made, not refused.
    let limit = stair.values["max_riser"].as_f64().expect("a riser limit");
    assert!((limit - 0.18).abs() < 1e-6, "{limit}");
}

#[test]
fn steps_that_make_risers_over_the_limit_are_refused_with_the_steps_needed() {
    let mut doc = Document::default();
    let processor = run(
        &mut doc,
        &[
            "stair", "height", "3000", "steps", "12", "0,0", "4000,0", "",
        ],
    );
    assert!(stairs(&doc).is_empty(), "no stair is made");
    assert!(
        processor.log().iter().any(
            |line| line.contains("3000 mm over 12 steps") && line.contains("at least 17 steps")
        ),
        "{:?}",
        processor.log()
    );
}

#[test]
fn a_typed_tread_sets_the_going_and_the_height_the_rise() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair", "height", "2800", "tread", "260", "0,0", "4000,0", "",
        ],
    );
    let stair = stairs(&doc).remove(0);
    assert_eq!(stair.values["rise_value"], 2.8);
    assert_eq!(stair.values["going"], 0.26);
}

#[test]
fn width_and_elevation_are_kept() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair",
            "width",
            "1200",
            "elevation",
            "150",
            "0,0",
            "4000,0",
            "",
        ],
    );
    let stair = stairs(&doc).remove(0);
    assert_eq!(stair.values["width"], 1.2);
    assert_eq!(stair.values["base_offset"], 0.15);
}

#[test]
fn alignment_moves_the_centre_line_off_the_drawn_one() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["stair", "alignment", "right", "0,0", "4000,0", ""],
    );
    let right = stairs(&doc).remove(0);
    // Drawn on the right edge of a 1 m stair: the centre is half a metre to its left.
    assert!((right.inputs["path"][0][1] - 500.0).abs() < 1e-9);
    let mut doc = Document::default();
    run(
        &mut doc,
        &["stair", "alignment", "left", "0,0", "4000,0", ""],
    );
    assert!((stairs(&doc)[0].inputs["path"][0][1] + 500.0).abs() < 1e-9);
}

#[test]
fn a_right_angled_turn_is_an_l_shaped_stair_and_the_style_picks_its_corner() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "3000,0", "3000,3000", ""]);
    let stair = stairs(&doc).remove(0);
    assert_eq!(stair.opo_type, "stair-l-shaped");
    assert_eq!(stair.values["turn"], "left");
    assert_eq!(stair.values["corner"], "landing");
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair",
            "style",
            "balanced",
            "0,0",
            "3000,0",
            "3000,-3000",
            "",
        ],
    );
    let stair = stairs(&doc).remove(0);
    assert_eq!(stair.values["turn"], "right");
    assert_eq!(stair.values["corner"], "winders");
}

#[test]
fn more_points_make_a_stair_along_its_walkline() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["stair", "0,0", "2400,0", "2400,1800", "1200,1800", ""],
    );
    let stair = stairs(&doc).remove(0);
    assert_eq!(stair.opo_type, "stair-walkline");
    assert_eq!(stair.inputs["path"].len(), 4);
    assert!(stair.built.is_some());
}

#[test]
fn the_stair_starts_at_the_current_level_and_climbs_to_the_next() {
    let mut doc = Document::default();
    doc.add_level("Ground floor", 0.0).expect("a level");
    let first = doc.add_level("First floor", 2700.0).expect("a level");
    let ground = doc
        .state()
        .levels
        .named("Ground floor")
        .expect("a level")
        .id;
    doc.set_current_level(ground);
    run(&mut doc, &["stair", "0,0", "4000,0", ""]);
    let stair = stairs(&doc).remove(0);
    assert_eq!(stair.level.map(|l| l.id), Some(ground));
    assert_eq!(stair.values["rise_value"], 2.7);
    let _ = first;
}

#[test]
fn a_step_rule_outside_the_range_is_said() {
    // A 3 m stair in a 1 m run: 17 risers of about 176 mm and treads of 62 mm, so 2R+T is near 415.
    let mut doc = Document::default();
    run(&mut doc, &["stair", "height", "3000", "0,0", "1000,0", ""]);
    let stair = stairs(&doc).remove(0);
    let (rule, outside) = super::step_rule(&stair, 1.0).expect("a rule");
    assert!(outside && rule < STEP_RULE.0, "{rule}");
    let mut doc = Document::default();
    // A comfortable one: 16 treads of about 236 mm, so 2R+T is 2 x 176 + 236, about 589.
    run(&mut doc, &["stair", "0,0", "3780,0", ""]);
    let stair = stairs(&doc).remove(0);
    let (rule, outside) = super::step_rule(&stair, 1.0).expect("a rule");
    assert!(!outside, "{rule}");
}

#[test]
fn the_preview_shows_the_stair_before_it_is_made() {
    let mut doc = Document::default();
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "stair");
    processor.submit(&mut doc, "0,0");
    let shown = processor.preview(&doc, Some([4000.0, 0.0, 0.0]), "");
    assert!(!shown.is_empty());
    assert!(
        doc.state().objects.is_empty(),
        "the preview changed the model"
    );
}

#[test]
fn a_straight_stair_takes_a_landing_after_the_risers_given() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["stair", "landingafter", "4", "0,0", "4000,0", ""],
    );
    let stair = &stairs(&doc)[0];
    assert_eq!(stair.opo_type, curva_architecture::stairs::STRAIGHT);
    assert_eq!(stair.values["landing"], true);
    assert_eq!(stair.values["landing_after"], 4);
}

#[test]
fn a_straight_stair_without_a_landing_after_has_none() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4000,0", ""]);
    assert!(!stairs(&doc)[0].values.contains_key("landing"));
}

#[test]
fn a_u_from_four_points_is_a_walkline_stair() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["stair", "0,0", "4000,0", "4000,2000", "0,2000", ""],
    );
    assert_eq!(
        stairs(&doc)[0].opo_type,
        curva_architecture::stairs::WALKLINE
    );
}

#[test]
fn a_landing_that_does_not_fit_moves_to_the_nearest_step() {
    let mut doc = Document::default();
    let processor = run(
        &mut doc,
        &[
            "stair",
            "steps",
            "10",
            "height",
            "1700",
            "landingafter",
            "1",
            "0,0",
            "4000,0",
            "",
        ],
    );
    let made = stairs(&doc);
    assert_eq!(made.len(), 1, "the stair is made");
    assert_eq!(made[0].values["landing_after"].as_f64(), Some(2.0));
    assert!(
        processor
            .log()
            .iter()
            .any(|line| line.contains("moved to after step 2")),
        "{:?}",
        processor.log()
    );
}

#[test]
fn a_landing_after_the_last_step_moves_to_the_last_one_it_can_be() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair",
            "steps",
            "10",
            "height",
            "1700",
            "landingafter",
            "9",
            "0,0",
            "4000,0",
            "",
        ],
    );
    let made = stairs(&doc);
    assert_eq!(made.len(), 1, "the stair is made");
    assert_eq!(made[0].values["landing_after"].as_f64(), Some(8.0));
}

#[test]
fn a_walkline_asked_for_balanced_is_made_in_the_default_style() {
    let mut doc = Document::default();
    let processor = run(
        &mut doc,
        &[
            "stair",
            "style",
            "balanced",
            "0,0",
            "4000,0",
            "4000,3000",
            "0,3000",
            "",
        ],
    );
    assert_eq!(stairs(&doc).len(), 1, "the stair is made");
    assert!(
        processor
            .log()
            .iter()
            .any(|line| line.contains("made in the Default style")),
        "{:?}",
        processor.log()
    );
}

#[test]
fn a_stair_takes_its_slab_depths_at_the_top_and_bottom_floors() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair",
            "topslab",
            "150",
            "bottomslab",
            "200",
            "0,0",
            "4000,0",
            "",
        ],
    );
    let stair = &stairs(&doc)[0];
    assert!((stair.values["top_thickness"].as_f64().unwrap() - 0.15).abs() < 1e-9);
    assert!((stair.values["bottom_thickness"].as_f64().unwrap() - 0.2).abs() < 1e-9);
}

#[test]
fn a_stair_without_slab_depths_keeps_the_waist() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "4000,0", ""]);
    let stair = &stairs(&doc)[0];
    assert!(!stair.values.contains_key("top_thickness"));
    assert!(!stair.values.contains_key("bottom_thickness"));
}

#[test]
fn a_stair_is_on_the_current_level_only_when_linked() {
    use super::linked;
    assert_eq!(linked(Some(7), true), Some(7));
    assert_eq!(linked(Some(7), false), None);
    assert_eq!(linked::<u32>(None, true), None);
}

#[test]
fn enter_after_one_point_says_why_and_the_stair_still_takes_its_second_point() {
    let mut doc = Document::default();
    let mut processor = run(&mut doc, &["stair", "0,0", ""]);
    assert!(
        processor
            .log()
            .iter()
            .any(|line| line.contains("Pick two points")),
        "{:?}",
        processor.log()
    );
    assert!(stairs(&doc).is_empty(), "no stair is made yet");
    processor.submit(&mut doc, "4000,0");
    processor.submit(&mut doc, "");
    assert_eq!(
        stairs(&doc).len(),
        1,
        "the stair is made from the two points"
    );
}

#[test]
fn a_second_stair_keeps_the_steps_typed_for_the_first() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &[
            "stair", "height", "3000", "steps", "18", "0,0", "4000,0", "",
        ],
    );
    run(&mut doc, &["stair", "0,5000", "4000,5000", ""]);
    let made = stairs(&doc);
    assert_eq!(made.len(), 2, "both stairs are made");
    let limit = made[1].values["max_riser"].as_f64().expect("a riser limit");
    assert!(
        (limit - 3.0 / 18.0).abs() < 1e-6,
        "the second kept 18 steps: {limit}"
    );
}

#[test]
fn a_spiral_takes_its_centre_and_edge_and_makes_a_spiral_stair() {
    let mut doc = Document::default();
    let processor = run(&mut doc, &["stair", "spiral", "0,0", "800,0", ""]);
    assert!(!processor.is_running());
    let made = stairs(&doc);
    assert_eq!(made.len(), 1, "one spiral stair");
    assert_eq!(made[0].opo_type, "stair-spiral");
    assert_eq!(made[0].values["outer_diameter"], 1.6);
    assert_eq!(made[0].values["rise_value"], 3.0);
    assert_eq!(made[0].values["direction"], "ccw");
}

#[test]
fn turn_right_turns_the_spiral_clockwise() {
    let mut doc = Document::default();
    run(
        &mut doc,
        &["stair", "spiral", "turn", "right", "0,0", "800,0", ""],
    );
    assert_eq!(stairs(&doc)[0].values["direction"], "cw");
}

#[test]
fn a_spiral_with_one_point_makes_no_stair() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "spiral", "0,0", ""]);
    assert!(stairs(&doc).is_empty());
}

/// The lowest and highest corners of a stair's built solids, with the path in millimetres.
fn corners(stair: &OpoObject) -> ([f64; 3], [f64; 3]) {
    let path = stair.inputs.get(PATH).expect("a path");
    let bodies = curva_architecture::stairs::solids(&stair.opo_type, path, &stair.values, 1.0)
        .expect("solids");
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for body in &bodies {
        let (a, b) = body.bounds();
        for k in 0..3 {
            lo[k] = lo[k].min(a[k]);
            hi[k] = hi[k].max(b[k]);
        }
    }
    (lo, hi)
}

/// Checks that the corners of `after` are the mirror image, across the plane x = 0, of `before`.
fn assert_mirrored(before: ([f64; 3], [f64; 3]), after: &OpoObject) {
    let ((lo, hi), (mlo, mhi)) = (before, corners(after));
    assert!(
        (mlo[0] + hi[0]).abs() < 1e-6,
        "x low {mlo:?} against {hi:?}"
    );
    assert!(
        (mhi[0] + lo[0]).abs() < 1e-6,
        "x high {mhi:?} against {lo:?}"
    );
    for k in 1..3 {
        assert!(
            (mlo[k] - lo[k]).abs() < 1e-6 && (mhi[k] - hi[k]).abs() < 1e-6,
            "axis {k}"
        );
    }
}

#[test]
fn a_mirrored_l_stair_is_built_as_the_mirror_image_of_itself() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "0,0", "3000,0", "3000,3000", ""]);
    let before = corners(&stairs(&doc).remove(0));
    let id = doc.state().objects[0].id;
    doc.transform(&[id], &Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
    let after = stairs(&doc).remove(0);
    assert_eq!(
        after.values["turn"], "right",
        "a mirror turns the other way"
    );
    assert_mirrored(before, &after);
}

#[test]
fn a_mirrored_spiral_turns_the_other_way_round_its_centre() {
    let mut doc = Document::default();
    run(&mut doc, &["stair", "spiral", "0,0", "800,0", ""]);
    let before_stair = stairs(&doc).remove(0);
    let before = corners(&before_stair);
    let id = doc.state().objects[0].id;
    doc.transform(&[id], &Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
    let after = stairs(&doc).remove(0);
    assert_ne!(after.values["direction"], before_stair.values["direction"]);
    assert_mirrored(before, &after);
}

/// A straight stair of 3 m rise, its first flight of `run`, with a typed going of `going_mm`.
fn straight_stair(run: f64, going_mm: f64) -> OpoObject {
    let mut stair = OpoObject::new(curva_architecture::stairs::STRAIGHT)
        .with_input(PATH, vec![[0.0, 0.0, 0.0], [run, 0.0, 0.0]]);
    stair.values = curva_architecture::stairs::values(
        curva_architecture::stairs::Size {
            rise: 3000.0,
            width: 1000.0,
            going: Some(going_mm),
        },
        curva_architecture::stairs::Style::Default,
        None,
    );
    stair
}

#[test]
fn the_comfort_rule_is_on_from_540_to_700_by_default() {
    assert_eq!(comfort_range(&curva_architecture::stairs::Values::new()), Some((540.0, 700.0)));
}

#[test]
fn a_switched_off_comfort_rule_is_not_checked_and_typed_limits_replace_the_default() {
    let mut values = curva_architecture::stairs::Values::new();
    values.insert("comfort_on".to_owned(), false.into());
    assert_eq!(comfort_range(&values), None);
    values.insert("comfort_on".to_owned(), true.into());
    values.insert("comfort_min_mm".to_owned(), 600.0.into());
    values.insert("comfort_max_mm".to_owned(), 640.0.into());
    assert_eq!(comfort_range(&values), Some((600.0, 640.0)));
}

#[test]
fn a_straight_stair_of_3_m_with_a_250_going_is_inside_the_range_in_both_units() {
    // 3000 mm needs 17 risers of 176.47 mm: 2R + G = 352.94 + 250 = 602.94 mm, inside 540 to 700.
    for (run, unit) in [(4000.0, 1.0), (4.0, 1000.0)] {
        let stair = straight_stair(run, 250.0);
        let (rule, outside) = super::step_rule(&stair, unit).expect("a rule");
        assert!((rule - 602.94).abs() < 0.5, "unit {unit}: {rule}");
        assert!(!outside, "unit {unit}");
    }
}

#[test]
fn a_400_going_on_the_same_stair_is_outside_the_range_in_both_units() {
    // 2R + G = 352.94 + 400 = 752.94 mm: above 700, so the stair is made and the done line says so.
    for (run, unit) in [(4000.0, 1.0), (4.0, 1000.0)] {
        let stair = straight_stair(run, 400.0);
        let (rule, outside) = super::step_rule(&stair, unit).expect("a rule");
        assert!(outside && (rule - 752.94).abs() < 0.5, "unit {unit}: {rule}");
    }
}

#[test]
fn a_stair_with_its_comfort_rule_switched_off_is_not_checked() {
    let mut stair = straight_stair(4000.0, 400.0);
    stair.values.insert("comfort_on".to_owned(), false.into());
    assert!(super::step_rule(&stair, 1.0).is_none());
}

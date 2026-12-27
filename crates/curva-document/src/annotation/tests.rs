use super::*;

fn ordinate(leader: Point, axis: OrdinateAxis) -> OrdinateDimension {
    OrdinateDimension {
        base: [10.0, 10.0, 0.0],
        point: [40.0, 25.0, 0.0],
        leader,
        axis,
        kinks: Some([2.0, 3.0]),
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: None,
    }
}

#[test]
fn an_ordinate_dimension_gives_one_coordinate_from_its_base() {
    let up = ordinate([45.0, 60.0, 0.0], OrdinateAxis::X);
    assert!((up.value() - 30.0).abs() < 1e-12);
    let left = ordinate([0.0, 20.0, 0.0], OrdinateAxis::Y);
    assert!((left.value() - 15.0).abs() < 1e-12);
    // Rhino implies X when the leader runs more along Y.
    assert_eq!(
        OrdinateAxis::implied([30.0, 15.0], [35.0, 50.0]),
        OrdinateAxis::X
    );
    assert_eq!(
        OrdinateAxis::implied([30.0, 15.0], [-10.0, 10.0]),
        OrdinateAxis::Y
    );
}

#[test]
fn an_ordinate_dimensions_kinks_sit_where_rhino_puts_them() {
    // Measuring X with the leader above: the first kink is in line with the point, the
    // kink offsets below the leader's end; the second is in line with the end.
    let up = ordinate([45.0, 60.0, 0.0], OrdinateAxis::X);
    assert_eq!(up.kink_points(0.0), [[40.0, 55.0, 0.0], [45.0, 58.0, 0.0]]);
    // Measuring Y with the leader to the left: the offsets turn round.
    let left = ordinate([0.0, 20.0, 0.0], OrdinateAxis::Y);
    assert_eq!(left.kink_points(0.0), [[5.0, 25.0, 0.0], [2.0, 20.0, 0.0]]);
    // Unset kinks take the default given.
    let unset = OrdinateDimension {
        kinks: None,
        ..up.clone()
    };
    assert_eq!(
        unset.kink_points(4.0),
        [[40.0, 52.0, 0.0], [45.0, 56.0, 0.0]]
    );
}

#[test]
fn an_ordinate_dimension_draws_its_leader_and_reads_along_it() {
    let style = &standard_styles(false)[0];
    let up = ordinate([45.0, 60.0, 0.0], OrdinateAxis::X);
    let parts = up.parts(style, 1.0, "30".to_owned());
    assert_eq!(parts.lines.len(), 3);
    assert!(parts.arrows.is_empty());
    // The leader starts the extension offset above the point and ends at the leader's end.
    let start = parts.lines[0].0;
    assert!((start[1] - (25.0 + style.extension_offset())).abs() < 1e-12);
    assert_eq!(parts.lines[2].1, [45.0, 60.0, 0.0]);
    // The text reads up the leader, beyond its end.
    assert_eq!(parts.text.x, [0.0, 1.0, 0.0]);
    assert!(parts.text.origin[1] > 60.0);
    assert_eq!(parts.text.align, TextAlign::Left);
    // Moved and turned, it keeps its value; resized, its kinks grow with it.
    let turned = Annotation::Ordinate(up.clone()).mapped(&Similarity::rotation(
        [0.0; 3],
        [0.0, 0.0, 1.0],
        1.0,
    ));
    let Annotation::Ordinate(turned) = turned else {
        unreachable!()
    };
    assert!((turned.value() - 30.0).abs() < 1e-9);
}

fn note() -> Text {
    Text {
        content: "Hall".to_owned(),
        origin: [1.0, 2.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        height: 3.5,
        font: None,
        align: TextAlign::Left,
        style: 0,
    }
}

#[test]
fn text_moves_turns_and_scales_with_its_height() {
    let moved = note().translated([10.0, 0.0, 0.0]);
    assert_eq!(moved.origin, [11.0, 2.0, 0.0]);
    let turned = note().mapped(&Similarity::rotation(
        [0.0; 3],
        [0.0, 0.0, 1.0],
        std::f64::consts::FRAC_PI_2,
    ));
    assert!((turned.x[1] - 1.0).abs() < 1e-9);
    assert!((turned.y[0] + 1.0).abs() < 1e-9);
    let bigger = note().mapped(&Similarity::scaling([0.0; 3], 2.0));
    assert!((bigger.height - 7.0).abs() < 1e-9);
}

#[test]
fn a_mirrored_text_still_reads_the_right_way_round() {
    // Mirrored across the YZ plane: the reading direction would point to -X; it is turned back.
    let across_yz = note().mapped(&Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]));
    assert!((across_yz.x[0] - 1.0).abs() < 1e-9, "{:?}", across_yz.x);
    assert!((across_yz.y[1] - 1.0).abs() < 1e-9, "{:?}", across_yz.y);
    // Mirrored across the XZ plane: the up direction would point to -Y; it is turned back.
    let across_xz = note().mapped(&Similarity::mirror([0.0; 3], [0.0, 1.0, 0.0]));
    assert!((across_xz.x[0] - 1.0).abs() < 1e-9, "{:?}", across_xz.x);
    assert!((across_xz.y[1] - 1.0).abs() < 1e-9, "{:?}", across_xz.y);
}

#[test]
fn a_document_has_the_standard_styles_for_its_unit() {
    let mut doc = Document::default();
    assert_eq!(doc.annotation_styles()[0].name, "ISO 3.5");
    assert!((doc.annotation_style(0).height_in(Unit::Millimetres) - 3.5).abs() < 1e-12);
    doc.set_unit(Unit::Feet, false);
    let ansi = doc.annotation_style(0);
    assert_eq!(ansi.name, "ANSI 1/8\"");
    assert!((ansi.height_in(Unit::Feet) - 0.125 / 12.0).abs() < 1e-12);
}

#[test]
fn styles_are_copied_made_current_changed_and_deleted_when_unused() {
    let mut doc = Document::default();
    let copy = doc.copy_annotation_style(0, "Titles".to_owned());
    assert_eq!(doc.annotation_style(copy).name, "Titles");
    doc.set_current_annotation_style(copy);
    assert_eq!(doc.current_annotation_style(), copy);
    let mut text = note();
    text.style = copy;
    let id = doc.add_annotation(Annotation::Text(text));
    // A note at the style's height follows the style's new height.
    doc.change_annotation_style(copy, |s| s.text_height = 7.0);
    let crate::Shape::Annotation(Annotation::Text(changed)) = &doc.state().objects[0].shape else {
        panic!("text");
    };
    assert!((changed.height - 7.0).abs() < 1e-12);
    assert!(!doc.delete_annotation_style(copy), "in use");
    doc.remove(&[id]);
    assert!(doc.delete_annotation_style(copy));
    assert_eq!(doc.current_annotation_style(), 0);
}

#[test]
fn a_style_used_only_by_a_dimension_is_kept() {
    let mut doc = Document::default();
    let copy = doc.copy_annotation_style(0, "Dimensions".to_owned());
    let id = doc.add_annotation(Annotation::Dimension(Dimension {
        kind: DimensionKind::Aligned,
        first: [0.0; 3],
        second: [10.0, 0.0, 0.0],
        line: [5.0, 5.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: copy,
        text: None,
        text_offset: None,
    }));
    assert!(
        !doc.delete_annotation_style(copy),
        "in use by the dimension"
    );
    doc.remove(&[id]);
    assert!(doc.delete_annotation_style(copy));
}

#[test]
fn a_dimension_arrow_keeps_its_paper_size_at_1_50_and_1_200() {
    for metres in [false, true] {
        let mut doc = Document::default();
        if metres {
            doc.set_unit(crate::Unit::Metres, false);
        }
        let dimension = Annotation::Dimension(Dimension {
            kind: DimensionKind::Aligned,
            first: [0.0; 3],
            second: [10.0, 0.0, 0.0],
            line: [5.0, 5.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: doc.current_annotation_style(),
            text: None,
            text_offset: None,
        });
        // The longest span of each arrowhead on the page, in model units, per unit of denominator.
        let arrow_at = |denominator: f64| -> f64 {
            let drawing =
                crate::shape::annotation_drawing_on_page(&dimension, doc.state(), denominator);
            let longest = drawing
                .fills
                .iter()
                .flatten()
                .map(|head| {
                    let points = head.sample().expect("a sampled arrowhead");
                    let mut longest = 0.0_f64;
                    for (i, a) in points.iter().enumerate() {
                        for b in &points[i + 1..] {
                            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                            longest = longest.max((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
                        }
                    }
                    longest
                })
                .fold(0.0, f64::max);
            longest / denominator
        };
        let (fifty, two_hundred) = (arrow_at(50.0), arrow_at(200.0));
        assert!(fifty > 0.0, "the dimension draws an arrowhead");
        assert!(
            (fifty - two_hundred).abs() <= 1e-9 * fifty,
            "metres {metres}: {fifty} at 1:50, {two_hundred} at 1:200"
        );
    }
}

#[test]
fn a_model_dimension_is_sized_at_the_document_drawing_scale() {
    // The longest span of the first arrowhead, in model units.
    let arrow_in_model = |doc: &Document| {
        let dimension = Annotation::Dimension(Dimension {
            kind: DimensionKind::Aligned,
            first: [0.0; 3],
            second: [10.0, 0.0, 0.0],
            line: [5.0, 5.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            style: doc.current_annotation_style(),
            text: None,
            text_offset: None,
        });
        let drawing = crate::shape::annotation_drawing(&dimension, doc.state(), None);
        let head = drawing.fills.iter().flatten().next().expect("an arrowhead");
        let points = head.sample().expect("a sampled arrowhead");
        let mut longest = 0.0_f64;
        for (i, a) in points.iter().enumerate() {
            for b in &points[i + 1..] {
                longest = longest.max(((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt());
            }
        }
        longest
    };
    // Millimetres: the style's paper size times the denominator, at 1:100 and at 1:1.
    let mut mm = Document::default();
    assert_eq!(mm.annotation_scale(), 100.0);
    let at_100 = arrow_in_model(&mm);
    mm.set_annotation_scale(1.0);
    let at_1 = arrow_in_model(&mm);
    assert!(at_1 > 0.0);
    assert!(
        (at_100 - 100.0 * at_1).abs() <= 1e-9 * at_100,
        "{at_100} vs {at_1}"
    );
    // Metres: the same paper size is a thousandth of that in millimetres.
    let mut m = Document::default();
    m.set_unit(crate::Unit::Metres, false);
    let metres_at_100 = arrow_in_model(&m);
    assert!(
        (metres_at_100 - at_100 / 1000.0).abs() <= 1e-9 * at_100,
        "metres {metres_at_100} vs millimetres {at_100}"
    );
}

/// An arc of radius 10 about the origin from `from` to `to` degrees, its dimension arc at
/// radius `at`, through the middle.
fn arc_length(from: f64, to: f64, at: f64) -> ArcLengthDimension {
    let on = |r: f64, degrees: f64| {
        let (s, c) = degrees.to_radians().sin_cos();
        [r * c, r * s, 0.0]
    };
    ArcLengthDimension {
        centre: [0.0; 3],
        start: on(10.0, from),
        end: on(10.0, to),
        arc_at: on(at, (from + to) / 2.0),
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: 0,
        text: None,
        partial: false,
        leader: false,
    }
}

#[test]
fn an_arc_length_dimension_measures_along_the_arc_counter_clockwise() {
    use std::f64::consts::PI;
    let half = arc_length(0.0, 180.0, 15.0);
    assert!((half.value() - 10.0 * PI).abs() < 1e-9);
    // From 300° on to 60°: a third of a turn, past the X axis.
    let third = arc_length(300.0, 420.0, 15.0);
    assert!((third.value() - 10.0 * 2.0 * PI / 3.0).abs() < 1e-9);
    // Moved and turned, it measures the same.
    let turned = Annotation::ArcLength(third.clone()).mapped(&Similarity::rotation(
        [5.0, 0.0, 0.0],
        [0.0, 0.0, 1.0],
        1.0,
    ));
    let Annotation::ArcLength(turned) = turned else {
        panic!("not an arc length dimension");
    };
    assert!((turned.value() - third.value()).abs() < 1e-9);
}

#[test]
fn an_arc_length_dimensions_extension_lines_are_parallel_under_a_quarter_turn() {
    let style = &standard_styles(false)[0];
    let offset = style.extension_offset();
    // A wide arc: the extension lines run out from the centre.
    let wide = arc_length(0.0, 120.0, 15.0).parts(style, 1.0, "20.94".to_owned());
    let first = wide.lines[0];
    assert!((first.0[0] - (10.0 + offset)).abs() < 1e-9 && first.0[1].abs() < 1e-9);
    assert!(first.1[1].abs() < 1e-9, "radial along X: {first:?}");
    // A narrow arc: both run along its middle direction, here straight up.
    let narrow = arc_length(60.0, 120.0, 15.0).parts(style, 1.0, "10.47".to_owned());
    for (a, b) in &narrow.lines[..2] {
        assert!((a[0] - b[0]).abs() < 1e-9, "parallel to Y: {a:?} {b:?}");
        assert!(b[1] > a[1]);
    }
    // The arrows sit on the dimension arc, the text beyond its middle under the symbol.
    for arrow in &narrow.arrows {
        assert!((arrow[0][0].hypot(arrow[0][1]) - 15.0).abs() < 1e-9);
    }
    assert!(narrow.text.origin[1] > 15.0);
    assert_eq!(narrow.text.content, "10.47");
    // A dimension arc inside the arc points its extension lines inwards.
    let inside = arc_length(0.0, 120.0, 6.0).parts(style, 1.0, String::new());
    let (a, b) = inside.lines[0];
    assert!(b[0] < a[0]);
}

#[test]
fn a_circular_hatch_loop_stays_a_circle_under_a_move_and_turn_and_not_under_a_stretch() {
    let hatch = Annotation::Hatch(Hatch {
        loops: vec![curva_kernel::Curve::circle([0.0; 3], 5.0).unwrap()],
        pattern: "Solid".to_owned(),
        scale: 1.0,
        rotation: 0.0,
        base: [0.0; 3],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
    });
    // A quarter turn about Z, then a move to (3, 4, 0).
    let turn_and_move = [
        [0.0, 1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [3.0, 4.0, 0.0, 1.0],
    ];
    let Annotation::Hatch(moved) = hatch.placed(&turn_and_move) else {
        panic!("the hatch became something else");
    };
    let curva_kernel::Curve::Circle { centre, radius, .. } = moved.loops[0] else {
        panic!("the circle became {:?}", moved.loops[0]);
    };
    assert!((centre[0] - 3.0).abs() < 1e-9 && (centre[1] - 4.0).abs() < 1e-9);
    assert!(centre[2].abs() < 1e-9);
    assert!((radius - 5.0).abs() < 1e-9);
    // Stretched in X only: an ellipse, which is a spline.
    let stretch = [
        [2.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let Annotation::Hatch(wide) = hatch.placed(&stretch) else {
        panic!("the hatch became something else");
    };
    assert!(
        matches!(wide.loops[0], curva_kernel::Curve::Nurbs { .. }),
        "{:?}",
        wide.loops[0]
    );
}

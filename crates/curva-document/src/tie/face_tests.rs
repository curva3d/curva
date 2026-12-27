//! Face ties: a tie finds its face by the face's centre and direction, not by its number, and a
//! tie whose face is gone is untied with the notice.

use super::face::{FacePose, face_of_tie};
use super::*;
use crate::annotation::{Annotation, LevelMark, SlopeMark, SlopeUnit};

/// A 4 by 3 by 2 box at the origin, and a level mark tied to its face `face` at `at`.
fn tied_level(doc: &mut Document, face: usize, at: Point) -> (u64, u64) {
    let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
    let level = doc.add_annotation(Annotation::Level(LevelMark {
        point: at,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
    }));
    let tie = doc.face_tie(solid, face, at).unwrap();
    doc.set_ties(level, vec![Some(tie)]);
    (solid, level)
}

#[test]
fn a_face_tie_is_found_by_its_centre_when_its_number_has_changed() {
    let mut doc = Document::default();
    let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
    let tie = doc.face_tie(solid, 2, [2.0, 1.5, 1.0]).unwrap();
    // The face is still the one whose centre and direction were kept, though its number is now 0.
    let renumbered = Tie {
        part: Some(0),
        ..tie
    };
    let shape = doc.state().object(solid).unwrap().shape.clone();
    let Shape::Body(body) = shape else {
        panic!("not a solid");
    };
    assert_eq!(face_of_tie(&body, &renumbered), Some(2));
}

#[test]
fn a_face_tie_with_no_face_at_its_centre_is_untied_with_the_notice() {
    let mut doc = Document::default();
    let (_, level) = tied_level(&mut doc, 2, [2.0, 1.5, 1.0]);
    // The face the tie kept is gone: its centre is far from the solid now.
    let far = FacePose {
        centre: [500.0, 500.0, 500.0],
        direction: [0.0, 0.0, 1.0],
        origin: [0.0; 3],
    };
    let mut ties = doc.ties_of(level);
    if let Some(Some(tie)) = ties.first_mut() {
        tie.face = Some(far);
    }
    doc.set_ties(level, ties);
    let _ = crate::log_file::take_said();
    doc.refresh_history();
    assert!(doc.ties_of(level).iter().all(Option::is_none));
    let said = crate::log_file::take_said();
    assert!(
        said.iter().any(|(key, _)| *key == MARK_TIE_LOST),
        "{said:?}"
    );
}

#[test]
fn a_face_tie_follows_its_face_and_keeps_its_pose() {
    let mut doc = Document::default();
    let (solid, level) = tied_level(&mut doc, 2, [2.0, 1.5, 1.0]);
    let before = doc.ties_of(level)[0].unwrap().face.unwrap();
    doc.translate(&[solid], [0.0, 0.0, 7.0]);
    doc.refresh_history();
    let tie = doc.ties_of(level)[0].unwrap();
    let pose = tie.face.unwrap();
    // The face moved 7 mm up with the solid, and so did its kept centre.
    let moved = [before.centre[0], before.centre[1], before.centre[2] + 7.0];
    assert!(curva_kernel::gap(pose.centre, moved) < 1e-6, "{pose:?}");
}

/// A 4 by 3 by 2 box at the origin, and a slope mark tied to its face `face` at `at`.
fn tied_slope(doc: &mut Document, face: usize, at: Point) -> (u64, u64) {
    let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
    let slope = doc.add_annotation(Annotation::Slope(SlopeMark {
        point: at,
        down: [0.0, 0.0, -1.0],
        unit: SlopeUnit::Ratio,
        style: doc.current_annotation_style(),
    }));
    let tie = doc.face_tie(solid, face, at).unwrap();
    doc.set_ties(slope, vec![Some(tie)]);
    (solid, slope)
}

/// The slope mark keeps its tie to `face` of `solid`, and sits on that face.
fn assert_still_on_face(doc: &Document, solid: u64, slope: u64, face: usize) {
    let tie = doc.ties_of(slope)[0].expect("the mark keeps its tie");
    assert_eq!(tie.part, Some(face), "the face keeps its number");
    let Shape::Body(body) = &doc.state().object(solid).unwrap().shape else {
        panic!("not a solid");
    };
    assert_eq!(face_of_tie(body, &tie), Some(face));
    let Shape::Annotation(Annotation::Slope(mark)) = &doc.state().object(slope).unwrap().shape
    else {
        panic!("not a slope mark");
    };
    let on = body.face_closest_point(face, mark.point).unwrap();
    assert!(
        curva_kernel::gap(on, mark.point) < 1e-6,
        "the mark is off its face: {:?}",
        mark.point
    );
}

#[test]
fn a_face_tie_keeps_its_face_through_a_move_and_a_turn() {
    let mut doc = Document::default();
    let (solid, slope) = tied_slope(&mut doc, 2, [2.0, 1.5, 1.0]);
    doc.translate(&[solid], [10.0, 0.0, 0.0]);
    doc.refresh_history();
    assert_still_on_face(&doc, solid, slope, 2);
    let quarter_turn =
        curva_kernel::Similarity::rotation([0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2);
    doc.transform(&[solid], &quarter_turn);
    doc.refresh_history();
    assert_still_on_face(&doc, solid, slope, 2);
}

/// The solid `id`'s body.
fn body_of(doc: &Document, id: u64) -> curva_kernel::Body {
    match &doc.state().object(id).unwrap().shape {
        Shape::Body(body) => body.clone(),
        _ => panic!("not a solid"),
    }
}

/// The top face of a box: its normal points up (z = 1) and its centre is at height z = 2.
fn top_face(body: &curva_kernel::Body) -> usize {
    (0..body.face_count().unwrap())
        .find(|&face| {
            face_pose(body, face)
                .is_some_and(|pose| (pose.direction[2] - 1.0).abs() < 1e-6 && pose.centre[2] > 1.0)
        })
        .expect("the box has a top face")
}

/// A 4 by 3 by 2 box at the origin (x 0 to 4, y 0 to 3, z 0 to 2), and a slope mark on its top
/// face at (2, 1.5, 2), tied to that face.
fn tied_to_top(doc: &mut Document) -> (u64, u64) {
    let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
    let face = top_face(&body_of(doc, solid));
    let at = [2.0, 1.5, 2.0];
    let slope = doc.add_annotation(Annotation::Slope(SlopeMark {
        point: at,
        down: [0.0, 0.0, -1.0],
        unit: SlopeUnit::Ratio,
        style: doc.current_annotation_style(),
    }));
    let tie = doc.face_tie(solid, face, at).unwrap();
    doc.set_ties(slope, vec![Some(tie)]);
    (solid, slope)
}

/// The slope mark `slope` keeps its tie to a top face of `solid`, the mark sits at `expected`,
/// and the face it finds has its normal up at the height of `expected`.
fn assert_on_top_face(doc: &Document, solid: u64, slope: u64, expected: Point) {
    let tie = doc.ties_of(slope)[0].expect("the mark keeps its tie");
    let body = body_of(doc, solid);
    let face = face_of_tie(&body, &tie).expect("the tie finds a face");
    let pose = face_pose(&body, face).unwrap();
    assert!(
        (pose.direction[2] - 1.0).abs() < 1e-6 && (pose.centre[2] - expected[2]).abs() < 1e-6,
        "the tie is on another face: {pose:?}"
    );
    let Shape::Annotation(Annotation::Slope(mark)) = &doc.state().object(slope).unwrap().shape
    else {
        panic!("not a slope mark");
    };
    assert!(
        curva_kernel::gap(mark.point, expected) < 1e-6,
        "the mark is at {:?}, expected {expected:?}",
        mark.point
    );
}

/// The ids of a copy's solid and of its slope mark, from the ids a copy returns.
fn copied_pair(doc: &Document, made: &[u64]) -> (u64, u64) {
    let solid = made
        .iter()
        .copied()
        .find(|id| matches!(doc.state().object(*id).unwrap().shape, Shape::Body(_)))
        .expect("the solid was copied");
    let slope = made
        .iter()
        .copied()
        .find(|id| matches!(doc.state().object(*id).unwrap().shape, Shape::Annotation(_)))
        .expect("the mark was copied");
    (solid, slope)
}

#[test]
fn a_slope_mark_on_a_face_stays_on_it_through_a_grip_stretch() {
    // A stretch by 2 along x about the origin takes (x, y, z) to (2x, y, z): the top face stays
    // at z = 2 and its centre (2, 1.5, 2) goes to (4, 1.5, 2).
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let stretched = body_of(&doc, solid)
        .stretched([0.0; 3], [1.0, 0.0, 0.0], 2.0)
        .unwrap();
    doc.replace_shape_mapped(solid, Shape::Body(stretched), &|p| [2.0 * p[0], p[1], p[2]]);
    doc.refresh_history();
    assert_on_top_face(&doc, solid, slope, [4.0, 1.5, 2.0]);
}

#[test]
fn a_slope_mark_on_a_face_stays_on_it_through_a_grip_move() {
    // The grip move is a move of the solid: (2, 1.5, 2) plus (10, 0, 0) is (12, 1.5, 2).
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    doc.translate(&[solid], [10.0, 0.0, 0.0]);
    doc.refresh_history();
    assert_on_top_face(&doc, solid, slope, [12.0, 1.5, 2.0]);
}

#[test]
fn a_slope_mark_is_untied_with_the_notice_when_its_face_moves_as_a_part() {
    // The top face moves up to z = 3 (a box 3 mm taller): its centre (2, 1.5, 3) is 1 mm from the
    // kept centre (2, 1.5, 2), far beyond the 1% of the solid's size the tie allows, and no other
    // face is there, so the mark lets go and says so.
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let taller = curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 3.0]).unwrap();
    doc.replace_moved_shape(solid, Shape::Body(taller));
    let _ = crate::log_file::take_said();
    doc.refresh_history();
    assert!(doc.ties_of(slope).iter().all(Option::is_none));
    let said = crate::log_file::take_said();
    assert!(
        said.iter().any(|(key, _)| *key == MARK_TIE_LOST),
        "{said:?}"
    );
}

#[test]
fn a_slope_mark_on_a_face_is_on_the_copy_of_that_face_after_a_copy() {
    // Copied 10 mm along x: the copy's top face centre is (12, 1.5, 2) and the copied mark sits there.
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let made = doc.copy(&[solid, slope], [10.0, 0.0, 0.0]);
    doc.refresh_history();
    let (copy_solid, copy_slope) = copied_pair(&doc, &made);
    assert_on_top_face(&doc, copy_solid, copy_slope, [12.0, 1.5, 2.0]);
    // The original keeps its own mark on its own face.
    assert_on_top_face(&doc, solid, slope, [2.0, 1.5, 2.0]);
}

#[test]
fn a_copied_slope_mark_without_its_solid_is_untied_with_the_notice() {
    // Only the mark is copied, so its tie has no copy to go to: the copy is untied and says so.
    let mut doc = Document::default();
    let (_, slope) = tied_to_top(&mut doc);
    let _ = crate::log_file::take_said();
    let made = doc.copy(&[slope], [10.0, 0.0, 0.0]);
    doc.refresh_history();
    assert!(
        made.iter()
            .all(|id| doc.ties_of(*id).iter().all(Option::is_none))
    );
    let said = crate::log_file::take_said();
    assert!(
        said.iter().any(|(key, _)| *key == MARK_TIE_LOST),
        "{said:?}"
    );
}

#[test]
fn a_slope_mark_on_a_face_is_on_the_mirror_image_after_a_mirror_copy() {
    // Mirrored in the plane x = 0: (2, 1.5, 2) goes to (-2, 1.5, 2), and the top face is still up.
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let mirror = curva_kernel::Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]);
    let made = doc.copy_transformed(&[solid, slope], &mirror);
    doc.refresh_history();
    let (copy_solid, copy_slope) = copied_pair(&doc, &made);
    assert_on_top_face(&doc, copy_solid, copy_slope, [-2.0, 1.5, 2.0]);
    assert_on_top_face(&doc, solid, slope, [2.0, 1.5, 2.0]);
}

#[test]
fn a_slope_mark_on_a_face_stays_on_it_through_a_mirror_in_place() {
    // The in-place mirror moves the solid and the mark together: (2, 1.5, 2) goes to (-2, 1.5, 2).
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let mirror = curva_kernel::Similarity::mirror([0.0; 3], [1.0, 0.0, 0.0]);
    doc.transform(&[solid], &mirror);
    doc.refresh_history();
    assert_on_top_face(&doc, solid, slope, [-2.0, 1.5, 2.0]);
}

/// The face of `body` whose outward direction points along `axis` in `sign` (1 or -1).
fn face_facing(body: &curva_kernel::Body, axis: usize, sign: f64) -> usize {
    (0..body.face_count().unwrap())
        .find(|&face| {
            face_pose(body, face).is_some_and(|pose| (pose.direction[axis] - sign).abs() < 1e-6)
        })
        .expect("the box has a face that way")
}

#[test]
fn a_mark_on_a_picked_face_goes_with_that_face() {
    // The top face is picked and its corners move up 5 mm: the box is 4 by 3 by 7, so its volume
    // is 4 x 3 x 7 = 84. The top face's centre (2, 1.5, 2) goes to (2, 1.5, 7), and the slope mark
    // that was on it at (2, 1.5, 2) goes there too, still on the top face.
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let top = top_face(&body_of(&doc, solid));
    doc.select_faces(&[(solid, top)]);
    doc.move_picked_parts(&|p| [p[0], p[1], p[2] + 5.0])
        .unwrap();
    doc.refresh_history();
    assert!((body_of(&doc, solid).volume().unwrap() - 84.0).abs() < 1e-6);
    assert_on_top_face(&doc, solid, slope, [2.0, 1.5, 7.0]);
}

#[test]
fn a_mark_on_a_face_that_did_not_move_keeps_its_pose() {
    // The right face (x = 4) is picked and its corners move 1 mm along x: the box is 5 by 3 by 2,
    // so its volume is 30. The top face was not picked, and its centre is now (2.5, 1.5, 2). The
    // solid's centroid is (2.5, 1.5, 1), so the top face's centre is still 1 above it, as the tie
    // kept it, and the mark stays at (2, 1.5, 2) on the top face with no notice.
    let mut doc = Document::default();
    let (solid, slope) = tied_to_top(&mut doc);
    let right = face_facing(&body_of(&doc, solid), 0, 1.0);
    doc.select_faces(&[(solid, right)]);
    let _ = crate::log_file::take_said();
    doc.move_picked_parts(&|p| [p[0] + 1.0, p[1], p[2]])
        .unwrap();
    doc.refresh_history();
    assert!((body_of(&doc, solid).volume().unwrap() - 30.0).abs() < 1e-6);
    assert_on_top_face(&doc, solid, slope, [2.0, 1.5, 2.0]);
    let said = crate::log_file::take_said();
    assert!(
        said.iter().all(|(key, _)| *key != MARK_TIE_LOST),
        "{said:?}"
    );
}

/// A slope mark at `at`, tied to face `face` of `solid`.
fn mark_on(doc: &mut Document, solid: u64, face: usize, at: Point) -> u64 {
    let slope = doc.add_annotation(Annotation::Slope(SlopeMark {
        point: at,
        down: [0.0, 0.0, -1.0],
        unit: SlopeUnit::Ratio,
        style: doc.current_annotation_style(),
    }));
    let tie = doc.face_tie(solid, face, at).unwrap();
    doc.set_ties(slope, vec![Some(tie)]);
    slope
}

/// A 4 by 3 by 2 box at the origin, and a slope mark at `at` tied to its face facing `axis` in
/// `sign` (1 or -1). Returns the solid and the mark.
fn tied_to_facing(doc: &mut Document, axis: usize, sign: f64, at: Point) -> (u64, u64) {
    let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
    let face = face_facing(&body_of(doc, solid), axis, sign);
    (solid, mark_on(doc, solid, face, at))
}

/// The slope mark `slope` keeps its tie to the face of `solid` facing `axis` in `sign`, the tie
/// finds that face, and the mark sits at `expected`.
fn assert_on_facing(
    doc: &Document,
    solid: u64,
    slope: u64,
    axis: usize,
    sign: f64,
    expected: Point,
) {
    let tie = doc.ties_of(slope)[0].expect("the mark keeps its tie");
    let body = body_of(doc, solid);
    let face = face_of_tie(&body, &tie).expect("the tie finds a face");
    assert_eq!(
        face,
        face_facing(&body, axis, sign),
        "the tie is on another face"
    );
    let Shape::Annotation(Annotation::Slope(mark)) = &doc.state().object(slope).unwrap().shape
    else {
        panic!("not a slope mark");
    };
    assert!(
        curva_kernel::gap(mark.point, expected) < 1e-6,
        "the mark is at {:?}, expected {expected:?}",
        mark.point
    );
}

#[test]
fn a_mark_on_the_bottom_face_keeps_its_tie_when_the_top_face_moves_up() {
    // The box is x 0 to 4, y 0 to 3, z 0 to 2: its centroid is (2, 1.5, 1), and the mark is on
    // the bottom face (z = 0) at (2, 1.5, 0), 1 below the centroid. The top face is picked and its
    // corners move up 3 mm: the box is 4 by 3 by 5, its volume is 4 x 3 x 5 = 60, and its centroid
    // is (2, 1.5, 2.5). Measured from that centroid the bottom face's centre is 2.5 below, not 1,
    // 1.5 mm off, and the reach is 1% of the diagonal, sqrt(4^2 + 3^2 + 2^2) = 5.39, about 0.054
    // mm, so the old pose cannot find it. The bottom face has no moved corner: it is found by its
    // place, the plane z = 0 with normal (0, 0, -1) and centre (2, 1.5, 0), and its pose is taken
    // again from the centroid (2, 1.5, 2.5).
    let mut doc = Document::default();
    let (solid, slope) = tied_to_facing(&mut doc, 2, -1.0, [2.0, 1.5, 0.0]);
    let top = face_facing(&body_of(&doc, solid), 2, 1.0);
    doc.select_faces(&[(solid, top)]);
    let _ = crate::log_file::take_said();
    doc.move_picked_parts(&|p| [p[0], p[1], p[2] + 3.0])
        .unwrap();
    doc.refresh_history();
    assert!((body_of(&doc, solid).volume().unwrap() - 60.0).abs() < 1e-6);
    assert_on_facing(&doc, solid, slope, 2, -1.0, [2.0, 1.5, 0.0]);
    let pose = doc.ties_of(slope)[0].unwrap().face.unwrap();
    assert!(
        curva_kernel::gap(pose.origin, [2.0, 1.5, 2.5]) < 1e-6,
        "{pose:?}"
    );
    let said = crate::log_file::take_said();
    assert!(
        said.iter().all(|(key, _)| *key != MARK_TIE_LOST),
        "{said:?}"
    );
}

#[test]
fn marks_on_the_opposite_side_face_keep_their_ties_when_a_side_face_moves() {
    // The box is x 0 to 4, y 0 to 3, z 0 to 2: its centroid is (2, 1.5, 1). Two marks are on the
    // face x = 0, at (0, 1.5, 1) and (0, 0.5, 0.5). The right face (x = 4) is picked and its
    // corners move 1 mm along x: the box is 5 by 3 by 2, its volume is 30, and its centroid is
    // (2.5, 1.5, 1). The face x = 0 has no moved corner, and its centre is 0.5 mm further from the
    // centroid than the pose kept, beyond the reach, so both marks are found by their place.
    let mut doc = Document::default();
    let (solid, first) = tied_to_facing(&mut doc, 0, -1.0, [0.0, 1.5, 1.0]);
    let far_face = face_facing(&body_of(&doc, solid), 0, -1.0);
    let second = mark_on(&mut doc, solid, far_face, [0.0, 0.5, 0.5]);
    let right = face_facing(&body_of(&doc, solid), 0, 1.0);
    doc.select_faces(&[(solid, right)]);
    let _ = crate::log_file::take_said();
    doc.move_picked_parts(&|p| [p[0] + 1.0, p[1], p[2]])
        .unwrap();
    doc.refresh_history();
    assert!((body_of(&doc, solid).volume().unwrap() - 30.0).abs() < 1e-6);
    assert_on_facing(&doc, solid, first, 0, -1.0, [0.0, 1.5, 1.0]);
    assert_on_facing(&doc, solid, second, 0, -1.0, [0.0, 0.5, 0.5]);
    let said = crate::log_file::take_said();
    assert!(
        said.iter().all(|(key, _)| *key != MARK_TIE_LOST),
        "{said:?}"
    );
}

#[test]
fn a_mark_on_a_side_face_keeps_its_tie_when_the_top_is_raised() {
    // The box is x 0 to 4, y 0 to 3, z 0 to 2, centroid (2, 1.5, 1). The mark is on the face x = 0
    // at (0, 1.5, 1). The top is picked and raised 3 mm: the box is 4 by 3 by 5, its volume is 60,
    // and its centroid is (2, 1.5, 2.5). The face x = 0 has two moved corners, so its centre moves
    // to (0, 1.5, 2.5) (the mean of its corners), and the old centre-based pose cannot find it. Its
    // plane x = 0 is unchanged and it is the only face with normal (-1, 0, 0) in that plane, so it
    // keeps its tie by plane alone, and its pose is stored again with origin (2, 1.5, 2.5).
    let mut doc = Document::default();
    let (solid, slope) = tied_to_facing(&mut doc, 0, -1.0, [0.0, 1.5, 1.0]);
    let top = face_facing(&body_of(&doc, solid), 2, 1.0);
    doc.select_faces(&[(solid, top)]);
    let _ = crate::log_file::take_said();
    doc.move_picked_parts(&|p| [p[0], p[1], p[2] + 3.0])
        .unwrap();
    doc.refresh_history();
    assert!((body_of(&doc, solid).volume().unwrap() - 60.0).abs() < 1e-6);
    assert_on_facing(&doc, solid, slope, 0, -1.0, [0.0, 1.5, 1.0]);
    let pose = doc.ties_of(slope)[0].unwrap().face.unwrap();
    assert!(
        curva_kernel::gap(pose.origin, [2.0, 1.5, 2.5]) < 1e-6,
        "{pose:?}"
    );
    let said = crate::log_file::take_said();
    assert!(
        said.iter().all(|(key, _)| *key != MARK_TIE_LOST),
        "{said:?}"
    );
}

#[test]
fn a_side_face_whose_plane_changed_loses_its_mark_and_one_in_its_plane_keeps_it() {
    // The box is x 0 to 4, y 0 to 3, z 0 to 2, centroid (2, 1.5, 1). The top is picked and moved
    // 1 mm along x: its corners go to (1, 0, 2), (5, 0, 2), (5, 3, 2) and (1, 3, 2). The volume is
    // still 4 x 3 x 2 = 24 (a slide keeps it), and the centroid is (2.5, 1.5, 1). The face x = 0 has
    // corners (0, 0, 0), (0, 3, 0), (1, 3, 2) and (1, 0, 2): it lies in the plane x = z / 2, so its
    // normal has changed and no face is in its old plane. Its mark at (0, 1.5, 1) is untied with
    // the notice. The face y = 0 has corners (0, 0, 0), (4, 0, 0), (5, 0, 2) and (1, 0, 2): it
    // still lies in the plane y = 0 and is the only face there with normal (0, -1, 0), so its mark
    // at (2, 0, 1) keeps its tie, and its pose is stored again.
    let mut doc = Document::default();
    let (solid, left) = tied_to_facing(&mut doc, 0, -1.0, [0.0, 1.5, 1.0]);
    let front_face = face_facing(&body_of(&doc, solid), 1, -1.0);
    let front = mark_on(&mut doc, solid, front_face, [2.0, 0.0, 1.0]);
    let top = face_facing(&body_of(&doc, solid), 2, 1.0);
    doc.select_faces(&[(solid, top)]);
    let _ = crate::log_file::take_said();
    doc.move_picked_parts(&|p| [p[0] + 1.0, p[1], p[2]])
        .unwrap();
    doc.refresh_history();
    assert!((body_of(&doc, solid).volume().unwrap() - 24.0).abs() < 1e-6);
    assert!(doc.ties_of(left).iter().all(Option::is_none));
    assert_on_facing(&doc, solid, front, 1, -1.0, [2.0, 0.0, 1.0]);
    let said = crate::log_file::take_said();
    assert!(
        said.iter().any(|(key, _)| *key == MARK_TIE_LOST),
        "{said:?}"
    );
}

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
    assert!(said.iter().any(|(key, _)| *key == TIE_LOST), "{said:?}");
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

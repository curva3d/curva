//! Tie tests: a point follows the object it is tied to, and the ties that the tests make.

use super::*;

#[test]
fn places_on_lines_polylines_arcs_and_circles() {
    let polyline = Curve::Polyline {
        points: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 2.0, 0.0]],
        closed: true,
    };
    assert_eq!(place_on(&polyline, Place::Corner(1)), Some([4.0, 0.0, 0.0]));
    assert_eq!(
        place_on(&polyline, Place::SegmentMid(0)),
        Some([2.0, 0.0, 0.0])
    );
    // A closed polyline's last segment returns to the first corner.
    assert_eq!(
        place_on(&polyline, Place::SegmentMid(2)),
        Some([2.0, 1.0, 0.0])
    );
    assert_eq!(place_on(&polyline, Place::SegmentMid(3)), None);
    assert_eq!(place_on(&polyline, Place::Corner(3)), None);
    let arc = Curve::Arc {
        centre: [1.0, 1.0, 0.0],
        radius: 2.0,
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        sweep: std::f64::consts::PI,
    };
    let near = |a: Option<Point>, b: Point| {
        let a = a.expect("a place");
        assert!(curva_kernel::gap(a, b) < 1e-9, "{a:?} is not {b:?}");
    };
    near(place_on(&arc, Place::Start), [3.0, 1.0, 0.0]);
    near(place_on(&arc, Place::End), [-1.0, 1.0, 0.0]);
    near(place_on(&arc, Place::Mid), [1.0, 3.0, 0.0]);
    near(place_on(&arc, Place::Center), [1.0, 1.0, 0.0]);
    let line = Curve::Line {
        start: [0.0, 0.0, 0.0],
        end: [2.0, 0.0, 0.0],
    };
    assert_eq!(place_on(&line, Place::Center), None);
}

#[test]
fn a_tie_finds_its_place_on_the_object_and_none_once_it_is_gone() {
    let mut doc = Document::default();
    let id = doc.add(Curve::Line {
        start: [0.0, 0.0, 0.0],
        end: [2.0, 0.0, 0.0],
    });
    let tie = Tie {
        object: id,
        part: None,
        place: Place::End,
        at: [2.0, 0.0, 0.0],
        face: None,
    };
    assert_eq!(doc.tie_point(&tie), Some([2.0, 0.0, 0.0]));
    // A single curve has no parts.
    assert_eq!(
        doc.tie_point(&Tie {
            part: Some(0),
            ..tie
        }),
        None
    );
    doc.remove(&[id]);
    assert_eq!(doc.tie_point(&tie), None);
}

/// A line from (0, 0) to (100, 0), and a horizontal dimension of it, tied to both its ends
/// unless `ends` says otherwise.
fn dimensioned(ends: [bool; 2]) -> (Document, u64, u64) {
    use crate::annotation::{Dimension, DimensionKind};
    let mut doc = Document::default();
    let line = doc.add(Curve::Line {
        start: [0.0, 0.0, 0.0],
        end: [100.0, 0.0, 0.0],
    });
    let dimension = doc.add_annotation(Annotation::Dimension(Dimension {
        kind: DimensionKind::Horizontal,
        first: [0.0, 0.0, 0.0],
        second: [100.0, 0.0, 0.0],
        line: [50.0, 20.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
        text_offset: None,
    }));
    let tie = |i: usize, at: Point| {
        ends[i].then_some(Tie {
            object: line,
            part: None,
            place: Place::Corner(i),
            at,
            face: None,
        })
    };
    doc.set_ties(
        dimension,
        vec![tie(0, [0.0, 0.0, 0.0]), tie(1, [100.0, 0.0, 0.0])],
    );
    (doc, line, dimension)
}

fn dimension_of(doc: &Document, id: u64) -> crate::annotation::Dimension {
    match &doc
        .state()
        .objects
        .iter()
        .find(|o| o.id == id)
        .unwrap()
        .shape
    {
        Shape::Annotation(Annotation::Dimension(d)) => d.clone(),
        _ => panic!("not a dimension"),
    }
}

#[test]
fn a_dimension_moves_whole_with_its_moved_line() {
    let (mut doc, line, dimension) = dimensioned([true, true]);
    doc.translate(&[line], [10.0, 5.0, 0.0]);
    doc.refresh_history();
    let d = dimension_of(&doc, dimension);
    assert_eq!(d.first, [10.0, 5.0, 0.0]);
    assert_eq!(d.second, [110.0, 5.0, 0.0]);
    // Its line moves with it.
    assert_eq!(d.line, [60.0, 25.0, 0.0]);
    assert_eq!(doc.ties_of(dimension).len(), 2);
}

#[test]
fn a_dimension_follows_its_line_stretched_and_scaled() {
    let (mut doc, line, dimension) = dimensioned([true, true]);
    doc.replace(
        line,
        Curve::Line {
            start: [0.0, 0.0, 0.0],
            end: [160.0, 0.0, 0.0],
        },
    );
    doc.refresh_history();
    let d = dimension_of(&doc, dimension);
    assert_eq!((d.first, d.second), ([0.0, 0.0, 0.0], [160.0, 0.0, 0.0]));
    // Only one end moved, so the dimension's line stays.
    assert_eq!(d.line, [50.0, 20.0, 0.0]);
    doc.transform(&[line], &curva_kernel::Similarity::scaling([0.0; 3], 0.5));
    doc.refresh_history();
    assert!((dimension_of(&doc, dimension).value() - 80.0).abs() < 1e-9);
}

#[test]
fn an_untied_point_stays_where_it_was() {
    let (mut doc, line, dimension) = dimensioned([false, true]);
    doc.translate(&[line], [0.0, 10.0, 0.0]);
    doc.refresh_history();
    let d = dimension_of(&doc, dimension);
    assert_eq!(d.first, [0.0, 0.0, 0.0]);
    assert_eq!(d.second, [100.0, 10.0, 0.0]);
}

#[test]
fn a_dimension_moved_with_its_line_stays_tied_and_one_moved_alone_lets_go() {
    let (mut doc, line, dimension) = dimensioned([true, true]);
    doc.translate(&[line, dimension], [0.0, 30.0, 0.0]);
    doc.refresh_history();
    assert_eq!(doc.ties_of(dimension).iter().flatten().count(), 2);
    doc.translate(&[dimension], [0.0, 30.0, 0.0]);
    doc.refresh_history();
    assert!(doc.ties_of(dimension).is_empty());
    // Untied, it no longer follows the line.
    doc.translate(&[line], [5.0, 0.0, 0.0]);
    doc.refresh_history();
    assert_eq!(dimension_of(&doc, dimension).first, [0.0, 60.0, 0.0]);
}

#[test]
fn a_dimension_stays_when_its_line_is_deleted() {
    let (mut doc, line, dimension) = dimensioned([true, true]);
    doc.remove(&[line]);
    doc.refresh_history();
    assert!(doc.ties_of(dimension).is_empty());
    assert_eq!(dimension_of(&doc, dimension).second, [100.0, 0.0, 0.0]);
}

#[test]
fn a_dimension_follows_the_corners_of_a_reshaped_polyline() {
    use crate::annotation::{Dimension, DimensionKind};
    let mut doc = Document::default();
    let polyline = |corner: Point| Curve::Polyline {
        points: vec![[0.0, 0.0, 0.0], corner, [40.0, 30.0, 0.0]],
        closed: false,
    };
    let shape = doc.add(polyline([40.0, 0.0, 0.0]));
    let dimension = doc.add_annotation(Annotation::Dimension(Dimension {
        kind: DimensionKind::Aligned,
        first: [40.0, 0.0, 0.0],
        second: [40.0, 30.0, 0.0],
        line: [50.0, 15.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
        text_offset: None,
    }));
    let tie = |i: usize, at: Point| {
        Some(Tie {
            object: shape,
            part: None,
            place: Place::Corner(i),
            at,
            face: None,
        })
    };
    doc.set_ties(
        dimension,
        vec![tie(1, [40.0, 0.0, 0.0]), tie(2, [40.0, 30.0, 0.0])],
    );
    // The middle corner dragged down: only the first end of the dimension follows it.
    doc.replace(shape, polyline([40.0, -10.0, 0.0]));
    doc.refresh_history();
    let d = dimension_of(&doc, dimension);
    assert_eq!((d.first, d.second), ([40.0, -10.0, 0.0], [40.0, 30.0, 0.0]));
    assert!((d.value() - 40.0).abs() < 1e-9);
    assert_eq!(doc.ties_of(dimension).iter().flatten().count(), 2);
}

#[test]
fn a_point_tied_to_a_solid_edge_follows_the_solid() {
    let mut doc = Document::default();
    let solid = doc.add_body(curva_kernel::Body::cuboid([0.0; 3], [4.0, 3.0, 2.0]).unwrap());
    let shape = doc.state().objects[0].shape.clone();
    let start = place_of(&shape, Some(0), Place::Start, 1000.0).unwrap();
    let end = place_of(&shape, Some(0), Place::End, 1000.0).unwrap();
    let dimension = doc.add_annotation(Annotation::Dimension(crate::annotation::Dimension {
        kind: crate::annotation::DimensionKind::Aligned,
        first: start,
        second: end,
        line: [-1.0, -1.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
        text_offset: None,
    }));
    let tie = |place, at| Tie {
        object: solid,
        part: Some(0),
        place,
        at,
        face: None,
    };
    doc.set_ties(
        dimension,
        vec![Some(tie(Place::Start, start)), Some(tie(Place::End, end))],
    );
    doc.translate(&[solid], [0.0, 0.0, 7.0]);
    doc.refresh_history();
    let d = dimension_of(&doc, dimension);
    assert!(curva_kernel::gap(d.first, [start[0], start[1], start[2] + 7.0]) < 1e-9);
    assert!(curva_kernel::gap(d.second, [end[0], end[1], end[2] + 7.0]) < 1e-9);
}

#[test]
fn ties_are_saved_and_read_back() {
    let (mut doc, _, dimension) = dimensioned([true, false]);
    let folder = std::env::temp_dir().join(format!("curva-ties-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("ties.curva");
    doc.save(&file).unwrap();
    let back = Document::open(&file).unwrap();
    assert_eq!(back.ties_of(dimension), doc.ties_of(dimension));
    assert!(back.ties_of(dimension)[0].is_some());
    std::fs::remove_dir_all(&folder).ok();
}

#[test]
fn a_picked_tie_counts_only_for_the_point_it_came_with() {
    let mut doc = Document::default();
    let tie = Tie {
        object: 1,
        part: None,
        place: Place::End,
        at: [1.0, 2.0, 0.0],
        face: None,
    };
    doc.set_pick_tie(Some(tie));
    assert_eq!(doc.pick_tie_at([1.0, 2.0, 0.0]), Some(tie));
    // A point moved after it snapped, by ortho or a typed distance, is not tied.
    assert_eq!(doc.pick_tie_at([1.0, 3.0, 0.0]), None);
}

/// A wall from `a` to `b` in model units, 200 mm thick.
fn wall_between(doc: &mut Document, a: Point, b: Point) -> u64 {
    let mut wall = OpoObject::new("IfcWall").with_input(PATH, vec![a, b]);
    wall.values.insert(
        "layers".to_owned(),
        serde_json::json!([{ "thickness": 0.2 }]),
    );
    doc.add_opo(wall)
}

/// A tie to `place` on `object`, with its point as it is now.
fn tied(doc: &Document, object: u64, place: Place) -> Tie {
    let at = doc
        .tie_point(&Tie {
            object,
            part: None,
            place,
            at: [0.0; 3],
            face: None,
        })
        .expect("the place is there");
    Tie {
        object,
        part: None,
        place,
        at,
        face: None,
    }
}

/// An aligned dimension between two tied points, with both ties kept.
fn dimension_between(doc: &mut Document, first: Tie, second: Tie) -> u64 {
    use crate::annotation::{Dimension, DimensionKind};
    let p = doc.tie_point(&first).expect("first point");
    let q = doc.tie_point(&second).expect("second point");
    let id = doc.add_annotation(Annotation::Dimension(Dimension {
        kind: DimensionKind::Aligned,
        first: p,
        second: q,
        line: [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0 + 500.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        style: doc.current_annotation_style(),
        text: None,
        text_offset: None,
    }));
    doc.set_ties(id, vec![Some(first), Some(second)]);
    id
}

#[test]
fn a_wall_face_is_measured_at_its_ends_and_along_it_in_model_units() {
    let mut doc = Document::default();
    let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
    let at = |face: Face, along: Along| {
        doc.tie_point(&Tie {
            object: wall,
            part: None,
            place: Place::WallFace { face, along },
            at: [0.0; 3],
            face: None,
        })
    };
    // A 200 mm wall: its left face is 100 mm to the left of the centre line.
    assert_eq!(at(Face::Left, Along::Start), Some([0.0, 100.0, 0.0]));
    assert_eq!(at(Face::Right, Along::End), Some([5000.0, -100.0, 0.0]));
    assert_eq!(
        at(Face::Centre, Along::Distance(2000.0)),
        Some([2000.0, 0.0, 0.0])
    );
    assert_eq!(
        at(Face::Centre, Along::Distance(9000.0)),
        Some([5000.0, 0.0, 0.0]),
        "kept within the wall"
    );
}

#[test]
fn a_dimension_on_a_wall_follows_it_when_it_moves_and_when_its_end_moves() {
    let mut doc = Document::default();
    let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
    let first = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Left,
            along: Along::Start,
        },
    );
    let second = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Right,
            along: Along::End,
        },
    );
    let dimension = dimension_between(&mut doc, first, second);
    doc.translate(&[wall], [0.0, 300.0, 0.0]);
    doc.refresh_history();
    let moved = dimension_of(&doc, dimension);
    assert_eq!(moved.first, [0.0, 400.0, 0.0]);
    assert_eq!(moved.second, [5000.0, 200.0, 0.0]);
    // The wall's last point moves 1000 further: the dimension's end follows it.
    doc.edit_opo(wall, |o| {
        o.inputs.insert(
            PATH.to_owned(),
            vec![[0.0, 300.0, 0.0], [6000.0, 300.0, 0.0]],
        );
    });
    doc.refresh_history();
    assert_eq!(dimension_of(&doc, dimension).second, [6000.0, 200.0, 0.0]);
}

#[test]
fn a_dimension_on_an_opening_edge_follows_the_opening_when_it_slides() {
    use crate::opo::Host;
    let mut doc = Document::default();
    let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
    let mut door = OpoObject::new("door-single-swing").hosted(Host::new(wall, 2000.0));
    door.values
        .insert("nominal_width".to_owned(), serde_json::json!(1.0));
    let door = doc.add_opo(door);
    let left = tied(&doc, door, Place::OpeningEdge { right: false });
    let right = tied(&doc, door, Place::OpeningEdge { right: true });
    assert_eq!(left.at, [1500.0, 0.0, 0.0]);
    let dimension = dimension_between(&mut doc, left, right);
    // Slide the door 500 mm along the wall.
    doc.edit_opo(door, |o| {
        if let Some(host) = o.host.as_mut() {
            host.distance = 2500.0;
        }
    });
    doc.refresh_history();
    let moved = dimension_of(&doc, dimension);
    assert_eq!(moved.first, [2000.0, 0.0, 0.0]);
    assert_eq!(moved.second, [3000.0, 0.0, 0.0]);
}

#[test]
fn a_dimension_stays_where_it_was_when_its_wall_is_deleted() {
    let mut doc = Document::default();
    let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
    let first = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Left,
            along: Along::Start,
        },
    );
    let second = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Right,
            along: Along::End,
        },
    );
    let dimension = dimension_between(&mut doc, first, second);
    doc.remove(&[wall]);
    doc.refresh_history();
    assert_eq!(dimension_of(&doc, dimension).first, [0.0, 100.0, 0.0]);
    assert!(doc.ties_of(dimension).iter().all(Option::is_none));
    // The dimension says so once, and does not say it again on the next change.
    let said = crate::log_file::take_said();
    assert!(said.iter().any(|(key, _)| *key == TIE_LOST), "{said:?}");
    doc.refresh_history();
    assert!(crate::log_file::take_said().is_empty());
}

#[test]
fn a_wall_moved_with_its_dimension_is_one_undo_step() {
    let mut doc = Document::default();
    let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
    let first = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Left,
            along: Along::Start,
        },
    );
    let second = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Right,
            along: Along::End,
        },
    );
    let dimension = dimension_between(&mut doc, first, second);
    let before = doc.state().clone();
    doc.translate(&[wall], [0.0, 300.0, 0.0]);
    doc.refresh_history();
    doc.record_change(before);
    assert_eq!(dimension_of(&doc, dimension).first, [0.0, 400.0, 0.0]);
    assert!(doc.undo());
    assert_eq!(dimension_of(&doc, dimension).first, [0.0, 100.0, 0.0]);
}

#[test]
fn a_dimension_keeps_its_ties_when_its_line_is_dragged_further_out() {
    let mut doc = Document::default();
    let wall = wall_between(&mut doc, [0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]);
    let first = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Left,
            along: Along::Start,
        },
    );
    let second = tied(
        &doc,
        wall,
        Place::WallFace {
            face: Face::Right,
            along: Along::End,
        },
    );
    let dimension = dimension_between(&mut doc, first, second);
    let mut moved = dimension_of(&doc, dimension);
    moved.line[1] += 700.0;
    doc.replace_shape(dimension, Shape::Annotation(Annotation::Dimension(moved)));
    doc.refresh_history();
    assert!(doc.ties_of(dimension).iter().all(Option::is_some));
    assert_eq!(dimension_of(&doc, dimension).line[1], 1200.0);
}

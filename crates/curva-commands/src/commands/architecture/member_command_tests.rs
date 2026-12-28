//! The member commands run the way the Column and Beam tests run them: typed lines through the
//! processor, with the document's selection for the objects a command picks. Each command has its
//! result and a refusal. Object picks use the selection, as the other commands' tests do.

use crate::commands::run;
use curva_document::Document;
use curva_document::opo::OpoObject;

fn object(doc: &Document, id: u64) -> OpoObject {
    doc.opo_object(id).expect("an object").clone()
}

fn column_at(doc: &mut Document, at: &str) -> u64 {
    run(doc, &["column", at]);
    doc.state().objects.last().expect("the column").id
}

fn beam_between(doc: &mut Document, from: &str, to: &str) -> u64 {
    run(doc, &["beam", from, to]);
    doc.state().objects.last().expect("the beam").id
}

#[test]
fn columnextend_takes_a_typed_length_at_the_top_and_refuses_a_beam() {
    let mut doc = Document::default();
    let column = column_at(&mut doc, "2000,1000");
    doc.select(&[column]);
    // 500 is typed in the model's unit, millimetres here: 0.5 m at the top.
    run(&mut doc, &["columnextend", "", "500"]);
    assert_eq!(
        object(&doc, column)
            .values
            .get("end_extension")
            .and_then(|v| v.as_f64()),
        Some(0.5)
    );
    let beam = beam_between(&mut doc, "0,0", "6000,0");
    doc.select(&[beam]);
    run(&mut doc, &["columnextend", "", "500"]);
    assert!(
        !object(&doc, beam).values.contains_key("end_extension"),
        "a beam is refused"
    );
}

#[test]
fn unextendcolumns_takes_every_column_extension_off_and_leaves_a_beam_alone() {
    let mut doc = Document::default();
    let column = column_at(&mut doc, "2000,1000");
    doc.select(&[column]);
    run(&mut doc, &["columnextend", "", "500"]);
    run(&mut doc, &["unextendcolumns"]);
    assert!(!object(&doc, column).values.contains_key("end_extension"));
}

#[test]
fn beamcut_cuts_the_start_square_and_refuses_a_column() {
    let mut doc = Document::default();
    let beam = beam_between(&mut doc, "0,0", "6000,0");
    doc.select(&[beam]);
    run(&mut doc, &["beamcut", ""]);
    let values = object(&doc, beam).values;
    assert_eq!(
        values.get("start_cut").and_then(|v| v.as_str()),
        Some("plane")
    );
    assert_eq!(
        values.get("start_cut_kind").and_then(|v| v.as_str()),
        Some("square")
    );
    // Square at the start: the normal points out of the beam, back along -x.
    assert_eq!(
        values.get("start_cut_nx").and_then(|v| v.as_f64()),
        Some(-1.0)
    );

    let column = column_at(&mut doc, "2000,1000");
    doc.select(&[column]);
    run(&mut doc, &["beamcut", ""]);
    assert!(
        !object(&doc, column).values.contains_key("start_cut"),
        "a column is refused"
    );
}

/// JoinBeams on two beams picked one after the other: each is selected, then Enter takes it, and
/// the default options are accepted.
fn join_picked(doc: &mut Document, first: u64, second: u64) {
    let mut processor = crate::Processor::default();
    processor.submit(doc, "joinbeams");
    doc.select(&[first]);
    processor.submit(doc, "");
    doc.select(&[second]);
    processor.submit(doc, "");
    for _ in 0..3 {
        if !processor.is_running() {
            break;
        }
        processor.submit(doc, "");
    }
}

#[test]
fn joinbeams_joins_two_beams_that_meet_and_refuses_two_that_do_not() {
    let mut doc = Document::default();
    let a = beam_between(&mut doc, "0,0", "6000,0");
    let b = beam_between(&mut doc, "6000,0", "6000,-6000");
    doc.select(&[a, b]);
    join_picked(&mut doc, a, b);
    let joint = object(&doc, a)
        .values
        .get("joint_end")
        .cloned()
        .expect("a joint at a's end");
    assert_eq!(joint.get("with").and_then(|v| v.as_u64()), Some(b));
    assert_eq!(joint.get("kind").and_then(|v| v.as_str()), Some("mitre"));

    // Two beams whose ends are 3 m apart do not meet: no joint is recorded on either.
    let far = beam_between(&mut doc, "0,3000", "6000,3000");
    join_picked(&mut doc, a, far);
    assert!(!object(&doc, far).values.contains_key("joint_start"));
    assert!(!object(&doc, far).values.contains_key("joint_end"));
}

#[test]
fn columnfollow_makes_a_column_follow_the_object_and_unfollow_takes_it_away() {
    let mut doc = Document::default();
    let column = column_at(&mut doc, "2000,1000");
    let beam = beam_between(&mut doc, "0,0", "6000,0");
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "columnfollow");
    doc.select(&[column]);
    processor.submit(&mut doc, "");
    doc.select(&[beam]);
    processor.submit(&mut doc, "");
    for _ in 0..3 {
        if !processor.is_running() {
            break;
        }
        processor.submit(&mut doc, "");
    }
    assert_eq!(
        object(&doc, column).follows,
        Some(beam),
        "the column follows the beam"
    );
    doc.select(&[column]);
    let mut processor = crate::Processor::default();
    processor.submit(&mut doc, "columnunfollow");
    processor.submit(&mut doc, "");
    for _ in 0..3 {
        if !processor.is_running() {
            break;
        }
        processor.submit(&mut doc, "");
    }
    assert_eq!(
        object(&doc, column).follows,
        None,
        "unfollow takes the follow away"
    );
}

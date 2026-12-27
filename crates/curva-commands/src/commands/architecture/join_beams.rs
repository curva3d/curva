//! JoinBeams: a joint between two picked beams at their nearest ends, as a mitre or a butt with the
//! beam that runs through chosen, or a joint taken away. A joint is a rule: it is recorded on the
//! two ends, and the cuts come from the beams as they are, so moving a beam moves its joint.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts::{Joint, JointRecord, clear_joint, joint_normals, set_joint};
use curva_architecture::members::{BEAM_TYPE, PATH};
use curva_document::Shape;
use curva_kernel::Point;

const JOIN: &str = "Joint";
const THROUGH: &str = "Through";
const MITRE: &str = "Mitre";
const BUTT: &str = "Butt";
const REMOVE: &str = "Remove";
const FIRST: &str = "First";
const SECOND: &str = "Second";

/// Ends closer than this, in millimetres, meet at one joint.
const JOINT_MM: f64 = 10.0;

const JOIN_OPTIONS: &[OptionDef] = &[
    OptionDef::name(JOIN, MITRE),
    OptionDef::name(THROUGH, FIRST),
];

/// The recipe for `JoinBeams`: pick two beams, then say how they meet.
#[derive(Default)]
pub struct JoinBeams;

impl Recipe for JoinBeams {
    const NAME: &'static str = "joinbeams";
    const OPTIONS: &'static [OptionDef] = JOIN_OPTIONS;

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            JOIN => Some(vec![MITRE.to_owned(), BUTT.to_owned(), REMOVE.to_owned()]),
            THROUGH => Some(vec![FIRST.to_owned(), SECOND.to_owned()]),
            _ => None,
        }
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.joinbeams.first").one(),
            StepDef::objects("prompt.joinbeams.second").one(),
        ]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picked = |index: usize| match cx.values.get(index) {
            Some(Value::Objects(ids)) => ids.first().copied(),
            _ => None,
        };
        let (Some(a_id), Some(b_id)) = (picked(0), picked(1)) else {
            return Ok(Made::default());
        };
        if a_id == b_id {
            return Err(Message::new("error.joinbeams.same"));
        }
        let (Some(a), Some(b)) = (cx.doc.opo_object(a_id), cx.doc.opo_object(b_id)) else {
            return Ok(Made::default());
        };
        if a.opo_type != BEAM_TYPE || b.opo_type != BEAM_TYPE {
            return Err(Message::new("error.joinbeams.notbeam"));
        }
        let straight = |o: &curva_document::opo::OpoObject| -> Option<[Point; 2]> {
            match o.inputs.get(PATH).map(Vec::as_slice) {
                Some([p, q]) => Some([*p, *q]),
                _ => None,
            }
        };
        let (Some(pa), Some(pb)) = (straight(a), straight(b)) else {
            return Err(Message::new("error.joinbeams.notstraight"));
        };
        // The nearest pair of ends is the joint; they must meet within the joint tolerance.
        let mut nearest = (0, 0, f64::INFINITY);
        for (ea, end_a) in pa.iter().enumerate() {
            for (eb, end_b) in pb.iter().enumerate() {
                let gap = (0..3)
                    .map(|axis| (end_a[axis] - end_b[axis]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                if gap < nearest.2 {
                    nearest = (ea, eb, gap);
                }
            }
        }
        let (ea, eb, gap) = nearest;
        let unit = cx.doc.state().unit.millimetres();
        if gap > JOINT_MM / unit {
            return Err(Message::new("error.joinbeams.apart"));
        }
        let mut va = a.values.clone();
        let mut vb = b.values.clone();
        match cx.name(JOIN).as_str() {
            REMOVE => {
                clear_joint(&mut va, ea);
                clear_joint(&mut vb, eb);
            }
            word => {
                let joint = if word == BUTT {
                    Joint::Butt
                } else {
                    Joint::Mitre
                };
                // The beam that does not run through is the one stopped square against the other:
                // 0 for the first beam, 1 for the second.
                let butted = if cx.name(THROUGH) == FIRST { 1 } else { 0 };
                // A straight pair of ends has no mitre to make: refuse it rather than record it.
                if joint == Joint::Mitre && joint_normals(&pa, ea, &pb, eb, joint, butted).is_none()
                {
                    return Err(Message::new("error.joinbeams.straight"));
                }
                set_joint(
                    &mut va,
                    ea,
                    JointRecord {
                        with: b_id,
                        kind: joint,
                        butted: joint == Joint::Butt && butted == 0,
                    },
                );
                set_joint(
                    &mut vb,
                    eb,
                    JointRecord {
                        with: a_id,
                        kind: joint,
                        butted: joint == Joint::Butt && butted == 1,
                    },
                );
            }
        }
        let mut changed_a = a.clone();
        changed_a.values = va;
        let mut changed_b = b.clone();
        changed_b.values = vb;
        Ok(Made {
            replace: vec![(a_id, Shape::Opo(changed_a)), (b_id, Shape::Opo(changed_b))],
            ..Made::default()
        })
    }
}

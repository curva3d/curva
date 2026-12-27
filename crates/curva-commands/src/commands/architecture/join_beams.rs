//! JoinBeams: a joint between two picked beams at their nearest ends, as a mitre or a butt with the
//! beam that runs through chosen, or a joint taken away.

use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::member_cuts::{Joint, clear_end_cut, joint_normals, set_cut};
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
        for ea in 0..2 {
            for eb in 0..2 {
                let gap = (0..3)
                    .map(|axis| (pa[ea][axis] - pb[eb][axis]).powi(2))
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
                clear_end_cut(&mut va, ea);
                clear_end_cut(&mut vb, eb);
            }
            word => {
                let joint = if word == BUTT { Joint::Butt } else { Joint::Mitre };
                // The beam that does not run through is the one stopped square against the other.
                let butted = if cx.name(THROUGH) == FIRST { 1 } else { 0 };
                let Some(normals) = joint_normals(&pa, ea, &pb, eb, joint, butted) else {
                    return Err(Message::new("error.joinbeams.straight"));
                };
                if let Some(normal) = normals[0] {
                    set_cut(&mut va, ea, normal);
                }
                if let Some(normal) = normals[1] {
                    set_cut(&mut vb, eb, normal);
                }
            }
        }
        let mut changed_a = a.clone();
        changed_a.values = va;
        let mut changed_b = b.clone();
        changed_b.values = vb;
        Ok(Made {
            replace: vec![
                (a_id, Shape::Opo(changed_a)),
                (b_id, Shape::Opo(changed_b)),
            ],
            ..Made::default()
        })
    }
}

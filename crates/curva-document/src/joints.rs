//! Joints between beams, as the document keeps them: the record on each end of a beam, which the
//! beam's cut is worked out from (in curva-architecture). Kept in the document so that copying a
//! pair of beams can point the copied joints at the copies.

use serde_json::{Map, Value, json};


/// The kind of joint between two beams' ends: a mitre, both ends cut to the corner, or a butt, one
/// beam stopped square against the other, which runs through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    Mitre,
    Butt,

/// A joint the user made at one end of a beam: the partner beam's id, the kind, and for a butt
/// whether this beam is the one stopped square against the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointRecord {
    pub with: u64,
    pub kind: Joint,
    pub butted: bool,
}

const JOINT_KEYS: [&str; 2] = ["joint_start", "joint_end"];
const CUT_NAMES: [&str; 2] = ["start_cut", "end_cut"];
const CUT_SUFFIXES: [&str; 6] = ["", "_nx", "_ny", "_nz", "_kind", "_angle"];
const KEPT: &str = "kept_";

/// The joint at each end of a beam, read from its values. An end with no joint, or a value that is
/// not one, has `None`.
#[must_use]
pub fn joints_of(values: &Map<String, Value>) -> [Option<JointRecord>; 2] {
    [0, 1].map(|end| {
        let record = values.get(JOINT_KEYS[end])?;
        let kind = match record.get("kind")?.as_str()? {
            "mitre" => Joint::Mitre,
            "butt" => Joint::Butt,
            _ => return None,
        };
        Some(JointRecord {
            with: record.get("with")?.as_u64()?,
            kind,
            butted: record.get("butted")?.as_bool()?,
        })
    })
}

/// Makes the joint at `end` of a beam. A cut the user put on that end is kept aside, under `kept_`,
/// and comes back when the joint is taken off.
pub fn set_joint(values: &mut Map<String, Value>, end: usize, record: JointRecord) {
    let cut = CUT_NAMES[end];
    for suffix in CUT_SUFFIXES {
        if let Some(value) = values.remove(&format!("{cut}{suffix}")) {
            values.insert(format!("{KEPT}{cut}{suffix}"), value);
        }
    }
    let kind = match record.kind {
        Joint::Mitre => "mitre",
        Joint::Butt => "butt",
    };
    values.insert(
        JOINT_KEYS[end].into(),
        json!({ "with": record.with, "kind": kind, "butted": record.butted }),
    );
}

/// Takes the joint off `end` of a beam, and brings back the cut the user kept aside there, unless
/// the end has a cut now.
pub fn clear_joint(values: &mut Map<String, Value>, end: usize) {
    let cut = CUT_NAMES[end];
    values.remove(JOINT_KEYS[end]);
    for suffix in CUT_SUFFIXES {
        if let Some(value) = values.remove(&format!("{KEPT}{cut}{suffix}")) {
            values.entry(format!("{cut}{suffix}")).or_insert(value);
        }
    }
}

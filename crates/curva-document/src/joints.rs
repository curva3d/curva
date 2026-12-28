//! Joints between beams, as the document keeps them: the record on each end of a beam, which the
//! beam's cut is worked out from (in curva-architecture). Kept in the document so that copying a
//! pair of beams can point the copied joints at the copies.

use serde_json::{Map, Value, json};

/// The kind of joint between two beams' ends: a mitre, both ends cut to the corner, or a butt, one
/// beam stopped square against the other, which runs through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Joint {
    /// The two ends cut to the corner.
    Mitre,
    /// One beam stopped square against the other, which runs through.
    Butt,
    /// This beam stops at the face of the beam or column it runs into; the partner is not cut.
    Stop,
}

/// A joint the user made at one end of a beam: the partner beam's id, the kind, and for a butt
/// whether this beam is the one stopped square against the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointRecord {
    /// The partner beam's id.
    pub with: u64,
    /// The kind of joint.
    pub kind: Joint,
    /// Whether this beam is the one stopped square against the other.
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
            "stop" => Joint::Stop,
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
        Joint::Stop => "stop",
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

impl crate::Document {
    /// Takes off the joints that name one of `gone`, when those beams are removed. A beam left
    /// behind is then not held to a partner that is no longer there, and the cut kept aside under
    /// the joint comes back.
    pub(crate) fn forget_joints(&mut self, gone: &std::collections::BTreeSet<u64>) {
        for object in &mut self.state.objects {
            if !matches!(object.shape, crate::Shape::Opo(_)) {
                continue;
            }
            let crate::Shape::Opo(opo) = &mut std::sync::Arc::make_mut(object).shape else {
                continue;
            };
            for end in 0..2 {
                if joints_of(&opo.values)[end].is_some_and(|record| gone.contains(&record.with)) {
                    clear_joint(&mut opo.values, end);
                }
            }
        }
    }
}

#[cfg(test)]
mod forget_tests {
    use crate::Document;
    use crate::joints::{Joint, JointRecord, joints_of, set_joint};
    use crate::opo::{OpoObject, PATH};

    #[test]
    fn removing_a_partner_takes_its_joint_off_the_beam_left_behind() {
        let mut doc = Document::default();
        let a = doc.add_opo(
            OpoObject::new("IfcBeam").with_input(PATH, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]),
        );
        let b = doc.add_opo(
            OpoObject::new("IfcBeam")
                .with_input(PATH, vec![[1000.0, 0.0, 0.0], [1000.0, -1000.0, 0.0]]),
        );
        doc.edit_opo(a, |o| {
            set_joint(
                &mut o.values,
                1,
                JointRecord {
                    with: b,
                    kind: Joint::Mitre,
                    butted: false,
                },
            );
        });
        doc.remove(&[b]);
        let left = doc.opo_object(a).expect("a is still there");
        assert!(
            joints_of(&left.values)[1].is_none(),
            "no joint names the removed beam"
        );
    }
}

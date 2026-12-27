//! The member rows of Properties: a column's or beam's plan switch, its end cuts and joint, its
//! profile, and its volume. Each row reads and writes through a small function of the document
//! and the ids, apart from its drawing, so one row serves several selected members at once.
//! Every edit goes through `change_opo_by_user`, as a user's edit does: a locked or hidden member
//! is left alone, and the edit of several members is one undo step.

use super::member_profile;
use crate::*;
use curva_architecture::member_cuts::{
    EndCut, Joint, JointRecord, clear_end_cut, clear_joint, joints_of, set_end_cut,
};
use curva_architecture::settings::Parameter;
use curva_document::opo::{COLUMN_TYPE, OpoObject, PATH};
use curva_document::quantities::members::{built_volume_m3, own_member_volume_m3};
use curva_document::Measure;
use curva_document::units;
use serde_json::{Value, json};

/// The member sizes the IFC export reads from the values: kept even at the type's default, so the
/// file never depends on a default the values do not hold.
pub(crate) const KEPT_SIZES: [&str; 6] = [
    "width",
    "depth",
    "diameter",
    "wall_thickness",
    "web_thickness",
    "flange_thickness",
];

/// The end cut words, in the order the dropdown lists them.
pub(crate) const CUT_WORDS: [&str; 4] = ["none", "square", "vertical", "angle"];

/// The value names of a beam's two end cuts.
const CUT_NAMES: [&str; 2] = ["start_cut", "end_cut"];

/// The angle an end cut starts with, in degrees, when none is stored.
const DEFAULT_DEGREES: f64 = 45.0;

/// Whether the member is drawn in plan.
pub(crate) fn plan_shown(opo: &OpoObject) -> bool {
    curva_architecture::members::show_in_plan(&opo.values)
}

/// The path of a member: its two ends, when it has them.
fn path_of(opo: &OpoObject) -> Option<[curva_kernel::Point; 2]> {
    match opo.inputs.get(PATH).map(Vec::as_slice) {
        Some([a, b]) => Some([*a, *b]),
        _ => None,
    }
}

/// The end cut at `end` as one of [`CUT_WORDS`]: `none` when there is none.
pub(crate) fn cut_word(opo: &OpoObject, end: usize) -> &'static str {
    let name = CUT_NAMES[end];
    if !opo.values.contains_key(name) {
        return "none";
    }
    match opo
        .values
        .get(&format!("{name}_kind"))
        .and_then(Value::as_str)
    {
        Some("square") => "square",
        Some("vertical") => "vertical",
        Some("angle") => "angle",
        _ => "none",
    }
}

/// The angle of the end cut at `end`, in degrees.
pub(crate) fn cut_degrees(opo: &OpoObject, end: usize) -> f64 {
    opo.values
        .get(&format!("{}_angle", CUT_NAMES[end]))
        .and_then(Value::as_f64)
        .unwrap_or(DEFAULT_DEGREES)
}

/// Writes the end cut at `end` of one member: its word, and for an angle its degrees. A word
/// that is none of [`CUT_WORDS`] takes the cut away.
pub(crate) fn set_cut(opo: &mut OpoObject, end: usize, word: &str, degrees: f64) {
    let Some(path) = path_of(opo) else {
        return;
    };
    let cut = match word {
        "square" => Some(EndCut::Square),
        "vertical" => Some(EndCut::Vertical),
        "angle" => Some(EndCut::Angle(degrees)),
        _ => None,
    };
    match cut {
        Some(cut) => {
            set_end_cut(&mut opo.values, &path, end, cut);
        }
        None => clear_end_cut(&mut opo.values, end),
    }
}

/// The joint at `end` of a beam, if it has one.
pub(crate) fn joint_at(opo: &OpoObject, end: usize) -> Option<JointRecord> {
    joints_of(&opo.values)[end]
}

/// Takes a joint off both its ends: the member's, and the partner's, which names the member.
pub(crate) fn remove_joint(doc: &mut Document, id: u64, end: usize, record: JointRecord) {
    let partner_end = doc.opo_object(record.with).and_then(|partner| {
        joints_of(&partner.values)
            .iter()
            .position(|joint| joint.is_some_and(|joint| joint.with == id))
    });
    doc.change_opo_by_user(id, |object| clear_joint(&mut object.values, end));
    if let Some(partner_end) = partner_end {
        doc.change_opo_by_user(record.with, |object| {
            clear_joint(&mut object.values, partner_end);
        });
    }
}

/// A member's volume in cubic metres: its built solid's, else its own profile's area times its
/// path's length. None for a member on a library profile, which has no drawn section.
pub(crate) fn volume_m3(doc: &Document, id: u64, opo: &OpoObject) -> Option<f64> {
    let millimetres = doc.state().unit.millimetres();
    let profile = doc.own_profile(opo.own_profile?)?;
    let path = opo.inputs.get(PATH)?;
    Some(
        built_volume_m3(doc, id, millimetres)
            .unwrap_or_else(|| own_member_volume_m3(profile, path, millimetres)),
    )
}

/// A volume given in cubic metres, shown in the document's unit as the object panel shows one.
pub(crate) fn volume_text(doc: &Document, m3: f64) -> String {
    let unit = doc.state().unit;
    let scale = (unit.millimetres() / 1000.0).powi(3);
    let value = if scale > 0.0 { m3 / scale } else { m3 };
    units::format_volume(value, unit)
}

/// A wall's net volume in cubic metres: its body less what the columns standing in it take.
pub(crate) fn wall_net_m3(doc: &Document, id: u64) -> Option<f64> {
    curva_document::quantities::walls::of_wall(doc, id).map(|net| net.m3)
}

/// Makes each of `ids` take `choice` for its profile, as the profile panel does.
pub(crate) fn choose_profile(doc: &mut Document, ids: &[u64], choice: &member_profile::Choice) {
    for id in ids {
        member_profile::choose(doc, *id, choice);
    }
}

/// The entry of the profile list an object uses: by its own profile id, else the library name.
fn choice_of(choices: &[member_profile::Choice], doc: &Document, opo: &OpoObject) -> Option<usize> {
    let shown = member_profile::shown(doc, opo);
    choices
        .iter()
        .position(|(name, own)| match opo.own_profile {
            Some(profile) => *own == Some(profile),
            None => own.is_none() && *name == shown,
        })
}

/// The value that all of `objects` have under `of`, if it is the same for every one.
pub(crate) fn same_of<T: PartialEq>(
    objects: &[OpoObject],
    of: impl Fn(&OpoObject) -> T,
) -> Option<T> {
    let mut values = objects.iter().map(of);
    let first = values.next()?;
    values.all(|value| value == first).then_some(first)
}

impl Curva {
    /// The member rows for the members `ids`: the plan switch for all of them; for beams, each
    /// end's cut and, for one beam, its joint; and the volume when every one has an own profile.
    pub(crate) fn member_rows(&mut self, ui: &mut egui::Ui, ids: &[u64], objects: &[OpoObject]) {
        let plan = same_of(objects, plan_shown);
        let label = self.text.render(&Message::new("ui.properties.showinplan"));
        if let Some(on) = self.switch_of(ui, &label, plan) {
            self.as_one_step(|doc| {
                for id in ids {
                    doc.change_opo_by_user(*id, |object| {
                        object.values.insert("show_in_plan".into(), json!(on));
                    });
                }
            });
        }
        if objects.iter().all(|o| o.opo_type != COLUMN_TYPE) {
            for end in 0..2 {
                self.cut_row(ui, ids, objects, end);
            }
            if let ([id], [object]) = (ids, objects) {
                for end in 0..2 {
                    if let Some(record) = joint_at(object, end) {
                        self.joint_row(ui, *id, end, record);
                    }
                }
            }
        }
        self.volume_row(ui, ids, objects);
    }

    /// One end's cut: a dropdown of [`CUT_WORDS`] for all of them, and the angle when it is one.
    fn cut_row(&mut self, ui: &mut egui::Ui, ids: &[u64], objects: &[OpoObject], end: usize) {
        let label = self.text.render(&Message::new(if end == 0 {
            "ui.properties.end.start"
        } else {
            "ui.properties.end.end"
        }));
        let shared = same_of(objects, |o| cut_word(o, end));
        let shown = shared.map_or_else(|| self.varies(), str::to_owned);
        let mut chosen = shared;
        let mut degrees = objects
            .first()
            .map_or(DEFAULT_DEGREES, |o| cut_degrees(o, end));
        let mut angle_changed = false;
        let unit = self.doc.state().unit;
        let varies = self.varies();
        let angle = Measure::of("angle", unit);
        let angle_key = ui.scope_id().with(("member cut angle", ids, end));
        ui_kit::field_row(ui, &label, |ui| {
            ui_kit::dropdown(ui, ("member cut", ids, end), shown, |ui| {
                for word in CUT_WORDS {
                    ui_kit::pick(ui, &mut chosen, Some(word), word);
                }
            });
            if shared == Some("angle")
                && let Some(typed) = angle.edit(
                    ui,
                    angle_key,
                    Some(degrees),
                    varies,
                    &(-89.0..=89.0),
                    0.1,
                )
            {
                degrees = typed;
                angle_changed = true;
            }
        });
        if chosen != shared
            && let Some(word) = chosen
        {
            self.as_one_step(|doc| {
                for id in ids {
                    doc.change_opo_by_user(*id, |object| set_cut(object, end, word, degrees));
                }
            });
        } else if angle_changed {
            self.as_one_step(|doc| {
                for id in ids {
                    doc.change_opo_by_user(*id, |object| set_cut(object, end, "angle", degrees));
                }
            });
        }
    }

    /// A joint at one end of one beam: the partner's name, which selects it, and its kind, with
    /// a button that takes the joint off both beams.
    fn joint_row(&mut self, ui: &mut egui::Ui, id: u64, end: usize, record: JointRecord) {
        let kind = match record.kind {
            Joint::Mitre => "mitre",
            Joint::Butt => "butt",
        };
        // The partner by its name; an unnamed one by its kind, never by its id.
        let partner_label = self
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == record.with)
            .map(|o| o.name.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| {
                let column = self
                    .doc
                    .opo_object(record.with)
                    .is_some_and(|p| p.opo_type == COLUMN_TYPE);
                if column {
                    "an unnamed column"
                } else {
                    "an unnamed beam"
                }
                .to_owned()
            });
        let joint = self.text.render(&Message::with(
            "ui.properties.joint",
            vec![partner_label, kind.to_owned()],
        ));
        let remove = self
            .text
            .render(&Message::new("ui.properties.joint.remove"));
        let mut removing = false;
        ui.horizontal(|ui| {
            if ui.link(joint).clicked() {
                self.doc.select(&[record.with]);
            }
            if ui.button(remove).clicked() {
                removing = true;
            }
        });
        if removing {
            self.as_one_step(|doc| remove_joint(doc, id, end, record));
        }
    }

    /// A member's profile: the library's profiles and the document's own, in one list. Shown as
    /// the one profile they all have, or as varying.
    pub(crate) fn member_profile_row(
        &mut self,
        ui: &mut egui::Ui,
        ids: &[u64],
        objects: &[OpoObject],
        parameter: &Parameter,
    ) {
        let choices = member_profile::choices(&self.doc);
        let common = same_of(objects, |o| choice_of(&choices, &self.doc, o));
        let current = common.flatten();
        let shown = match (common, objects.first()) {
            (Some(_), Some(first)) => member_profile::shown(&self.doc, first),
            _ => self.varies(),
        };
        let mut chosen = current;
        ui.horizontal(|ui| {
            ui.label(&parameter.label);
            ui_kit::dropdown(ui, ("member profile", ids), shown, |ui| {
                for (index, (name, _)) in choices.iter().enumerate() {
                    ui_kit::pick(ui, &mut chosen, Some(index), name);
                }
            });
        });
        if chosen != current
            && let Some(choice) = chosen.and_then(|index| choices.get(index)).cloned()
        {
            self.as_one_step(|doc| choose_profile(doc, ids, &choice));
        }
    }

    /// The volume of the members, summed, when every one of them stands on an own profile.
    fn volume_row(&self, ui: &mut egui::Ui, ids: &[u64], objects: &[OpoObject]) {
        let volumes: Option<Vec<f64>> = ids
            .iter()
            .zip(objects)
            .map(|(id, object)| volume_m3(&self.doc, *id, object))
            .collect();
        let Some(volumes) = volumes else {
            return;
        };
        let shown = volume_text(&self.doc, volumes.iter().sum());
        let line = self
            .text
            .render(&Message::with("ui.properties.volume", vec![shown]));
        ui.label(line);
    }
}

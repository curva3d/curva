//! `ProfileFromCurve`: picks closed flat curves, one outline with the curves inside it as holes,
//! and makes them a profile of the document for columns and beams, with a name. A profile of that
//! name already is re-picked: its shape changes in one undo step, and its members are remade. The
//! base point is where a member's first point goes; Enter takes the centre of the outline's box.
//!
//! Points are in the model's unit in the picks and in millimetres in the profile.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, OwnProfileDraft, Recipe, StepDef, Value};
use curva_architecture::own_outline::{Outline, Pick, shape_of};
use curva_architecture::own_profile::Refusal;
use curva_document::{Document, closed_curve};
use curva_kernel::{Curve, Point};

/// The option that names the profile.
const PROFILE_NAME: &str = "Name";
/// The tolerance of the profile's points, in millimetres.
const TOLERANCE_MM: f64 = 0.001;

/// `ProfileFromCurve`, as the module says.
#[derive(Default)]
pub struct ProfileFromCurve;

/// One picked curve in millimetres: its drawn points, whether it closes, and the curve itself.
/// Any curve may be picked (a polyline, circle, arc, spline or joined curve), as long as it closes.
fn pick_of(curve: &Curve, scale: f64) -> Result<Pick, Refusal> {
    let closed = closed_curve(curve).map_err(|_| Refusal::Unreadable)?;
    let drawn = curve.sample().map_err(|_| Refusal::Unreadable)?;
    let grow = |p: Point| p.map(|c| c * scale);
    let scaled = curve
        .mapped_affine_keeping_kind(scaling(scale))
        .map_err(|_| Refusal::Unreadable)?;
    Ok(Pick {
        points: drawn.into_iter().map(grow).collect(),
        closed,
        curve: scaled,
    })
}

/// The affine map that scales by `factor` about the origin.
fn scaling(factor: f64) -> [[f64; 4]; 4] {
    [
        [factor, 0.0, 0.0, 0.0],
        [0.0, factor, 0.0, 0.0],
        [0.0, 0.0, factor, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// The picked curves, each in millimetres. A curve that is open is refused, since it has no inside.
fn picks(cx: &Context<'_>) -> Result<Vec<Pick>, Refusal> {
    let scale = cx.doc.state().unit.millimetres();
    let mut picks = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve())
            .ok_or(Refusal::Unreadable)?;
        let pick = pick_of(curve, scale)?;
        if !pick.closed {
            return Err(Refusal::Open);
        }
        picks.push(pick);
    }
    Ok(picks)
}

/// The first of "Profile", "Profile 2", "Profile 3", ... that no profile of the document has.
fn next_free_name(doc: &curva_document::Document) -> String {
    let taken = |candidate: &str| {
        doc.own_profiles()
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(candidate))
    };
    if !taken("Profile") {
        return "Profile".to_owned();
    }
    (2..)
        .map(|n| format!("Profile {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| "Profile".to_owned())
}

/// The outline the picks make, in millimetres in its own plane, or why they cannot be one.
fn outline_of(cx: &Context<'_>) -> Result<Outline, Refusal> {
    shape_of(&picks(cx)?, TOLERANCE_MM)
}

impl Recipe for ProfileFromCurve {
    const NAME: &'static str = "profilefromcurve";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(PROFILE_NAME, "Profile")];
    /// A name typed is for this profile only: each run starts from the next free name.
    const REMEMBER_NAME: bool = false;

    /// The next free name of a profile, shown as the prompt's default.
    fn default_name(doc: &Document, option: &str) -> Option<String> {
        (option == PROFILE_NAME).then(|| next_free_name(doc))
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![
            StepDef::objects("prompt.profile.curves")
                .curves()
                .offering(&[]),
            StepDef::point("prompt.profile.base")
                .optional()
                .offering(&[]),
            StepDef::accepting_options("prompt.profile.options").offering(&[PROFILE_NAME]),
        ]
    }

    /// The curves are checked as soon as they are picked: a refused set is asked again with the
    /// reason as the prompt.
    fn refusal(&self, cx: &Context<'_>) -> Option<Message> {
        if cx.values.len() != 1 {
            return None;
        }
        outline_of(cx)
            .err()
            .map(|reason| Message::new(reason.key()))
    }

    fn accepts(&self, cx: &Context<'_>) -> bool {
        self.refusal(cx).is_none()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.values.is_empty() {
            return Ok(Made::default());
        }
        // Until the picks are checked there is nothing to make; the refusal says why.
        let Ok(outline) = outline_of(cx) else {
            return Ok(Made::default());
        };
        // Until a name is typed, the name is the next free "Profile", "Profile 2", ... (its default).
        let name = cx.name(PROFILE_NAME).trim().to_owned();
        if name.is_empty() {
            return Err(Message::new(curva_document::NAME_EMPTY));
        }
        // A name that a profile already has re-picks that profile, and the done line says so.
        let repicks = cx
            .doc
            .own_profiles()
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&name));
        let scale = cx.doc.state().unit.millimetres();
        let base = match cx.values.get(1).and_then(Value::point) {
            Some(point) => outline.project(point.map(|c| c * scale)),
            None => outline.outline.bounds().map_or([0.0, 0.0], |(lo, hi)| {
                [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0]
            }),
        };
        let draft = OwnProfileDraft {
            name,
            outline: outline.outline,
            holes: outline.holes,
            base,
        };
        Ok(Made {
            edits: vec![Edit::OwnProfile(draft)],
            message: (!cx.previewing).then(|| {
                Message::new(if repicks {
                    "done.profile_repicked"
                } else {
                    "done.profile"
                })
            }),
            ..Made::default()
        })
    }
}

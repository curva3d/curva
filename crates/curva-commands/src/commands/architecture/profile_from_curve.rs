//! `ProfileFromCurve`: picks closed flat polylines, one outline with the curves inside it as holes,
//! and makes them a profile of the document for columns and beams, with a name. A profile of that
//! name already is re-picked: its shape changes in one undo step, and its members are remade. The
//! base point is where a member's first point goes; Enter takes the centre of the outline's box.
//!
//! Points are in the model's unit in the picks and in millimetres in the profile.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, OwnProfileDraft, Recipe, StepDef, Value};
use curva_architecture::own_outline::{Outline, shape_of};
use curva_architecture::own_profile::{Point3, Refusal, bounding_centre};
use curva_document::ProfileCurve;
use curva_kernel::Curve;

/// The option that names the profile.
const PROFILE_NAME: &str = "Name";
/// The tolerance of the profile's points, in millimetres.
const TOLERANCE_MM: f64 = 0.001;

/// `ProfileFromCurve`, as the module says.
#[derive(Default)]
pub struct ProfileFromCurve;

/// The picked curves as loops of points in millimetres, with whether each is closed. A curve
/// that is not a polyline is refused, since its corners are not known.
fn loops(cx: &Context<'_>) -> Result<(Vec<Vec<Point3>>, Vec<bool>), Refusal> {
    let scale = cx.doc.state().unit.millimetres();
    let mut points = Vec::new();
    let mut closed = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve());
        let Some(Curve::Polyline {
            points: corners,
            closed: is_closed,
        }) = curve
        else {
            return Err(Refusal::NotPolyline);
        };
        points.push(corners.iter().map(|p| p.map(|c| c * scale)).collect());
        closed.push(*is_closed);
    }
    Ok((points, closed))
}

/// The outline the picks make, in millimetres in its own plane, or why they cannot be one.
fn outline_of(cx: &Context<'_>) -> Result<Outline, Refusal> {
    let (points, closed) = loops(cx)?;
    shape_of(&points, &closed, TOLERANCE_MM)
}

/// The outline and holes as the profile keeps them. Until the curves themselves are kept, each
/// is the closed polyline of its points.
fn profile_curves(outline: &Outline) -> Option<(ProfileCurve, Vec<ProfileCurve>)> {
    let outer = ProfileCurve::from_polygon(&outline.outline)?;
    let holes = outline
        .holes
        .iter()
        .map(|hole| ProfileCurve::from_polygon(hole))
        .collect::<Option<Vec<_>>>()?;
    Some((outer, holes))
}

impl Recipe for ProfileFromCurve {
    const NAME: &'static str = "profilefromcurve";
    const OPTIONS: &'static [OptionDef] = &[OptionDef::name(PROFILE_NAME, "Profile")];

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
        let name = cx.name(PROFILE_NAME).trim().to_owned();
        if name.is_empty() {
            return Err(Message::new(curva_document::NAME_EMPTY));
        }
        let scale = cx.doc.state().unit.millimetres();
        let base = match cx.values.get(1).and_then(Value::point) {
            Some(point) => outline.project(point.map(|c| c * scale)),
            None => bounding_centre(&outline.outline),
        };
        let Some((outer, holes)) = profile_curves(&outline) else {
            return Ok(Made::default());
        };
        let draft = OwnProfileDraft {
            name,
            outline: outer,
            holes,
            base,
        };
        Ok(Made {
            edits: vec![Edit::OwnProfile(draft)],
            message: (!cx.previewing).then(|| Message::new("done.profile")),
            ..Made::default()
        })
    }
}

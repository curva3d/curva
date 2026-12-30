//! The record of a Patch: which way its surface was made (`PatchMethod`), so that a remake takes
//! the same way. A boundary of three or four curves is one surface through them; any other is
//! a fitted surface trimmed to it, or the pieces patched when that fails.

use crate::Shape;
use crate::history::{LoftInput, PATCH, Recipe};
use curva_kernel::{Body, Curve, KernelError};
use serde::{Deserialize, Serialize};

/// The way a patch was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PatchMethod {
    /// One surface through three or four sides.
    Edges,
    /// A fitted surface trimmed to the boundary.
    Fitted,
    /// The pieces of the boundary patched together, with the fallback's offset.
    Patched,
}

/// The options of a patch: the method, and for a fitted surface its spans each way and stiffness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PatchOptions {
    /// The way it was made.
    pub method: PatchMethod,
    /// Spans each way, for a fitted surface.
    #[serde(default)]
    pub spans: usize,
    /// Stiffness, for a fitted surface.
    #[serde(default)]
    pub stiffness: f64,
}

/// The pieces of a single closed curve, or the boundary as it is.
fn pieces(boundary: &[Curve]) -> Vec<Curve> {
    match boundary {
        [single] => single.exploded().unwrap_or_else(|| boundary.to_vec()),
        _ => boundary.to_vec(),
    }
}

/// The surface through `boundary` by `method`, with the offset when it was patched.
pub fn patch_body(boundary: &[Curve], options: &PatchOptions) -> Option<(Body, f64)> {
    let parts = pieces(boundary);
    match options.method {
        PatchMethod::Edges => Body::from_edges(&parts).ok().map(|b| (b, 0.0)),
        PatchMethod::Fitted => Body::fitted_patch(boundary, options.spans, options.stiffness)
            .ok()
            .map(|b| (b, 0.0)),
        PatchMethod::Patched => Body::patched(&parts).ok(),
    }
}

/// Makes the patch of `boundary` the way Patch always has: one surface through three or four
/// sides, else a fitted surface, else the pieces patched. When `general` is set (the spans or the
/// stiffness were given), the three- and four-sided boundaries take the fitted surface too, so
/// those options apply to every boundary. Returns the body, the offset and the options that make
/// it again.
///
/// # Errors
/// Returns the kernel's error when none of the ways can make a surface.
pub fn make_patch(
    boundary: &[Curve],
    spans: usize,
    stiffness: f64,
    general: bool,
) -> Result<(Body, f64, PatchOptions), KernelError> {
    let parts = pieces(boundary);
    let edges = (!general && (3..=4).contains(&parts.len()))
        .then(|| Body::from_edges(&parts).ok())
        .flatten();
    if let Some(body) = edges {
        let options = PatchOptions {
            method: PatchMethod::Edges,
            spans,
            stiffness,
        };
        return Ok((body, 0.0, options));
    }
    if let Ok(body) = Body::fitted_patch(boundary, spans, stiffness) {
        let options = PatchOptions {
            method: PatchMethod::Fitted,
            spans,
            stiffness,
        };
        return Ok((body, 0.0, options));
    }
    let (body, off) = Body::patched(&parts)?;
    let options = PatchOptions {
        method: PatchMethod::Patched,
        spans,
        stiffness,
    };
    Ok((body, off, options))
}

impl Recipe {
    /// A surface patched through the boundary curves `inputs`, made the way `options` say.
    #[must_use]
    pub fn patch(inputs: &[u64], options: &PatchOptions) -> Self {
        Self::new(
            PATCH,
            options,
            inputs.iter().map(|id| LoftInput::Linked(*id)).collect(),
        )
    }

    /// The surface this record makes from its boundary `inputs`, if it can be made.
    pub(crate) fn make_patch_from(&self, inputs: &[&Shape]) -> Option<Shape> {
        let options: PatchOptions = self.options_as()?;
        let curves = inputs
            .iter()
            .map(|shape| shape.curve().cloned())
            .collect::<Option<Vec<_>>>()?;
        let (body, _) = patch_body(&curves, &options)?;
        Some(Shape::Body(body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Document;

    fn square(z: f64) -> Curve {
        Curve::polyline(
            vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [10.0, 10.0, z],
                [0.0, 10.0, 0.0],
            ],
            true,
        )
        .unwrap()
    }

    #[test]
    fn four_sides_are_recorded_as_one_surface() {
        let (_, _, options) = make_patch(&[square(3.0)], 10, 1.0, false).unwrap();
        assert_eq!(options.method, PatchMethod::Edges);
    }

    /// With the spans or stiffness given, a four-sided boundary takes the fitted surface, which uses them.
    #[test]
    fn given_spans_take_the_general_way_through_four_sides() {
        let (_, _, options) = make_patch(&[square(3.0)], 30, 1.0, true).unwrap();
        assert_ne!(options.method, PatchMethod::Edges);
        assert_eq!(options.spans, 30);
    }

    #[test]
    fn a_patch_follows_its_boundary_when_it_moves() {
        let mut doc = Document::default();
        doc.set_recording_history(true);
        let id = doc.add(square(3.0));
        let (body, _, options) = make_patch(&[square(3.0)], 10, 1.0, false).unwrap();
        let recipe = Recipe::patch(&[id], &options);
        let patch = doc.add_shape(Shape::Body(body));
        doc.record_recipe(patch, recipe);
        doc.translate(&[id], [0.0, 0.0, 5.0]);
        doc.refresh_history();
        let shape = doc.state().objects.iter().find(|o| o.id == patch).unwrap();
        let (low, _) = shape.shape.body().unwrap().bounds().unwrap();
        assert!(low[2] > 4.5, "remade with the boundary: {low:?}");
    }
}

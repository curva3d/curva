//! Which side a revolved surface faces, as in Rhino 8 (measured with `-Revolve`, 30 November
//! 2026): its U runs round the axis, right-handed, and its V along the profile the way it was
//! drawn, so it faces U × V. A line drawn from a cone's rim to its tip makes a cone facing
//! inward, and one drawn from the tip outward. solidcore makes the same cone either way, so
//! Curva turns the sheet over where it faces the other way. ToSubD reads the side back to tell
//! which way the profile ran.

use crate::record::Shell;
use crate::{Body, Curve, KernelError, NurbsSurface, Point, Spline, cross, dot, sub};

/// `body`, made by turning `profile` about the line through `origin` along the unit `axis`,
/// turned over if needed so that it faces as Rhino's revolved surface does.
pub(crate) fn facing_as_rhino(
    body: Body,
    profile: &Curve,
    origin: Point,
    axis: Point,
) -> Result<Body, KernelError> {
    let spline = Spline::of(profile)?;
    let (a, b) = spline.domain();
    let middle = spline.point((a + b) / 2.0);
    let along = spline.derivative((a + b) / 2.0);
    let r = sub(middle, origin);
    let radial: Point = std::array::from_fn(|i| r[i] - axis[i] * dot(r, axis));
    if dot(radial, radial) < 1e-18 {
        return Ok(body);
    }
    let want = cross(cross(axis, radial), along);
    match facing_near(&body, middle)? {
        Some(normal) if dot(normal, want) < 0.0 => body.turned_over(),
        _ => Ok(body),
    }
}

/// The way `body` faces at its surface point nearest `near`: the surface's own normal there,
/// turned round for a face its shell uses backwards.
fn facing_near(body: &Body, near: Point) -> Result<Option<Point>, KernelError> {
    let record = body.portable_record()?;
    let mut forward = vec![true; record.faces.len()];
    for shell in &record.shells {
        if let Shell::Faces { faces, .. } = shell {
            for f in faces {
                if let Some(slot) = forward.get_mut(f.face as usize) {
                    *slot = f.forward;
                }
            }
        }
    }
    let mut best: Option<(f64, Point)> = None;
    for (face, &forward) in forward.iter().enumerate() {
        let Ok(surface) = NurbsSurface::of_face(&record, face) else {
            continue;
        };
        let [[u0, u1], [v0, v1]] = surface.domain();
        const STEPS: usize = 32;
        for i in 0..=STEPS {
            for j in 0..=STEPS {
                let u = u0 + (u1 - u0) * i as f64 / STEPS as f64;
                let v = v0 + (v1 - v0) * j as f64 / STEPS as f64;
                let p = surface.point(u, v);
                let gap = dot(sub(p, near), sub(p, near));
                if best.is_none_or(|(held, _)| gap < held) {
                    let n = surface.normal(u, v);
                    best = Some((gap, if forward { n } else { n.map(|x| -x) }));
                }
            }
        }
    }
    Ok(best.map(|(_, normal)| normal))
}

#[cfg(test)]
mod tests {
    use crate::{Body, Curve};

    fn cone_normal_at_middle(profile: Vec<[f64; 3]>) -> [f64; 3] {
        let line = Curve::polyline(profile, false).unwrap();
        let tau = std::f64::consts::TAU;
        let body = Body::revolved(&[line], [0.0; 3], [0.0, 0.0, 1.0], tau, false).unwrap();
        super::facing_near(&body, [1.0, 0.0, 2.0]).unwrap().unwrap()
    }

    #[test]
    fn a_revolved_cone_faces_as_rhinos_does_whichever_way_its_profile_ran() {
        // Rhino 8 at (1, 0, 2): drawn from the rim (2, 0, 4) to the tip the cone faces inward
        // and up, (-0.894, 0, 0.447); drawn from the tip, outward and down.
        let rim_first = cone_normal_at_middle(vec![[2.0, 0.0, 4.0], [0.0, 0.0, 0.0]]);
        assert!(rim_first[0] < -0.89 && rim_first[2] > 0.44, "{rim_first:?}");
        let tip_first = cone_normal_at_middle(vec![[0.0, 0.0, 0.0], [2.0, 0.0, 4.0]]);
        assert!(tip_first[0] > 0.89 && tip_first[2] < -0.44, "{tip_first:?}");
    }
}

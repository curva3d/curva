//! What the stretching commands share for `Copy`, `Rigid` and `WorldCoordinates`, as in Rhino 8.
//!
//! `Copy` stretches a copy and leaves the objects. `Rigid` moves each object without stretching it:
//! measured on 14 December, a line from (2,3) to (4,3) stretched by 2 along X about the origin goes
//! to (5,3)-(7,3), since its middle (3,3) goes to (6,3) and the line moves by that difference. A
//! circle of radius 1 at (2,0) stays a circle of radius 1, now at (4,0). With X 2 and Y 3 the same
//! line goes to (5,9)-(7,9). `WorldCoordinates` takes the world's directions rather than the
//! construction plane's.

use crate::commands::edit::support::{bounds_of, middle};
use crate::{Kind, Message, Request};
use curva_document::blocks::{PLACED_AS_IS, Placement, followed_by, stretched_by};
use curva_document::opo::PATH;
use curva_document::{Document, Shape};
use curva_kernel::{Curve, KernelError, Point, dot, sub};

/// The words typed at a prompt that set each option.
pub(crate) const COPY: &str = "Copy";
pub(crate) const RIGID: &str = "Rigid";
pub(crate) const WORLD: &str = "WorldCoordinates";

/// The option states a command remembers for its document, each under its own prefix.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Options {
    /// Whether copies are stretched, leaving the objects where they were.
    pub(crate) copy: bool,
    /// Whether each object moves without being stretched.
    pub(crate) rigid: bool,
    /// Whether the directions are the world's rather than the construction plane's.
    pub(crate) world: bool,
}

impl Options {
    /// The states remembered under `prefix`, such as `scale1d`.
    pub(crate) fn read(doc: &Document, prefix: &str) -> Self {
        let set = |name: &str| {
            doc.remembered(&format!("{prefix}.{name}"))
                .is_some_and(|value| value != 0.0)
        };
        Self {
            copy: set("copy"),
            rigid: set("rigid"),
            world: set("world"),
        }
    }

    /// Flips the option `word` typed at a prompt, if it is one of these, and remembers the result.
    pub(crate) fn toggle(doc: &mut Document, prefix: &str, word: &str) {
        let name = match word {
            COPY => "copy",
            RIGID => "rigid",
            WORLD => "world",
            _ => return,
        };
        let key = format!("{prefix}.{name}");
        let on = doc.remembered(&key).is_some_and(|value| value != 0.0);
        doc.remember(&key, f64::from(u8::from(!on)));
    }
}

/// The point `p` stretched about `origin` by each `(axis, factor)` in turn. The axes are at right
/// angles, so the order does not change the result.
pub(crate) fn stretch_point(p: Point, origin: Point, along: &[(Point, f64)]) -> Point {
    along.iter().fold(p, |q, (axis, factor)| {
        let reach = dot(sub(q, origin), *axis) * (factor - 1.0);
        std::array::from_fn(|k| q[k] + axis[k] * reach)
    })
}

/// The objects `ids` moved, not stretched, as `Rigid` does: each moves by how far its middle goes
/// under `map`, so its size and shape stay. Objects with no extent are left out.
pub(crate) fn moved_rigidly(
    doc: &Document,
    ids: &[u64],
    map: impl Fn(Point) -> Point,
) -> Vec<(u64, Shape)> {
    doc.state()
        .objects
        .iter()
        .filter(|o| ids.contains(&o.id))
        .filter_map(|o| {
            let centre = middle(bounds_of(doc, o)?);
            let by = sub(map(centre), centre);
            Some((o.id, o.shape.translated(by)))
        })
        .collect()
}

/// The new shapes of the walls and other OPO objects among `ids` that a stretch by `along`, about
/// `origin`, makes: their points stretched, and their height and base offset scaled by the
/// vertical factor of the stretch, so they stay as they are unless the vertical is covered. Their
/// layer thicknesses stay the same, as a construction does. The doors and windows in a stretched
/// wall come with it, each at the same fraction of the wall's length along the wall, with its size
/// kept. A door or window whose wall is not stretched is not in the list.
pub(crate) fn opo_stretched(
    doc: &Document,
    ids: &[u64],
    origin: Point,
    along: &[(Point, f64)],
) -> Vec<(u64, Shape)> {
    let m = stretch_placement(origin, along);
    let mut made = Vec::new();
    for (id, opo) in doc.state().objects.iter().filter_map(|o| match &o.shape {
        Shape::Opo(opo) if ids.contains(&o.id) && opo.host.is_none() => Some((o.id, opo)),
        _ => None,
    }) {
        let stretched = opo.stretched(&m);
        let before = opo.inputs.get(PATH).map_or(0.0, |path| path_length(path));
        let after = stretched
            .inputs
            .get(PATH)
            .map_or(0.0, |path| path_length(path));
        let ratio = if before > f64::EPSILON {
            after / before
        } else {
            1.0
        };
        for door in doc.hosted_by(id) {
            let Some(mut hosted) = doc.opo_object(door).cloned() else {
                continue;
            };
            if let Some(host) = hosted.host.as_mut() {
                host.distance *= ratio;
            }
            made.push((door, Shape::Opo(hosted)));
        }
        made.push((id, Shape::Opo(stretched)));
    }
    made
}

/// The stretch by `along`, about `origin`, as one placement: what a wall's points and its shape
/// take under it.
pub(crate) fn stretch_placement(origin: Point, along: &[(Point, f64)]) -> Placement {
    along.iter().fold(PLACED_AS_IS, |m, (axis, factor)| {
        followed_by(&m, &stretched_by(origin, *axis, *factor))
    })
}

/// The length of a path through its points, in three dimensions.
fn path_length(path: &[Point]) -> f64 {
    path.windows(2)
        .map(|pair| dot(sub(pair[1], pair[0]), sub(pair[1], pair[0])).sqrt())
        .sum()
}

/// The message that ends a stretch: how many of `ids` it stretched, what stayed the same, and how
/// many it left alone, with why, so that none is skipped silently.
pub(crate) fn stretch_report(ids: &[u64], made: &[(u64, Shape)]) -> Message {
    let stretched = ids
        .iter()
        .filter(|id| made.iter().any(|(made_id, _)| made_id == *id))
        .count();
    let left = ids.len().saturating_sub(stretched);
    let walls = made
        .iter()
        .any(|(_, shape)| matches!(shape, Shape::Opo(opo) if opo.host.is_none()));
    let doors = made
        .iter()
        .any(|(_, shape)| matches!(shape, Shape::Opo(opo) if opo.host.is_some()));
    let key = match (walls, doors, left > 0) {
        (false, _, false) => "done.scale",
        (false, _, true) => "done.scale_left",
        (true, false, false) => "done.scale_walls",
        (true, false, true) => "done.scale_walls_left",
        (true, true, false) => "done.scale_doors",
        (true, true, true) => "done.scale_doors_left",
    };
    let mut args = vec![stretched.to_string()];
    if left > 0 {
        args.push(left.to_string());
        args.push(LEFT_ALONE.to_owned());
    }
    Message::with(key, args)
}

/// Why a stretch leaves some of the objects it was given alone.
const LEFT_ALONE: &str =
    "doors and windows without a stretched wall, and objects this command does not stretch";

/// Puts the new shapes in place of their objects, and returns the ids that now hold them. For a
/// copy, adds them as new objects on the objects' layers and leaves the objects as they were.
pub(crate) fn put(doc: &mut Document, made: Vec<(u64, Shape)>, copy: bool) -> Vec<u64> {
    made.into_iter()
        .map(|(id, shape)| {
            if copy {
                let layer = doc.layer_of(id);
                doc.add_shape_on(shape, layer)
            } else {
                doc.replace_shape(id, shape);
                id
            }
        })
        .collect()
}

/// The stretch of a curve by a factor along each axis in turn, about the origin.
pub(crate) fn stretched_curve(
    curve: &Curve,
    origin: Point,
    axes: &[Point; 3],
    factors: &[f64],
) -> Result<Curve, KernelError> {
    let mut made = curve.clone();
    for (axis, factor) in axes.iter().zip(factors) {
        if (factor - 1.0).abs() > f64::EPSILON {
            made = made.stretched(origin, *axis, *factor)?;
        }
    }
    Ok(made)
}

/// The same stretch for any object: a body, a curve, or an affine map placed on an instance,
/// text, a mesh or a SubD cage.
pub(crate) fn stretched_shape(
    shape: &Shape,
    origin: Point,
    axes: &[Point; 3],
    factors: &[f64],
) -> Result<Shape, KernelError> {
    match shape {
        Shape::Curve(curve) => Ok(Shape::Curve(stretched_curve(curve, origin, axes, factors)?)),
        Shape::Body(body) => {
            let mut made = body.clone();
            for (axis, factor) in axes.iter().zip(factors) {
                if (factor - 1.0).abs() > f64::EPSILON {
                    made = made.stretched(origin, *axis, *factor)?;
                }
            }
            Ok(Shape::Body(made))
        }
        Shape::Instance(_)
        | Shape::Opo(_)
        | Shape::Annotation(_)
        | Shape::Mesh(_)
        | Shape::SubD(_) => {
            // The stretch as one affine map, placed on the instance, the text, the mesh or the
            // SubD's cage.
            let stretch = |v: Point| -> Point {
                let mut p = v;
                for (axis, factor) in axes.iter().zip(factors) {
                    let along = dot(p, *axis) * (factor - 1.0);
                    p = std::array::from_fn(|k| p[k] + axis[k] * along);
                }
                p
            };
            let image = |v: Point| -> [f64; 4] {
                let p = stretch(v);
                [p[0], p[1], p[2], 0.0]
            };
            let moved = stretch(origin);
            let map = [
                image([1.0, 0.0, 0.0]),
                image([0.0, 1.0, 0.0]),
                image([0.0, 0.0, 1.0]),
                [
                    origin[0] - moved[0],
                    origin[1] - moved[1],
                    origin[2] - moved[2],
                    1.0,
                ],
            ];
            curva_document::blocks::shape_placed(shape, &map)
                .ok_or_else(|| KernelError("could not stretch the block".to_owned()))
        }
    }
}

/// The words that answer a stretch prompt. `WorldCoordinates` is offered only where it applies.
fn words(world: bool) -> Vec<&'static str> {
    if world {
        vec![COPY, WORLD, RIGID]
    } else {
        vec![COPY, RIGID]
    }
}

/// Each option's state as the prompt text shows it, in the order of [`words`].
fn states(options: Options, world: bool) -> Vec<String> {
    let yes_no = |on: bool| String::from(if on { "Yes" } else { "No" });
    let mut shown = vec![yes_no(options.copy)];
    if world {
        shown.push(yes_no(options.world));
    }
    shown.push(yes_no(options.rigid));
    shown
}

/// The question `key`, expecting `kind`, with the options it accepts and their states.
pub(crate) fn request(
    key: &'static str,
    kind: Kind,
    preview: Vec<Point>,
    options: Options,
    world: bool,
) -> Request {
    Request {
        prompt: Message::with(key, states(options, world)),
        options: words(world),
        preview,
        ..Request::new(key, kind)
    }
}

#[cfg(test)]
mod tests {
    use super::stretch_point;

    #[test]
    fn stretches_along_each_axis_about_the_origin() {
        let along = [([1.0, 0.0, 0.0], 2.0), ([0.0, 1.0, 0.0], 3.0)];
        assert_eq!(
            stretch_point([2.0, 2.0, 1.0], [1.0, 0.0, 0.0], &along),
            [3.0, 6.0, 1.0]
        );
    }
}

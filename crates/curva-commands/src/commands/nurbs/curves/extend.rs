//! The `Extend` command.

use super::support::*;
use crate::Message;
use crate::commands::arguments::*;
use crate::commands::{curve_at, curves_of};
use crate::recipe::{Context, Derived, Made, OptionDef, Recipe, StepDef, Value, on_curve};
use curva_document::Shape;
use curva_kernel::{Curve, KernelError, Point, Spline, cross, gap, sub, unit};

/// The ways Extend carries a curve on, as Rhino's `Type`.
const TYPES: [&str; 4] = ["Natural", "Line", "Arc", "Smooth"];
/// Whether the extension becomes part of the curve, as Rhino's `Join`.
const JOINS: [&str; 2] = ["Merge", "No"];

/// How Extend carries a curve on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// As the curve is: a line straight on, an arc round its circle, others by their own end
    /// span (Rhino's default).
    Natural,
    Line,
    Arc,
    Smooth,
}

/// The piece that carries `curve` on past its end by about `by` (a length), running on from
/// that end.
fn extension(curve: &Curve, by: f64, reach: Reach) -> Result<Curve, KernelError> {
    let reach = match (reach, curve) {
        (Reach::Natural, Curve::Line { .. } | Curve::Arc { .. }) => Reach::Arc,
        (Reach::Natural, _) => Reach::Smooth,
        (other, _) => other,
    };
    if reach != Reach::Arc {
        // The engine's extension: straight along the end tangent, or the curve's own end span
        // carried on, joined into one curve.
        let how = if reach == Reach::Line {
            curva_kernel::Carry::Tangent
        } else {
            curva_kernel::Carry::Natural
        };
        let whole = curve.extended_by(false, by, how)?;
        let end = curve
            .sample()?
            .last()
            .copied()
            .ok_or_else(|| KernelError("an empty curve".to_owned()))?;
        return whole
            .cut_at(&[end])?
            .pop()
            .ok_or_else(|| KernelError("could not extend the curve".to_owned()));
    }
    // CUSTOM KERNEL OPERATION: arc-extension
    // The engine has no arc extension: an arc keeping the end's curvature, or a line where the
    // curve is straight there.
    let spline = Spline::of(curve)?;
    let (end, d1, d2) = spline.end_derivatives();
    let t =
        unit(d1).ok_or_else(|| KernelError("the curve has no direction at its end".to_owned()))?;
    let speed = length(d1);
    let bend = cross(d1, d2);
    let curvature = length(bend) / speed.powi(3);
    if curvature < 1e-9 {
        return Curve::line(end, plus(end, t, by));
    }
    let radius = 1.0 / curvature;
    let inward = unit(cross(bend, d1)).unwrap_or([0.0; 3]);
    let centre = plus(end, inward, radius);
    let x = unit(sub(end, centre)).unwrap_or([1.0, 0.0, 0.0]);
    let angle = (by / radius).min(std::f64::consts::PI * 1.9);
    let tip = plus(
        plus(centre, x, radius * angle.cos()),
        t,
        radius * angle.sin(),
    );
    Curve::arc(centre, end, tip, x, t)
}

/// `curve` with `piece` (running on from its end) made part of it, as Rhino's `Join=Merge`: a
/// line stays a line and an arc an arc where the piece carries it straight on or round its own
/// circle, others become one curve.
fn merged(curve: &Curve, piece: &Curve) -> Result<Curve, KernelError> {
    match (curve, piece) {
        (Curve::Line { start, .. }, Curve::Line { end, .. }) => Curve::line(*start, *end),
        (
            Curve::Arc {
                centre,
                radius,
                x,
                y,
                sweep,
            },
            Curve::Arc {
                centre: c,
                radius: r,
                sweep: more,
                ..
            },
        ) if gap(*centre, *c) < 1e-9 * radius.max(1.0) && (radius - r).abs() < 1e-9 => {
            Ok(Curve::Arc {
                centre: *centre,
                radius: *radius,
                x: *x,
                y: *y,
                sweep: (sweep + more).min(std::f64::consts::TAU),
            })
        }
        _ => Spline::of(&Curve::compound(vec![curve.clone(), piece.clone()])?)?.to_curve(),
    }
}

/// The piece carrying the curve on from its end until it first reaches a boundary, if it does.
fn to_boundary(curve: &Curve, boundaries: &[Curve], reach: Reach) -> Option<Curve> {
    // Far enough to cross any boundary: twenty times the size of everything involved.
    let mut low = [f64::INFINITY; 3];
    let mut high = [f64::NEG_INFINITY; 3];
    for points in std::iter::once(curve)
        .chain(boundaries)
        .filter_map(|c| c.sample().ok())
    {
        for p in points {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
    }
    let far = (gap(low, high) * 20.0).max(1.0);
    let piece = extension(curve, far, reach).ok()?;
    let mut best: Option<(f64, Curve)> = None;
    for boundary in boundaries {
        let Ok(hits) = curva_kernel::crossings(&piece, boundary) else {
            continue;
        };
        for hit in hits {
            let Some(first) = piece.cut_at(&[hit]).ok().and_then(|p| p.into_iter().next()) else {
                continue;
            };
            let reached = first.length().unwrap_or(f64::INFINITY);
            if reached > 1e-9 && best.as_ref().is_none_or(|(d, _)| reached < *d) {
                best = Some((reached, first));
            }
        }
    }
    best.map(|(_, first)| first)
}

/// `Extend`, as Rhino's: lengthens each curve picked to the boundary curves, or, when Enter is
/// pressed instead of choosing boundaries, by a length. The end extended is the one nearer where
/// the curve was picked (#844). `Type=Natural` carries a line straight on, an arc round its
/// circle and other curves by their own shape; `Line`, `Arc` and `Smooth` carry every curve on
/// one way. `Join=Merge` keeps each curve one curve; `Join=No` adds the extension as a curve of
/// its own.
#[derive(Default)]
pub struct Extend;

impl Extend {
    fn reach(cx: &Context<'_>) -> Reach {
        match cx.name("Type").as_str() {
            "Line" => Reach::Line,
            "Arc" => Reach::Arc,
            "Smooth" => Reach::Smooth,
            _ => Reach::Natural,
        }
    }

    /// Where the picks start among the answers: after the boundaries, and the length if asked.
    fn first_pick(cx: &Context<'_>) -> usize {
        if cx.values.first() == Some(&Value::Empty) {
            2
        } else {
            1
        }
    }
}

impl Recipe for Extend {
    const NAME: &'static str = "extend";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name("Type", "Natural"),
        OptionDef::name("Join", "Merge"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            "Type" => Some(TYPES.map(str::to_owned).to_vec()),
            "Join" => Some(JOINS.map(str::to_owned).to_vec()),
            _ => None,
        }
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![
            StepDef::objects("prompt.extend.boundary")
                .curves()
                .optional(),
        ];
        if cx.values.first() == Some(&Value::Empty) {
            steps.push(StepDef::number("prompt.extend.length").remembered("Length", 10.0));
        }
        // One curve picked at a time, until Enter, as Rhino asks.
        let first = Self::first_pick(cx);
        if cx.values.len() >= first {
            for k in first..=cx.values.len() {
                if k > first && cx.values[k - 1] == Value::Empty {
                    break;
                }
                let pick = StepDef::pick("prompt.extend.curves");
                steps.push(if k > first { pick.optional() } else { pick });
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let picks: Vec<Point> = cx.values[Self::first_pick(cx).min(cx.values.len())..]
            .iter()
            .filter_map(Value::point)
            .collect();
        let by = if cx.values.first() == Some(&Value::Empty) {
            let Some(by) = number(cx, 1) else {
                return Ok(Made::default());
            };
            if by <= 0.0 {
                return Err(Message::new("error.bad_distance"));
            }
            Some(by)
        } else {
            None
        };
        let boundaries: Vec<Curve> = curves_of(cx.doc, objects(cx, 0))
            .into_iter()
            .map(|(_, c)| c)
            .collect();
        let (reach, merge) = (Self::reach(cx), cx.name("Join") != "No");
        // Each curve as extended so far, so a second pick of it extends what the first made.
        let mut done: Vec<(u64, Curve)> = Vec::new();
        let mut made = Made::default();
        for at in picks {
            let Some((id, picked)) =
                curve_at(cx.doc, at, on_curve(cx.doc.state().unit)).map_err(|e| failed(&e))?
            else {
                continue;
            };
            let curve = done
                .iter()
                .find(|(d, _)| *d == id)
                .map_or(picked, |(_, c)| c.clone());
            let at_end = picked_end(&Spline::of(&curve).map_err(|e| failed(&e))?, at);
            let work = if at_end {
                curve.clone()
            } else {
                curve.reversed()
            };
            let piece = match by {
                Some(by) => Some(extension(&work, by, reach).map_err(|e| failed(&e))?),
                None => to_boundary(&work, &boundaries, reach),
            };
            let Some(piece) = piece else { continue };
            if !merge {
                let piece = if at_end { piece } else { piece.reversed() };
                made.derived.push(Derived {
                    shape: Shape::Curve(piece),
                    from: id,
                    history: None,
                });
                continue;
            }
            let whole = merged(&work, &piece).map_err(|e| failed(&e))?;
            let whole = if at_end { whole } else { whole.reversed() };
            done.retain(|(d, _)| *d != id);
            done.push((id, whole));
        }
        let count = done.len() + made.derived.len();
        made.replace = done
            .into_iter()
            .map(|(id, c)| (id, Shape::Curve(c)))
            .collect();
        made.message = Some(Message::with("done.extend", vec![count.to_string()]));
        Ok(made)
    }
}

#[cfg(test)]
mod tests {
    use curva_document::Document;
    use curva_kernel::Curve;

    fn curve_of(doc: &Document, id: u64) -> Curve {
        let object = doc.state().objects.iter().find(|o| o.id == id).unwrap();
        object.curve().unwrap().clone()
    }

    #[test]
    fn extend_by_a_length_and_to_a_boundary() {
        let mut doc = Document::default();
        let line = doc.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extend");
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "3");
        processor.click(&mut doc, [4.9, 0.0, 0.0]);
        processor.submit(&mut doc, "");
        assert!((curve_of(&doc, line).length().unwrap() - 8.0).abs() < 1e-6);
        // To a boundary: a wall at x = 12.
        let mut doc = Document::default();
        let wall = doc.add(Curve::line([12.0, -5.0, 0.0], [12.0, 5.0, 0.0]).unwrap());
        let line = doc.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extend");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        processor.click(&mut doc, [4.0, 0.0, 0.0]);
        processor.submit(&mut doc, "");
        let extended = curve_of(&doc, line);
        assert!(matches!(extended, Curve::Line { .. }), "one line");
        assert!((extended.length().unwrap() - 12.0).abs() < 1e-6);
    }

    #[test]
    fn an_arc_extends_round_its_circle_as_one_arc_at_the_end_picked() {
        // Rhino 8 (#844): Type=Natural, Join=Merge, the arc picked near 0,5,0 gives one arc,
        // length 11.071487, from 5,0,0 to -3,4,0.
        let mut doc = Document::default();
        let wall = doc.add(Curve::line([-3.0, -10.0, 0.0], [-3.0, 10.0, 0.0]).unwrap());
        let arc = doc.add(
            Curve::arc(
                [0.0; 3],
                [5.0, 0.0, 0.0],
                [0.0, 5.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            )
            .unwrap(),
        );
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extend");
        doc.select(&[wall]);
        processor.submit(&mut doc, "");
        let at = 85f64.to_radians();
        processor.click(&mut doc, [5.0 * at.cos(), 5.0 * at.sin(), 0.0]);
        processor.submit(&mut doc, "");
        let extended = curve_of(&doc, arc);
        assert!(matches!(extended, Curve::Arc { .. }), "{extended:?}");
        let length = extended.length().unwrap();
        assert!((length - 11.071_487).abs() < 1e-5, "{length}");
        let ends = extended.sample().unwrap();
        let (first, last) = (ends[0], ends[ends.len() - 1]);
        assert!(
            curva_kernel::gap(first, [5.0, 0.0, 0.0]) < 1e-6,
            "{first:?}"
        );
        assert!(curva_kernel::gap(last, [-3.0, 4.0, 0.0]) < 1e-6, "{last:?}");
        assert_eq!(doc.state().objects.len(), 2);
    }

    #[test]
    fn join_no_adds_the_extension_as_a_curve_of_its_own() {
        let mut doc = Document::default();
        doc.add(Curve::line([0.0; 3], [5.0, 0.0, 0.0]).unwrap());
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "extend");
        processor.submit(&mut doc, "Join");
        processor.submit(&mut doc, "No");
        processor.submit(&mut doc, "");
        processor.submit(&mut doc, "3");
        // Picked near its start, so the start is extended.
        processor.click(&mut doc, [0.5, 0.0, 0.0]);
        processor.submit(&mut doc, "");
        let lengths: Vec<f64> = doc
            .state()
            .objects
            .iter()
            .map(|o| o.curve().unwrap().length().unwrap())
            .collect();
        assert_eq!(lengths.len(), 2, "{lengths:?}");
        assert!((lengths[0] - 5.0).abs() < 1e-6 && (lengths[1] - 3.0).abs() < 1e-6);
        let piece = doc.state().objects[1].curve().unwrap().sample().unwrap();
        assert!(piece.iter().any(|p| (p[0] + 3.0).abs() < 1e-6), "{piece:?}");
    }
}

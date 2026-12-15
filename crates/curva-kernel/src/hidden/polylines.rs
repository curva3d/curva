//! A polyline stays one curve in the drawing, as Rhino's Make2D keeps it: its segments are
//! worked out one by one, then those that show alike and meet end to end join again.

use super::*;

/// The points of one piece of a polyline as it is put back together.
type Chain = Vec<Point>;

/// The drawn lines with each polyline input's segments joined again: one curve for each run of
/// segments with the same visibility that meet, closed when it comes back to its start. Bodies'
/// edges and other curves are left as they are. `first_curve` is the source of the first curve.
pub(super) fn joined_again(
    drawn: Vec<DrawnLine>,
    curves: &[Curve],
    first_curve: usize,
    flat: f64,
) -> Vec<DrawnLine> {
    let of_polyline = |line: &DrawnLine| {
        let curve = line.source.checked_sub(first_curve).map(|i| curves.get(i));
        matches!(curve, Some(Some(Curve::Polyline { .. }))) && ends(&line.curve).is_some()
    };
    let mut others = Vec::new();
    let mut groups: Vec<(DrawnLine, Vec<Chain>)> = Vec::new();
    let mut group_of = std::collections::HashMap::new();
    for line in drawn {
        if !of_polyline(&line) {
            others.push(line);
            continue;
        }
        let Some((a, b)) = ends(&line.curve) else {
            continue;
        };
        let at = *group_of
            .entry((line.source, line.visible))
            .or_insert_with(|| {
                groups.push((line, Vec::new()));
                groups.len() - 1
            });
        link(&mut groups[at].1, a, b, flat);
    }
    for (like, chains) in groups {
        others.extend(chains.into_iter().filter_map(|chain| {
            let curve = curve_through(chain, flat)?;
            Some(DrawnLine {
                curve,
                ..like.clone()
            })
        }));
    }
    others
}

/// Adds the segment `a`–`b` to the chains: after the one ending at `a`, before the one starting
/// at `b`, joining both when it fills the gap between them, or as a chain of its own.
fn link(chains: &mut Vec<Chain>, a: Point, b: Point, flat: f64) {
    let meet = |p: Point, q: Point| length(sub(p, q)) <= flat;
    let before = chains
        .iter()
        .position(|c| c.last().is_some_and(|&p| meet(p, a)));
    if let Some(before) = before {
        chains[before].push(b);
        let after = (0..chains.len())
            .find(|&i| i != before && chains[i].first().is_some_and(|&p| meet(p, b)));
        if let Some(after) = after {
            let rest = chains[after].split_off(1);
            chains[before].extend(rest);
            chains.remove(after);
        }
    } else if let Some(after) = chains
        .iter()
        .position(|c| c.first().is_some_and(|&p| meet(p, b)))
    {
        chains[after].insert(0, a);
    } else {
        chains.push(vec![a, b]);
    }
}

/// The curve through a chain's points: a line for two, else a polyline, closed when the chain
/// comes back to where it started.
fn curve_through(mut chain: Chain, flat: f64) -> Option<Curve> {
    if let [a, b] = chain[..] {
        return Curve::line(a, b).ok();
    }
    let closed = chain.len() > 3
        && chain
            .first()
            .zip(chain.last())
            .is_some_and(|(&a, &b)| length(sub(a, b)) <= flat);
    if closed {
        chain.pop();
    }
    Curve::polyline(chain, closed).ok()
}

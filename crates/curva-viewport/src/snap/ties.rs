//! Ties (#296, decision 0035): which object, part and place an End, Mid, Center or Point snap
//! landed on, so a dimension drawn from it can follow the object when it moves or changes.

use std::borrow::Cow;
use std::collections::HashMap;

use curva_document::tie::{Place, Tie, place_on};
use curva_kernel::{Curve, Point};

use super::{Site, SnapKind};

/// A site that holds no tie.
pub(crate) const NO_TIE: u32 = u32::MAX;

/// A place a site can be tied to: the part of the curve it is on, the place, and its exact point.
type Candidate = (Option<usize>, Place, Point);

/// Ties each End, Mid, Center and Point site of `curve` to its place: `curve` is part `part` of
/// object `object` (a surface's or solid's edge by number, or `None` for a whole curve), drawn
/// through `points` as [`Curve::sample`] gives them. Each tied site moves to its place exactly,
/// so the tie's point and the snap's are the same, and its tie is added to `ties`.
///
/// The curve's places are worked out once for all its sites, its ends read from `points` as
/// [`place_on`] reads them from the curve's samples: each site working them all out again took
/// seconds on a scene of many curves, and grew with the cube of a polyline's corners.
pub(crate) fn tie_sites(
    sites: &mut [Site],
    ties: &mut Vec<Tie>,
    object: u64,
    part: Option<usize>,
    curve: &Curve,
    points: &[Point],
) {
    let mut places = Places {
        curve,
        points,
        part,
        by_kind: Vec::new(),
    };
    for site in sites {
        let Some((part, place, at)) = places.nearest(site.kind, site.point) else {
            continue;
        };
        let Ok(number) = u32::try_from(ties.len()) else {
            return;
        };
        site.point = at;
        site.tie = number;
        ties.push(Tie {
            object,
            part,
            place,
            at,
            face: None,
        });
    }
}

/// Appends `other`'s sites and ties to `sites` and `ties`, renumbering the ties it holds.
pub(crate) fn append(sites: &mut Vec<Site>, ties: &mut Vec<Tie>, other: (&[Site], &[Tie])) {
    let offset = u32::try_from(ties.len()).unwrap_or(NO_TIE);
    sites.extend(other.0.iter().map(|site| Site {
        tie: if site.tie == NO_TIE {
            NO_TIE
        } else {
            site.tie.saturating_add(offset)
        },
        ..*site
    }));
    ties.extend_from_slice(other.1);
}

/// Drops every tie: for an object whose pieces cannot be tied, such as the parts of a block
/// instance.
pub(crate) fn forget(sites: &mut [Site], ties: &mut Vec<Tie>) {
    for site in sites {
        site.tie = NO_TIE;
    }
    ties.clear();
}

/// A curve's places by kind of snap, each kind's worked out the first time a site asks for it.
struct Places<'a> {
    curve: &'a Curve,
    points: &'a [Point],
    part: Option<usize>,
    by_kind: Vec<(SnapKind, Candidates)>,
}

impl Places<'_> {
    /// The place of `kind` nearest `point`, the first of them where several are as near.
    fn nearest(&mut self, kind: SnapKind, point: Point) -> Option<Candidate> {
        let index = match self.by_kind.iter().position(|(k, _)| *k == kind) {
            Some(index) => index,
            None => {
                let list = candidates(self.curve, self.points, self.part, kind);
                self.by_kind.push((kind, Candidates::new(list)));
                self.by_kind.len() - 1
            }
        };
        self.by_kind[index].1.nearest(point)
    }
}

/// One kind's places on a curve, in order, and where there are many, the first place at each
/// exact point: most sites stand exactly on theirs, a polyline's corners for one.
struct Candidates {
    list: Vec<Candidate>,
    exact: HashMap<[u64; 3], usize>,
}

/// How many places one kind may have before sites standing on one are found by their point.
const SEARCHED: usize = 8;

impl Candidates {
    fn new(list: Vec<Candidate>) -> Self {
        let mut exact = HashMap::new();
        if list.len() > SEARCHED {
            for (index, (_, _, at)) in list.iter().enumerate() {
                if let Some(key) = key(*at) {
                    exact.entry(key).or_insert(index);
                }
            }
        }
        Self { list, exact }
    }

    /// The place nearest `point`, the first of them where several are as near. A place at
    /// `point` itself is as near as any can be, so the first such is the one.
    fn nearest(&self, point: Point) -> Option<Candidate> {
        if let Some(&index) = key(point).and_then(|key| self.exact.get(&key)) {
            return self.list.get(index).copied();
        }
        self.list
            .iter()
            .copied()
            .min_by(|a, b| gap(a.2, point).total_cmp(&gap(b.2, point)))
    }
}

/// `point` as a key for finding a place exactly there, minus and plus zero alike; `None` if it
/// is not finite.
fn key(point: Point) -> Option<[u64; 3]> {
    point
        .iter()
        .all(|v| v.is_finite())
        .then(|| point.map(|v| (v + 0.0).to_bits()))
}

/// Every place of `kind` on `curve`, drawn through `points`, with its part and exact point, as
/// [`place_on`] gives it, in the order sites are weighed against them: a joined curve's segment
/// by segment, each a part of its own; a line's or polyline's corners and segment middles by
/// number; a point object's only corner; another curve's start and end, middle or centre. None
/// for the other kinds of snap.
fn candidates(
    curve: &Curve,
    points: &[Point],
    part: Option<usize>,
    kind: SnapKind,
) -> Vec<Candidate> {
    if let Curve::Compound { segments } = curve {
        if part.is_some() {
            return Vec::new();
        }
        return segments
            .iter()
            .enumerate()
            .flat_map(|(i, segment)| {
                // Only a smooth segment's ends are read from its samples.
                let smooth_end = kind == SnapKind::End
                    && !matches!(
                        segment,
                        Curve::Point { .. }
                            | Curve::Line { .. }
                            | Curve::Polyline { .. }
                            | Curve::Compound { .. }
                    );
                let drawn = if smooth_end {
                    segment.sample().unwrap_or_default()
                } else {
                    Vec::new()
                };
                candidates(segment, &drawn, None, kind)
                    .into_iter()
                    .map(move |(_, place, at)| (Some(i), place, at))
            })
            .collect();
    }
    let (corners, closed) = corners(curve).unwrap_or_default();
    let n = corners.len();
    match kind {
        SnapKind::Point if n == 1 => vec![(part, Place::Corner(0), corners[0])],
        SnapKind::End if n > 1 => (0..n)
            .map(|i| (part, Place::Corner(i), corners[i]))
            .collect(),
        SnapKind::Mid if n > 1 => {
            let segments = if closed { n } else { n - 1 };
            (0..segments)
                .filter_map(|i| {
                    // A segment's middle as `place_on` works it out, without copying the
                    // polyline's corners for each.
                    let line = Curve::Line {
                        start: corners[i],
                        end: corners[(i + 1) % n],
                    };
                    Some((
                        part,
                        Place::SegmentMid(i),
                        place_on(&line, Place::SegmentMid(0))?,
                    ))
                })
                .collect()
        }
        SnapKind::End => [(Place::Start, points.first()), (Place::End, points.last())]
            .into_iter()
            .filter_map(|(place, at)| Some((part, place, *at?)))
            .collect(),
        SnapKind::Mid | SnapKind::Center => {
            let place = if kind == SnapKind::Mid {
                Place::Mid
            } else {
                Place::Center
            };
            place_on(curve, place)
                .map(|at| (part, place, at))
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

/// A line's, polyline's or point object's corners, and whether they close back to the first;
/// `None` for other curves.
fn corners(curve: &Curve) -> Option<(Cow<'_, [Point]>, bool)> {
    match curve {
        Curve::Point { at } => Some((Cow::Owned(vec![*at]), false)),
        Curve::Line { start, end } => Some((Cow::Owned(vec![*start, *end]), false)),
        Curve::Polyline { points, closed } => Some((Cow::Borrowed(points), *closed)),
        _ => None,
    }
}

fn gap(a: Point, b: Point) -> f64 {
    curva_kernel::gap(a, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How a site's place was found before places were worked out once for each curve: each
    /// site worked out every place of its kind again and took the nearest.
    fn place_before(
        curve: &Curve,
        part: Option<usize>,
        kind: SnapKind,
        point: Point,
    ) -> Option<Candidate> {
        if let Curve::Compound { segments } = curve {
            return segments
                .iter()
                .enumerate()
                .filter_map(|(i, segment)| {
                    let (_, place, at) = place_before(segment, None, kind, point)?;
                    Some((Some(i), place, at))
                })
                .filter(|_| part.is_none())
                .min_by(|a, b| gap(a.2, point).total_cmp(&gap(b.2, point)));
        }
        let corners = match curve {
            Curve::Point { .. } => 1,
            Curve::Line { .. } => 2,
            Curve::Polyline { points, .. } => points.len(),
            _ => 0,
        };
        let places: Vec<Place> = match kind {
            SnapKind::Point if corners == 1 => vec![Place::Corner(0)],
            SnapKind::End if corners > 1 => (0..corners).map(Place::Corner).collect(),
            SnapKind::Mid if corners > 1 => (0..corners).map(Place::SegmentMid).collect(),
            SnapKind::End => vec![Place::Start, Place::End],
            SnapKind::Mid => vec![Place::Mid],
            SnapKind::Center => vec![Place::Center],
            _ => return None,
        };
        places
            .into_iter()
            .filter_map(|place| Some((part, place, place_on(curve, place)?)))
            .min_by(|a, b| gap(a.2, point).total_cmp(&gap(b.2, point)))
    }

    /// A wave of `count` corners from `x` along X.
    fn wave(count: usize, x: f64) -> Vec<Point> {
        (0..count)
            .map(|i| {
                let t = i as f64;
                [x + t, (t * 0.7).sin() * 3.0, 0.0]
            })
            .collect()
    }

    /// Curves of every kind that ties, each with the part it is of: lines and polylines, some
    /// with repeated corners and segments doubling back, curves, an edge by number and a joined
    /// curve of mixed segments, whole and as a joined edge.
    fn curves() -> Vec<(Curve, Option<usize>)> {
        let (x, y) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        let corners = wave(20, 0.0);
        let mut doubling = corners.clone();
        doubling.extend([corners[3], corners[2], corners[2], corners[5]]);
        let arc = Curve::arc(
            [30.0, 20.0, 0.0],
            [34.0, 20.0, 0.0],
            [30.0, 24.0, 0.0],
            x,
            y,
        );
        let arc = arc.unwrap();
        let through = |x: f64| vec![[x, 0.0, 0.0], [x + 2.0, 3.0, 0.0], [x + 5.0, -1.0, 0.0]];
        let open = Curve::interpolated(through(40.0), false).unwrap();
        let closed = Curve::interpolated(through(50.0), true).unwrap();
        let joined = Curve::Compound {
            segments: vec![
                Curve::line([60.0, 0.0, 0.0], [62.0, 0.0, 0.0]).unwrap(),
                arc.clone(),
                open.clone(),
                Curve::Polyline {
                    points: wave(12, 70.0),
                    closed: false,
                },
            ],
        };
        vec![
            (
                Curve::Point {
                    at: [1.0, 2.0, 3.0],
                },
                None,
            ),
            (Curve::line([0.0; 3], [4.0, 1.0, 0.0]).unwrap(), None),
            (
                Curve::Polyline {
                    points: doubling,
                    closed: false,
                },
                None,
            ),
            (
                Curve::Polyline {
                    points: corners,
                    closed: true,
                },
                None,
            ),
            (Curve::circle([5.0, 5.0, 0.0], 2.0).unwrap(), None),
            (arc, Some(4)),
            (open, None),
            (closed, None),
            (joined.clone(), None),
            (joined, Some(2)),
        ]
    }

    /// Each site ties to the very place, part and point it tied to when each site worked out
    /// every place again, or stays untied where it did.
    #[test]
    fn sites_tie_where_they_tied_when_each_worked_out_every_place() {
        for (curve, part) in curves() {
            let points = curve.sample().unwrap();
            let sites = super::super::sites::sites_of(&curve, &points);
            let mut tied = sites.clone();
            let mut ties = Vec::new();
            tie_sites(&mut tied, &mut ties, 7, part, &curve, &points);
            for (site, now) in sites.iter().zip(&tied) {
                match place_before(&curve, part, site.kind, site.point) {
                    Some((part, place, at)) => {
                        assert_eq!(now.point, at, "{:?} on {curve:?}", site.kind);
                        let tie = ties[now.tie as usize];
                        let expected = Tie {
                            object: 7,
                            part,
                            place,
                            at,
                            face: None,
                        };
                        assert_eq!(tie, expected, "{:?} on {curve:?}", site.kind);
                    }
                    None => assert_eq!(now, site, "untied on {curve:?}"),
                }
            }
            let untied = tied.iter().filter(|s| s.tie == NO_TIE).count();
            assert_eq!(ties.len(), tied.len() - untied);
        }
    }

    /// A long polyline ties each corner and segment middle to its own place, at once: each site
    /// working out every place again copied the polyline's corners for each, which grew with
    /// the cube of their number (hours for this one).
    #[test]
    fn a_long_polyline_ties_each_corner_and_middle_to_its_own() {
        let corners = wave(3000, 0.0);
        let curve = Curve::Polyline {
            points: corners.clone(),
            closed: false,
        };
        let points = curve.sample().unwrap();
        let mut sites = super::super::sites::sites_of(&curve, &points);
        let mut ties = Vec::new();
        tie_sites(&mut sites, &mut ties, 1, None, &curve, &points);
        let places: Vec<Place> = sites
            .iter()
            .filter(|s| s.tie != NO_TIE)
            .map(|s| ties[s.tie as usize].place)
            .collect();
        let ends = (0..3000).map(Place::Corner);
        let middles = (0..2999).map(Place::SegmentMid);
        assert_eq!(places, ends.chain(middles).collect::<Vec<_>>());
        for site in sites.iter().filter(|s| s.kind == SnapKind::End) {
            let Place::Corner(i) = ties[site.tie as usize].place else {
                panic!("an end ties to a corner");
            };
            assert_eq!(site.point, corners[i]);
        }
    }
}

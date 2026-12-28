//! The path of a ramp, taken apart. Its straight pieces are its legs; at a corner the flights either
//! side stop where their inner edges meet, so a level landing fits between them. [`pieces`] gives
//! the flights, corners and rest landings in order along the path: the one list the bodies, the plan
//! and the slope are all read from. Everything here is in the path's own unit, seen in plan.

use curva_kernel::Point;

/// Two directions closer than this are the same one: a point on a straight stretch is no corner.
const STRAIGHT: f64 = 1e-9;

/// The most rest landings one leg may have. A spacing that would give more is widened to give these.
const MOST_LANDINGS: f64 = 200.0;

/// One straight stretch of the path: where it starts, its unit direction, and its length, of which
/// each end gives a part to its corner. What is left is its run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg {
    from: Point,
    direction: Point,
    start_trim: f64,
    end_trim: f64,
    run: f64,
}

impl Leg {
    fn length(&self) -> f64 {
        self.start_trim + self.run + self.end_trim
    }

    fn at(&self, along: f64) -> Point {
        [
            self.from[0] + self.direction[0] * along,
            self.from[1] + self.direction[1] * along,
            0.0,
        ]
    }

    fn across(&self) -> Point {
        [-self.direction[1], self.direction[0], 0.0]
    }
}

/// How far back from a corner each of its two flights stops: half the width times the tangent of
/// half the turn. A right-angle corner takes half the width from each leg.
fn trim_at(width: f64, before: Point, after: Point) -> f64 {
    let cosine = (before[0] * after[0] + before[1] * after[1]).clamp(-1.0, 1.0);
    width / 2.0 * (cosine.acos() / 2.0).tan()
}

/// The legs of a path, in order. Pieces with no length are left out, and pieces that go straight on
/// are one leg.
pub(crate) fn legs_of(path: &[Point], width: f64) -> Vec<Leg> {
    let mut legs: Vec<Leg> = Vec::new();
    for pair in path.windows(2) {
        let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
        let length = dx.hypot(dy);
        if length <= 0.0 {
            continue;
        }
        let direction = [dx / length, dy / length, 0.0];
        match legs.last_mut() {
            Some(last)
                if (last.direction[0] - direction[0]).hypot(last.direction[1] - direction[1])
                    < STRAIGHT =>
            {
                last.run += length;
            }
            _ => legs.push(Leg {
                from: pair[0],
                direction,
                start_trim: 0.0,
                end_trim: 0.0,
                run: length,
            }),
        }
    }
    for i in 1..legs.len() {
        let trim = trim_at(width, legs[i - 1].direction, legs[i].direction);
        legs[i - 1].end_trim = trim;
        legs[i - 1].run -= trim;
        legs[i].start_trim = trim;
        legs[i].run -= trim;
    }
    legs
}

/// Whether the corners of a path fit the legs either side of them. A corner that turns back too
/// sharply, or two corners closer than the width, leave a leg shorter than its corners take. Two
/// corners exactly a width apart fit: their landings meet, as where a ramp turns back beside itself.
#[must_use]
pub fn corners_fit(path: &[Point], width: f64) -> bool {
    legs_of(path, width)
        .iter()
        .all(|leg| leg.run >= -slack(leg))
}

/// What a leg's run may be short by, for numbers that do not come out exactly.
fn slack(leg: &Leg) -> f64 {
    leg.length() * 1e-9
}

/// What one piece of a ramp is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A flight: it takes its share of the rise.
    Flight,
    /// The level landing where the path turns.
    Corner,
    /// A level rest landing.
    Rest,
}

/// One piece of a ramp, measured along the path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    /// What it is.
    pub kind: Kind,
    /// Where it starts along the path.
    pub start: f64,
    /// Where it ends.
    pub end: f64,
}

impl Piece {
    fn new(kind: Kind, start: f64, end: f64) -> Self {
        Self { kind, start, end }
    }

    /// Its length along the path.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.end - self.start
    }

    /// Where its middle is along the path.
    #[must_use]
    pub fn middle(&self) -> f64 {
        (self.start + self.end) / 2.0
    }
}

/// The pieces of one leg's run, from `from` along the path: a rest landing of `landing` after each
/// `every` of slope. A landing with no slope after it is left out, and the flight before it runs on
/// to the end. Without a spacing and a length for them there are no landings.
fn leg_pieces(from: f64, run: f64, every: f64, landing: f64, pieces: &mut Vec<Piece>) {
    let end = from + run;
    if every <= 0.0 || landing <= 0.0 {
        pieces.push(Piece::new(Kind::Flight, from, end));
        return;
    }
    let every = every.max(run / MOST_LANDINGS);
    let mut at = from;
    while at + every + landing < end {
        let rest = at + every;
        pieces.push(Piece::new(Kind::Flight, at, rest));
        at = rest + landing;
        pieces.push(Piece::new(Kind::Rest, rest, at));
    }
    pieces.push(Piece::new(Kind::Flight, at, end));
}

/// The pieces of a whole path in order, measured along it from its first point: each leg's flights
/// and rest landings, and the corner between two legs.
#[must_use]
pub fn pieces(path: &[Point], width: f64, every: f64, landing: f64) -> Vec<Piece> {
    let legs = legs_of(path, width);
    let mut pieces = Vec::new();
    let mut at = 0.0;
    for (i, leg) in legs.iter().enumerate() {
        let start = at + leg.start_trim;
        if leg.run > slack(leg) {
            leg_pieces(start, leg.run, every, landing, &mut pieces);
        }
        at += leg.length();
        if let Some(next) = legs.get(i + 1) {
            pieces.push(Piece::new(
                Kind::Corner,
                at - leg.end_trim,
                at + next.start_trim,
            ));
        }
    }
    pieces
}

/// The length of the flights among `pieces`: what a ramp's rise is taken over.
#[must_use]
pub fn sloped_length(pieces: &[Piece]) -> f64 {
    pieces
        .iter()
        .filter(|piece| piece.kind == Kind::Flight)
        .map(Piece::length)
        .sum()
}

/// The length of the path in plan, its corners and landings included.
#[must_use]
pub fn drawn_length(path: &[Point]) -> f64 {
    legs_of(path, 0.0).iter().map(Leg::length).sum()
}

/// A point of the path, the way up there, and the way across it to its left.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Station {
    pub(crate) at: Point,
    pub(crate) along: Point,
    pub(crate) across: Point,
}

/// The station `s` along the path; one that falls on a corner's point is on the leg before it.
pub(crate) fn station(legs: &[Leg], s: f64) -> Option<Station> {
    let mut start = 0.0;
    for (i, leg) in legs.iter().enumerate() {
        if s <= start + leg.length() || i + 1 == legs.len() {
            return Some(Station {
                at: leg.at(s - start),
                along: leg.direction,
                across: leg.across(),
            });
        }
        start += leg.length();
    }
    None
}

/// The four corners of the landing where leg `corner` turns into the next: the point the inner edges
/// meet at, and round the outside. `None` where there is no such corner.
pub(crate) fn corner_outline(legs: &[Leg], corner: usize, width: f64) -> Option<[Point; 4]> {
    let (before, after) = (legs.get(corner)?, legs.get(corner + 1)?);
    let turn = before.direction[0] * after.direction[1] - before.direction[1] * after.direction[0];
    // The outside of a left turn is on the right.
    let half = if turn > 0.0 {
        -width / 2.0
    } else {
        width / 2.0
    };
    let side = |leg: &Leg, along: f64, by: f64| {
        let (p, across) = (leg.at(along), leg.across());
        [p[0] + across[0] * by, p[1] + across[1] * by, 0.0]
    };
    let vertex = before.length();
    Some([
        side(before, vertex - before.end_trim, -half),
        side(before, vertex - before.end_trim, half),
        side(before, vertex + before.end_trim, half),
        side(after, after.start_trim, half),
    ])
}

/// The path moved sideways by `distance` to its left, its corners staying corners: each point moves
/// so that the legs either side of it both move by the distance. `None` for a path with no length,
/// or one that turns straight back.
#[must_use]
pub fn offset(path: &[Point], distance: f64) -> Option<Vec<Point>> {
    let normals: Vec<[f64; 2]> = path
        .windows(2)
        .map(|pair| {
            let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
            let length = dx.hypot(dy);
            (length > 0.0).then(|| [-dy / length, dx / length])
        })
        .collect::<Option<_>>()?;
    path.iter()
        .enumerate()
        .map(|(i, p)| {
            let before = i.checked_sub(1).and_then(|j| normals.get(j));
            let [x, y] = match (before, normals.get(i)) {
                (Some(a), Some(b)) => {
                    let k = 1.0 + a[0] * b[0] + a[1] * b[1];
                    if k <= 1e-9 {
                        return None;
                    }
                    [(a[0] + b[0]) / k, (a[1] + b[1]) / k]
                }
                (Some(only), None) | (None, Some(only)) => *only,
                (None, None) => return None,
            };
            Some([p[0] + x * distance, p[1] + y * distance, p[2]])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two 25 m legs at a right angle, 1.2 m wide: the corner takes 0.6 m from each.
    fn bent() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [25000.0, 0.0, 0.0],
            [25000.0, 25000.0, 0.0],
        ]
    }

    fn straight(length: f64) -> Vec<Point> {
        vec![[0.0; 3], [length, 0.0, 0.0]]
    }

    fn level_starts(pieces: &[Piece]) -> Vec<f64> {
        pieces
            .iter()
            .filter(|piece| piece.kind == Kind::Rest)
            .map(|piece| piece.start)
            .collect()
    }

    fn check_landings_every_ten_metres(scale: f64) {
        let pieces = pieces(
            &straight(50.0 * scale),
            1.2 * scale,
            10.0 * scale,
            1.5 * scale,
        );
        let starts = level_starts(&pieces);
        let want = [10.0, 21.5, 33.0, 44.5];
        assert_eq!(starts.len(), 4, "{starts:?}");
        for (got, want) in starts.iter().zip(want) {
            assert!((got - want * scale).abs() < 1e-9 * scale, "{starts:?}");
        }
        assert!((sloped_length(&pieces) - 44.0 * scale).abs() < 1e-9 * scale);
        // The rise of 6 percent over the sloped length: 2640 mm, or 2.64 m.
        assert!((0.06 * sloped_length(&pieces) - 2.64 * scale).abs() < 1e-9 * scale);
    }

    /// 50 m straight, a landing of 1.5 m after each 10 m of slope: landings at 10, 21.5, 33 and
    /// 44.5 m, a last 4 m of slope, sloped length 44 m, so 6 percent gives a rise of 2640 mm.
    #[test]
    fn fifty_metres_with_landings_every_ten_metres_in_millimetres() {
        check_landings_every_ten_metres(1000.0);
    }

    /// The same ramp in a metre model: the numbers are the metres themselves.
    #[test]
    fn fifty_metres_with_landings_every_ten_metres_in_metres() {
        check_landings_every_ten_metres(1.0);
    }

    /// A landing with no slope after it is left out, and the one flight runs on to the end.
    #[test]
    fn a_landing_with_no_slope_after_it_is_left_out() {
        let pieces = pieces(&straight(11.0), 1.2, 10.0, 1.5);
        assert_eq!(pieces, vec![Piece::new(Kind::Flight, 0.0, 11.0)]);
    }

    /// No landings when the spacing or the landing's length is 0: one flight.
    #[test]
    fn no_spacing_or_no_length_gives_one_flight() {
        let one = vec![Piece::new(Kind::Flight, 0.0, 50.0)];
        assert_eq!(pieces(&straight(50.0), 1.2, 0.0, 1.5), one);
        assert_eq!(pieces(&straight(50.0), 1.2, 10.0, 0.0), one);
    }

    /// A spacing far too small gives many landings, never so many that Curva stops answering.
    #[test]
    fn a_tiny_spacing_has_a_limit() {
        let landings = level_starts(&pieces(&straight(50000.0), 1200.0, 1e-6, 1e-6));
        assert!(landings.len() <= 200, "{}", landings.len());
    }

    /// With no landings: the first leg's flight, the corner from 24.4 m to 25.6 m, then the second
    /// flight. The sloped length is the run, 48.8 m, of the 50 m drawn.
    #[test]
    fn a_bent_path_has_its_corner_between_its_flights() {
        let pieces = pieces(&bent(), 1200.0, 0.0, 1500.0);
        assert_eq!(
            pieces,
            vec![
                Piece::new(Kind::Flight, 0.0, 24400.0),
                Piece::new(Kind::Corner, 24400.0, 25600.0),
                Piece::new(Kind::Flight, 25600.0, 50000.0),
            ]
        );
        assert!((sloped_length(&pieces) - 48800.0).abs() < 1e-9);
        assert!((drawn_length(&bent()) - 50000.0).abs() < 1e-9);
    }

    #[test]
    fn a_point_on_a_straight_stretch_is_no_corner() {
        let path = [[0.0; 3], [4000.0, 0.0, 0.0], [9000.0, 0.0, 0.0]];
        assert_eq!(
            pieces(&path, 1200.0, 0.0, 0.0),
            vec![Piece::new(Kind::Flight, 0.0, 9000.0)]
        );
    }

    /// A right-angle corner fits; a path that turns straight back leaves no room for its corner.
    #[test]
    fn a_path_that_turns_back_on_itself_does_not_fit() {
        assert!(corners_fit(&bent(), 1200.0));
        let back = vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [0.0, 0.0, 0.0]];
        assert!(!corners_fit(&back, 1200.0));
    }

    /// Two flights side by side, joined by two landings that meet: the leg between the corners is
    /// as long as the ramp is wide, so it has no flight of its own.
    #[test]
    fn two_corners_a_width_apart_fit_with_no_flight_between() {
        let path = vec![
            [0.0, 0.0, 0.0],
            [10000.0, 0.0, 0.0],
            [10000.0, 1200.0, 0.0],
            [0.0, 1200.0, 0.0],
        ];
        assert!(corners_fit(&path, 1200.0));
        assert!(!corners_fit(&path, 1300.0));
        let pieces = pieces(&path, 1200.0, 0.0, 0.0);
        let corners = |p: &&Piece| p.kind == Kind::Corner;
        assert_eq!(pieces.iter().filter(corners).count(), 2);
        assert_eq!(pieces.len(), 4, "{pieces:?}");
    }

    /// The landing at a right angle is the square the two flights would cross in, whichever way the
    /// path turns.
    #[test]
    fn a_right_angle_landing_is_the_square_between_the_flights() {
        for turn in [1.0, -1.0] {
            let path = [[0.0; 3], [10000.0, 0.0, 0.0], [10000.0, 8000.0 * turn, 0.0]];
            let outline = corner_outline(&legs_of(&path, 1200.0), 0, 1200.0).expect("a corner");
            let bounds = |axis: usize| {
                let values = outline.iter().map(|p| p[axis]);
                let low = values.clone().fold(f64::INFINITY, f64::min);
                (low, values.fold(f64::NEG_INFINITY, f64::max))
            };
            let near = |(a, b): (f64, f64), (x, y): (f64, f64)| {
                (a - x).abs() < 1e-6 && (b - y).abs() < 1e-6
            };
            assert!(near(bounds(0), (9400.0, 10600.0)), "{outline:?}");
            assert!(near(bounds(1), (-600.0, 600.0)), "{outline:?}");
        }
    }

    #[test]
    fn an_offset_path_keeps_its_corner() {
        let moved = offset(&bent(), -150.0).expect("it has a direction everywhere");
        assert_eq!(moved[0], [0.0, -150.0, 0.0]);
        assert_eq!(moved[1], [25150.0, -150.0, 0.0]);
        assert_eq!(moved[2], [25150.0, 25000.0, 0.0]);
    }
}

//! A ramp as an object. Its plan path and its rise are stored; the run is the path's length, less
//! the part each corner takes, and the slope is worked out from them. Typing a slope changes the
//! rise. Each straight piece of the path is a flight that takes its share of the rise, in proportion
//! to its run. At a corner the flights stop where their inner edges meet, and a level landing fills
//! the gap. One function, [`bodies_of`], returns the flights and the landings together, so the
//! builder, the plan and the volume cannot differ. The type is `curva-ramp`, so it cannot be taken
//! for a library type, and an older Curva that does not know it still opens the file. Lengths are in
//! millimetres.

use curva_kernel::{Body, Curve, KernelError, Point};
use serde_json::{Map, Value, json};

use crate::ramps;
use opo_engine::Parameter;

/// The type name of a ramp object. Not a library type: an OPO ramp can take this name later.
pub const RAMP_TYPE: &str = "curva-ramp";

/// A ramp's own settings, as an object's values.
pub type Values = Map<String, Value>;

/// The settings of a new ramp: its width, its thickness and its rise. The path is stored apart.
#[must_use]
pub fn new_values(width: f64, thickness: f64, rise: f64) -> Values {
    let mut values = Map::new();
    values.insert("width".to_owned(), json!(width));
    values.insert("thickness".to_owned(), json!(thickness));
    values.insert("rise".to_owned(), json!(rise));
    values
}

/// A number from a ramp's values, or `None` when it is not there.
#[must_use]
pub fn number(values: &Values, key: &str) -> Option<f64> {
    values.get(key)?.as_f64()
}

/// The parameters of a ramp, in the order its Properties rows show them. Lengths are in millimetres, and
/// the slope is not among them: it is worked out from the rise and the run.
#[must_use]
pub fn parameters() -> Vec<Parameter> {
    let number = |name: &str, label: &str, default: f64| Parameter {
        name: name.to_owned(),
        label: label.to_owned(),
        group: "Ramp".to_owned(),
        kind: "number".to_owned(),
        default: json!(default),
        options: Vec::new(),
    };
    vec![
        number("width", "Width (mm)", 1200.0),
        number("thickness", "Thickness (mm)", 150.0),
        number("rise", "Rise (mm)", 3000.0),
        number("landing_every", "Landing every (mm, 0 = none)", 0.0),
        number("landing_length", "Landing length (mm)", 1500.0),
    ]
}

/// A ramp's values with its lengths in model units, from millimetres: `unit` is the millimetres
/// of one model unit.
#[must_use]
pub fn in_model_units(values: &Values, unit: f64) -> Values {
    let mut out = values.clone();
    for key in [
        "width",
        "thickness",
        "rise",
        "landing_every",
        "landing_length",
    ] {
        if let Some(mm) = number(values, key) {
            out.insert(key.to_owned(), serde_json::json!(mm / unit));
        }
    }
    out
}

/// One straight piece of the path: where it starts, its unit direction and its length, and the
/// part each end takes at its corner. What is left is its run.
#[derive(Clone, Copy, Debug)]
struct Leg {
    from: Point,
    direction: Point,
    start_trim: f64,
    end_trim: f64,
    run: f64,
}

/// How far back from a corner each of its two flights stops: half the width times the tangent of
/// half the turn. A right-angle corner takes half the width from each piece.
fn trim_at(width: f64, before: Point, after: Point) -> f64 {
    let turn = before[0] * after[0] + before[1] * after[1];
    let angle = turn.clamp(-1.0, 1.0).acos();
    width / 2.0 * (angle / 2.0).tan()
}

/// The legs of a path, each with its trims and its run, in order. Pieces that have no length are
/// left out.
fn legs_of(path: &[Point], width: f64) -> Vec<Leg> {
    let pieces: Vec<(Point, Point, f64)> = path
        .windows(2)
        .filter_map(|pair| {
            let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
            let length = dx.hypot(dy);
            (length > 0.0).then(|| (pair[0], [dx / length, dy / length, 0.0], length))
        })
        .collect();
    (0..pieces.len())
        .map(|i| {
            let (from, direction, length) = pieces[i];
            let start_trim = if i > 0 {
                trim_at(width, pieces[i - 1].1, direction)
            } else {
                0.0
            };
            let end_trim = if i + 1 < pieces.len() {
                trim_at(width, direction, pieces[i + 1].1)
            } else {
                0.0
            };
            Leg {
                from,
                direction,
                start_trim,
                end_trim,
                run: length - start_trim - end_trim,
            }
        })
        .collect()
}

/// The run of a ramp's path: what its flights cover, less the corners.
#[must_use]
pub fn run(path: &[Point], width: f64) -> f64 {
    legs_of(path, width)
        .iter()
        .map(|leg| leg.run.max(0.0))
        .sum()
}

/// The slope a ramp makes, worked out from its rise and its run: a ratio. `None` for no run.
#[must_use]
pub fn slope(values: &Values, path: &[Point]) -> Option<f64> {
    let rise = number(values, "rise")?;
    number(values, "width")?;
    let run = sloped_of(values, path);
    (run > 0.0).then(|| rise / run)
}

/// Whether every flight keeps a run once its corners are trimmed. A corner that turns back too
/// sharply for the pieces either side of it leaves a flight with no run: such a path is refused.
#[must_use]
pub fn corners_fit(path: &[Point], width: f64) -> bool {
    legs_of(path, width).iter().all(|leg| leg.run > 0.0)
}

/// The steepest slope a ramp may have, in percent.
pub const MAX_PERCENT: f64 = ramps::MAX_SLOPE * 100.0;

/// The rise a slope in percent gives over a path's run, for a slope typed in place of a rise. A
/// slope above [`MAX_PERCENT`] is refused, with the shortest run that a rise of `rise_now` needs at the
/// steepest slope allowed, in model units. The run is taken from `values`' width.
///
/// # Errors
/// The shortest run, when the slope is above the steepest allowed or not positive.
pub fn rise_for_percent(
    percent: f64,
    rise_now: f64,
    values: &Values,
    path: &[Point],
) -> Result<f64, f64> {
    if !(percent > 0.0 && percent <= MAX_PERCENT) {
        return Err(rise_now / (MAX_PERCENT / 100.0));
    }
    Ok(percent / 100.0 * sloped_of(values, path))
}

/// The slope in percent a rise makes over a path's run, for a rise typed in place of a slope.
#[must_use]
pub fn percent_for_rise(rise: f64, values: &Values, path: &[Point]) -> Option<f64> {
    number(values, "width")?;
    let run = sloped_of(values, path);
    (run > 0.0).then(|| rise / run * 100.0)
}

/// Where each leg's untrimmed start lies along the path, in path distance.
fn origins_of(legs: &[Leg]) -> Vec<f64> {
    let mut origins = Vec::with_capacity(legs.len());
    let mut at = 0.0;
    for leg in legs {
        origins.push(at);
        at += leg.start_trim + leg.run + leg.end_trim;
    }
    origins
}

/// The point (at height zero) and the direction of the path at a distance along it.
fn point_on(legs: &[Leg], origins: &[f64], s: f64) -> (Point, Point) {
    let j = origins.iter().rposition(|&o| o <= s + 1e-9).unwrap_or(0);
    let leg = &legs[j];
    let d = s - origins[j];
    (
        [
            leg.from[0] + leg.direction[0] * d,
            leg.from[1] + leg.direction[1] * d,
            0.0,
        ],
        leg.direction,
    )
}

/// The bodies of a ramp with these values along its path: its flights and its landings, together.
/// Each flight takes its share of the rise, in proportion to its run, and each landing sits level
/// at the height the flights reach at its corner. `None` when a setting is missing or the path has
/// no run.
#[must_use]
pub fn bodies_of(values: &Values, path: &[Point]) -> Option<Result<Vec<Body>, KernelError>> {
    let width = number(values, "width")?;
    let thickness = number(values, "thickness")?;
    let rise = number(values, "rise")?;
    let every = number(values, "landing_every").unwrap_or(0.0);
    let landing_length = number(values, "landing_length").unwrap_or(0.0);
    let legs = legs_of(path, width);
    // One list of pieces along the path feeds the body, the plan and the rise alike.
    let pieces = path_pieces(path, width, every, landing_length);
    let total = sloped_length(&pieces);
    if total <= 0.0 {
        return None;
    }
    let origins = origins_of(&legs);
    let locate = |s: f64| point_on(&legs, &origins, s);
    let mut height = path.first().map_or(0.0, |p| p[2]);
    let mut corner = 0;
    let mut bodies = Vec::new();
    for piece in pieces {
        let built = match piece {
            Piece::Slope { start, end } => {
                let share = rise * (end - start) / total;
                let (point, direction) = locate(start);
                let body = ramps::flight(
                    [point[0], point[1], height],
                    direction,
                    end - start,
                    share,
                    width,
                    thickness,
                );
                height += share;
                body
            }
            Piece::Level { start, end } => {
                let (point, direction) = locate(start);
                ramps::flight(
                    [point[0], point[1], height],
                    direction,
                    end - start,
                    0.0,
                    width,
                    thickness,
                )
            }
            Piece::Corner { .. } => {
                let (Some(leg), Some(next)) = (legs.get(corner), legs.get(corner + 1)) else {
                    return None;
                };
                corner += 1;
                let vertex = [
                    leg.from[0] + leg.direction[0] * (leg.start_trim + leg.run + leg.end_trim),
                    leg.from[1] + leg.direction[1] * (leg.start_trim + leg.run + leg.end_trim),
                    0.0,
                ];
                landing(
                    width,
                    thickness,
                    vertex,
                    leg.direction,
                    next.direction,
                    height,
                )
            }
        };
        match built {
            Ok(body) => bodies.push(body),
            Err(error) => return Some(Err(error)),
        }
    }
    Some(Ok(bodies))
}

/// The landing settings of a ramp: a rest landing after each `every` of slope, `length` long. Zero
/// means none.
#[must_use]
pub fn landings_of(values: &Values) -> (f64, f64) {
    (
        number(values, "landing_every").unwrap_or(0.0),
        number(values, "landing_length").unwrap_or(0.0),
    )
}

/// Sets a ramp's landing settings in these values: a landing after each `every` of slope, `length`
/// long. Zero for both means none.
pub fn set_landings(values: &mut Values, every: f64, length: f64) {
    values.insert("landing_every".to_owned(), serde_json::json!(every));
    values.insert("landing_length".to_owned(), serde_json::json!(length));
}

/// The length of the path as drawn: its corners and rest landings included, which is what the
/// user has to draw.
#[must_use]
pub fn drawn_length(values: &Values, path: &[Point]) -> f64 {
    let width = number(values, "width").unwrap_or(0.0);
    legs_of(path, width)
        .iter()
        .map(|leg| leg.start_trim + leg.run + leg.end_trim)
        .sum()
}

/// The sloped length of a ramp's path with these settings: what its rise is taken over. Corners
/// and rest landings take no rise.
#[must_use]
pub fn sloped_of(values: &Values, path: &[Point]) -> f64 {
    let width = number(values, "width").unwrap_or(0.0);
    let (every, length) = landings_of(values);
    sloped_length(&path_pieces(path, width, every, length))
}

/// The point on the path at a distance along it, its across vector at that point, and the side
/// of the path the across vector runs to.
fn across_at(legs: &[Leg], origins: &[f64], width: f64, s: f64) -> (Point, Point) {
    let (point, direction) = point_on(legs, origins, s);
    let across = [-direction[1] * width / 2.0, direction[0] * width / 2.0, 0.0];
    (point, across)
}

/// Each flight's footprint in plan: its four corners at height zero, along one side and back along the
/// other. A flight is a slope piece of the path; corners and rest landings are not flights.
#[must_use]
pub fn footprints(width: f64, path: &[Point], every: f64, landing: f64) -> Vec<[Point; 4]> {
    let legs = legs_of(path, width);
    let origins = origins_of(&legs);
    path_pieces(path, width, every, landing)
        .iter()
        .filter_map(|piece| match *piece {
            Piece::Slope { start, end } => {
                let (a, across) = across_at(&legs, &origins, width, start);
                let (b, _) = across_at(&legs, &origins, width, end);
                let side = |p: Point, s: f64| [p[0] + across[0] * s, p[1] + across[1] * s, 0.0];
                Some([side(a, 1.0), side(b, 1.0), side(b, -1.0), side(a, -1.0)])
            }
            Piece::Level { .. } | Piece::Corner { .. } => None,
        })
        .collect()
}

/// The lines across a ramp's rest landings in plan: one at each end of every landing, across the
/// whole width.
#[must_use]
pub fn landing_lines(width: f64, path: &[Point], every: f64, landing: f64) -> Vec<[Point; 2]> {
    let legs = legs_of(path, width);
    let origins = origins_of(&legs);
    let mut lines = Vec::new();
    for piece in path_pieces(path, width, every, landing) {
        if let Piece::Level { start, end } = piece {
            for s in [start, end] {
                let (p, across) = across_at(&legs, &origins, width, s);
                lines.push([
                    [p[0] + across[0], p[1] + across[1], 0.0],
                    [p[0] - across[0], p[1] - across[1], 0.0],
                ]);
            }
        }
    }
    lines
}

/// The height the flights reach at the corner after the first piece, for the rise share of that
/// piece. `None` when the path has no run.
#[must_use]
pub fn height_after_first(values: &Values, path: &[Point]) -> Option<f64> {
    let width = number(values, "width")?;
    let rise = number(values, "rise")?;
    let legs = legs_of(path, width);
    let total: f64 = legs.iter().map(|leg| leg.run.max(0.0)).sum();
    let first = legs.first()?.run.max(0.0);
    (total > 0.0).then(|| rise * first / total)
}

/// The level landing at a corner: a flat slab of the width across the gap between the two flights,
/// its top at `height`. Its ends are the inner edges the flights stop at.
fn landing(
    width: f64,
    thickness: f64,
    corner: Point,
    before: Point,
    after: Point,
    height: f64,
) -> Result<Body, KernelError> {
    let trim = trim_at(width, before, after);
    let back = [corner[0] - before[0] * trim, corner[1] - before[1] * trim];
    let fwd = [corner[0] + after[0] * trim, corner[1] + after[1] * trim];
    let half = width / 2.0;
    let across = [-before[1], before[0]];
    let quad = [
        [
            back[0] + across[0] * half,
            back[1] + across[1] * half,
            height,
        ],
        [
            back[0] - across[0] * half,
            back[1] - across[1] * half,
            height,
        ],
        [fwd[0] - across[0] * half, fwd[1] - across[1] * half, height],
        [fwd[0] + across[0] * half, fwd[1] + across[1] * half, height],
    ];
    let curve = Curve::polyline(quad.to_vec(), true)?;
    Body::extruded(&[curve], [0.0, 0.0, -1.0], thickness, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ramp_has_its_width_thickness_and_rise_as_rows_with_their_defaults() {
        let rows = parameters();
        let names: Vec<&str> = rows.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["width", "thickness", "rise"]);
        assert_eq!(rows[2].default, json!(3000.0));
    }

    fn straight(length: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]
    }

    fn total_m3(bodies: &[Body]) -> f64 {
        bodies
            .iter()
            .map(|b| b.volume().expect("a volume"))
            .sum::<f64>()
            / 1e9
    }

    #[test]
    fn a_straight_ramp_of_1200_by_150_rising_3000_over_50000_has_the_hand_worked_volume() {
        let values = new_values(1200.0, 150.0, 3000.0);
        let bodies = bodies_of(&values, &straight(50000.0))
            .expect("the values are there")
            .expect("the flight builds");
        assert_eq!(bodies.len(), 1, "a straight ramp has no landing");
        assert!((total_m3(&bodies) - 9.016186).abs() < 1e-4);
    }

    #[test]
    fn the_slope_is_worked_out_from_the_rise_and_the_run() {
        let values = new_values(1200.0, 150.0, 3000.0);
        assert!((slope(&values, &straight(50000.0)).unwrap() - 0.06).abs() < 1e-9);
        let rise = rise_for_percent(6.0, 3000.0, &values, &straight(50000.0)).unwrap();
        assert!((rise - 3000.0).abs() < 1e-9);
        assert!(
            (percent_for_rise(3000.0, &values, &straight(50000.0)).unwrap() - 6.0).abs() < 1e-9
        );
        // Above 12 percent is refused; the shortest run for a rise of 3000 is 25000.
        let refused = rise_for_percent(13.0, 3000.0, &values, &straight(50000.0));
        assert!((refused.unwrap_err() - 25000.0).abs() < 1e-9);
    }

    #[test]
    fn a_right_angle_corner_takes_half_the_width_from_each_piece() {
        // 10000 then 8000 with a right angle, width 1200: runs 9400 and 7400, 16800 in all.
        let path = vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [10000.0, 8000.0, 0.0]];
        assert!((run(&path, 1200.0) - 16800.0).abs() < 1e-6);
        // The first flight takes 900 x 9400 / 16800 = 503.57 mm of the rise.
        let values = new_values(1200.0, 150.0, 900.0);
        let first = height_after_first(&values, &path).unwrap();
        assert!((first - 503.5714).abs() < 1e-3, "{first}");
    }

    #[test]
    fn a_corner_adds_one_level_landing_between_its_two_flights() {
        let path = vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [10000.0, 8000.0, 0.0]];
        let values = new_values(1200.0, 150.0, 900.0);
        let bodies = bodies_of(&values, &path).unwrap().unwrap();
        // Two flights and one landing between them.
        assert_eq!(bodies.len(), 3);
        // The landing's top sits at the height the first flight reaches.
        let (_, hi) = bodies[1].bounds().unwrap();
        assert!((hi[2] - 503.5714).abs() < 1e-3, "top {}", hi[2]);
    }

    #[test]
    fn a_path_with_no_run_or_a_missing_setting_builds_nothing() {
        let values = new_values(1200.0, 150.0, 3000.0);
        assert!(bodies_of(&values, &[[0.0; 3]]).is_none());
        let mut missing = new_values(1200.0, 150.0, 3000.0);
        missing.remove("width");
        assert!(bodies_of(&missing, &straight(50000.0)).is_none());
    }
}

#[cfg(test)]
mod corner_tests {
    use super::*;

    /// Two 25 m pieces at a right angle, 50 m in all, 1.2 m wide: each corner trim is half the
    /// width, so the run is 48.8 m.
    fn bent_path() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [25000.0, 0.0, 0.0],
            [25000.0, 25000.0, 0.0],
        ]
    }

    fn values_at(percent: f64, path: &[Point]) -> Values {
        let width = 1200.0;
        let rise = percent / 100.0 * run(path, width);
        new_values(width, 150.0, rise)
    }

    /// A 6 percent ramp with landings at its corners: the end is the rise above the start, and
    /// each flight's slope is the shown 6 percent, not steeper, because the landings take none.
    #[test]
    fn a_six_percent_ramp_with_landings_keeps_its_flights_at_six_percent() {
        let path = bent_path();
        let values = values_at(6.0, &path);
        let rise = number(&values, "rise").unwrap();
        let shown = slope(&values, &path).unwrap();
        assert!((shown - 0.06).abs() < 1e-9, "{shown}");
        let total = run(&path, 1200.0);
        for leg in legs_of(&path, 1200.0) {
            let share = rise * leg.run / total;
            assert!(
                (share / leg.run - shown).abs() < 1e-9,
                "a flight is steeper than shown"
            );
        }
        let risen: f64 = legs_of(&path, 1200.0)
            .iter()
            .map(|leg| rise * leg.run / total)
            .sum();
        assert!(
            (risen - rise).abs() < 1e-6,
            "the end is {risen} above the start, not {rise}"
        );
    }

    /// A right-angle corner: each flight keeps its run.
    #[test]
    fn a_right_angle_corner_fits() {
        assert!(corners_fit(&bent_path(), 1200.0));
    }

    /// A path that turns back on itself leaves its flight with no run, so it is refused.
    #[test]
    fn a_path_that_turns_back_on_itself_does_not_fit() {
        let back = vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0], [0.0, 0.0, 0.0]];
        assert!(!corners_fit(&back, 1200.0));
    }
}

#[cfg(test)]
mod landing_rise_tests {
    use super::*;

    /// The 50 m right-angle path, 1.2 m wide: the corners trim 0.6 m from each piece, so the sloped
    /// run is 48.8 m and 6 percent of it is a rise of 2928 mm. The path's own length would give
    /// 3000; the landings take no rise, so this is the number the code gives.
    #[test]
    fn a_six_percent_ramp_on_that_path_rises_2928() {
        let path = vec![
            [0.0, 0.0, 0.0],
            [25000.0, 0.0, 0.0],
            [25000.0, 25000.0, 0.0],
        ];
        let rise = 0.06 * run(&path, 1200.0);
        assert!((rise - 2928.0).abs() < 1e-6, "{rise}");
    }

    /// The arrow of the plan runs from the path's start to its end, and the rise climbs along the
    /// path, so the arrow points up the ramp from its low end.
    #[test]
    fn the_rise_climbs_along_the_path_from_its_low_end() {
        let path = vec![[0.0, 0.0, 0.0], [25000.0, 0.0, 0.0]];
        let values = new_values(1200.0, 150.0, 2000.0);
        let bodies = bodies_of(&values, &path).unwrap().unwrap();
        assert!(!bodies.is_empty());
    }
}

/// One piece of a straight ramp: a flight that takes its share of the rise, or a level rest landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A flight, from `start` to `end` along the path.
    Slope { start: f64, end: f64 },
    /// A corner between two legs, from `start` to `end` along the path: it takes no rise.
    Corner { start: f64, end: f64 },
    /// A rest landing, level, from `start` to `end` along the path.
    Level { start: f64, end: f64 },
}

/// The pieces of a straight ramp of `length`, in model units: a rest landing of `landing` after
/// each `every` of slope. A landing with no slope after it is left out, and the slope runs on to
/// the end. `every` of 0 gives one flight with no landings.
#[must_use]
pub fn straight_pieces(length: f64, every: f64, landing: f64) -> Vec<Piece> {
    if length <= 0.0 {
        return Vec::new();
    }
    if every <= 0.0 {
        return vec![Piece::Slope {
            start: 0.0,
            end: length,
        }];
    }
    let mut pieces = Vec::new();
    let mut at = 0.0;
    while at < length {
        let end = (at + every).min(length);
        pieces.push(Piece::Slope { start: at, end });
        at = end;
        if at >= length {
            break;
        }
        if at + landing >= length {
            // No slope would follow this landing: leave it out and run the slope to the end.
            pieces.push(Piece::Slope {
                start: at,
                end: length,
            });
            break;
        }
        pieces.push(Piece::Level {
            start: at,
            end: at + landing,
        });
        at += landing;
    }
    pieces
}

/// The length of a ramp's sloped pieces: what its rise is taken over.
#[must_use]
pub fn sloped_length(pieces: &[Piece]) -> f64 {
    pieces
        .iter()
        .filter_map(|piece| match piece {
            Piece::Slope { start, end } => Some(end - start),
            Piece::Level { .. } => None,
        })
        .sum()
}

#[cfg(test)]
mod piece_tests {
    use super::*;

    fn level_starts(pieces: &[Piece]) -> Vec<f64> {
        pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Level { start, .. } => Some(*start),
                Piece::Slope { .. } => None,
            })
            .collect()
    }

    fn check(scale: f64) {
        let pieces = straight_pieces(50.0 * scale, 10.0 * scale, 1.5 * scale);
        let starts = level_starts(&pieces);
        let want = [10.0, 21.5, 33.0, 44.5];
        assert_eq!(starts.len(), 4, "{starts:?}");
        for (got, want) in starts.iter().zip(want) {
            assert!((got - want * scale).abs() < 1e-9, "{starts:?}");
        }
        assert!((sloped_length(&pieces) - 44.0 * scale).abs() < 1e-9);
        // The rise of 6 percent over the sloped length: 2640 mm, or 2.64 m.
        assert!((0.06 * sloped_length(&pieces) - 2.64 * scale).abs() < 1e-9);
    }

    /// 50 m straight, a landing of 1.5 m after each 10 m of slope: landings at 10, 21.5, 33 and
    /// 44.5 m, a last 4 m of slope, sloped length 44 m, so 6 percent gives a rise of 2640 mm.
    #[test]
    fn fifty_metres_with_landings_every_ten_metres_in_millimetres() {
        check(1000.0);
    }

    /// The same ramp in a metre model: the numbers are the metres themselves.
    #[test]
    fn fifty_metres_with_landings_every_ten_metres_in_metres() {
        check(1.0);
    }

    /// A landing with no slope after it is left out, and the slope runs on to the end.
    #[test]
    fn a_landing_with_no_slope_after_it_is_left_out() {
        let pieces = straight_pieces(11.0, 10.0, 1.5);
        assert!(level_starts(&pieces).is_empty());
        assert!((sloped_length(&pieces) - 11.0).abs() < 1e-9);
    }

    /// No landings when the spacing is 0: one flight.
    #[test]
    fn no_spacing_gives_one_flight() {
        assert_eq!(
            straight_pieces(50.0, 0.0, 1.5),
            vec![Piece::Slope {
                start: 0.0,
                end: 50.0
            }]
        );
    }
}

/// The pieces of a whole path, in order along it: each leg's flights and rest landings, and the
/// corner between two legs, measured along the path from its first point. The sloped pieces are
/// what the rise is taken over; corners and landings take none.
#[must_use]
pub fn path_pieces(path: &[Point], width: f64, every: f64, landing: f64) -> Vec<Piece> {
    let legs = legs_of(path, width);
    let mut pieces = Vec::new();
    let mut at = 0.0;
    let mut previous_end: Option<f64> = None;
    for leg in &legs {
        let run_start = at + leg.start_trim;
        if let Some(end) = previous_end {
            pieces.push(Piece::Corner {
                start: end,
                end: run_start,
            });
        }
        for piece in straight_pieces(leg.run, every, landing) {
            pieces.push(match piece {
                Piece::Slope { start, end } => Piece::Slope {
                    start: start + run_start,
                    end: end + run_start,
                },
                Piece::Level { start, end } => Piece::Level {
                    start: start + run_start,
                    end: end + run_start,
                },
                Piece::Corner { start, end } => Piece::Corner {
                    start: start + run_start,
                    end: end + run_start,
                },
            });
        }
        previous_end = Some(run_start + leg.run);
        at += leg.start_trim + leg.run + leg.end_trim;
    }
    pieces
}

#[cfg(test)]
mod path_piece_tests {
    use super::*;

    /// The 50 m right-angle path, 1.2 m wide: two 25 m legs, each trimmed 0.6 m at the corner.
    fn bent() -> Vec<Point> {
        vec![
            [0.0, 0.0, 0.0],
            [25000.0, 0.0, 0.0],
            [25000.0, 25000.0, 0.0],
        ]
    }

    /// With no landings: the first leg's flight, the corner from 24.4 m to 25.6 m, then the second
    /// flight. The sloped length is the run, 48.8 m.
    #[test]
    fn a_bent_path_has_its_corner_between_its_flights() {
        let pieces = path_pieces(&bent(), 1200.0, 0.0, 1500.0);
        assert_eq!(
            pieces,
            vec![
                Piece::Slope {
                    start: 0.0,
                    end: 24400.0
                },
                Piece::Corner {
                    start: 24400.0,
                    end: 25600.0
                },
                Piece::Slope {
                    start: 25600.0,
                    end: 50000.0
                },
            ]
        );
        assert!((sloped_length(&pieces) - 48800.0).abs() < 1e-9);
    }
}

#[cfg(test)]
mod landing_geometry_tests {
    use super::*;

    /// 50 m straight, 1.2 m wide, with a rest landing of 1.5 m after each 10 m of slope, at a rise
    /// of 2.64 m (6 percent of the 44 m sloped length). In millimetres and in metres alike: five
    /// flights and four landings, five flight footprints, eight lines across the landings, and a
    /// sloped length of 44 m.
    fn check(scale: f64) {
        let path = vec![[0.0, 0.0, 0.0], [50000.0 * scale, 0.0, 0.0]];
        let mut values = new_values(1200.0 * scale, 150.0 * scale, 2640.0 * scale);
        values.insert(
            "landing_every".to_owned(),
            serde_json::json!(10000.0 * scale),
        );
        values.insert(
            "landing_length".to_owned(),
            serde_json::json!(1500.0 * scale),
        );
        let bodies = bodies_of(&values, &path).unwrap().unwrap();
        assert_eq!(bodies.len(), 9);
        let (every, length) = landings_of(&values);
        assert_eq!(footprints(1200.0 * scale, &path, every, length).len(), 5);
        assert_eq!(landing_lines(1200.0 * scale, &path, every, length).len(), 8);
        assert!((sloped_of(&values, &path) - 44000.0 * scale).abs() < 1e-6);
    }

    #[test]
    fn the_landings_of_a_fifty_metre_ramp_in_millimetres() {
        check(1000.0);
    }

    #[test]
    fn the_landings_of_a_fifty_metre_ramp_in_metres() {
        check(1.0);
    }
}

#[cfg(test)]
mod drawn_length_tests {
    use super::*;

    /// One right-angle corner on a 50 m path, 1.2 m wide: the path as drawn is 50 m, the sloped run
    /// is 48.8 m, so the corner adds 1.2 m to what the user must draw for a given sloped run.
    #[test]
    fn the_corner_adds_its_trims_to_the_sloped_run() {
        let path = vec![
            [0.0, 0.0, 0.0],
            [25000.0, 0.0, 0.0],
            [25000.0, 25000.0, 0.0],
        ];
        let values = new_values(1200.0, 150.0, 0.0);
        assert!((drawn_length(&values, &path) - 50000.0).abs() < 1e-6);
        assert!((sloped_of(&values, &path) - 48800.0).abs() < 1e-6);
    }
}

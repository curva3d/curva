//! A ramp as an object. Its plan path and its rise are stored, and the slope is worked out from
//! them: typing a slope changes the rise. Each flight takes its share of the rise, in proportion to
//! its run; a corner of the path is a level landing, and so are the rest landings asked for. The
//! type is `curva-ramp`, so it cannot be taken for a library type, and an older Curva that does not
//! know it still opens the file. Its values are in metres, as every OPO object's are; [`Ramp`] is
//! the same settings in the model's unit.

use crate::ramp_path::{self, Kind, Piece};
use crate::ramps::{self, MAX_SLOPE};
use crate::settings::Parameter;
use curva_kernel::{Body, Curve, KernelError, Point};
use serde_json::{Map, Value, json};

/// The type name of a ramp object. Not a library type: an OPO ramp can take this name later.
pub const RAMP_TYPE: &str = "curva-ramp";

/// The steepest slope a ramp may have, in percent.
pub const MAX_PERCENT: f64 = MAX_SLOPE * 100.0;

/// A ramp's own settings, as an object's values, in metres.
pub type Values = Map<String, Value>;

/// The settings: name, label, group and default, in the order Properties shows them. The slope is
/// not among them: it is worked out from the rise and the run.
const SETTINGS: [(&str, &str, &str, f64); 6] = [
    ("width", "Width", "Size", 1.2),
    ("thickness", "Thickness", "Size", 0.15),
    ("rise", "Rise", "Height", 3.0),
    ("base_offset", "Base offset", "Height", 0.0),
    ("landing_every", "Landing every", "Rest landings", 0.0),
    ("landing_length", "Landing length", "Rest landings", 1.5),
];

/// The parameters of a ramp, for Properties.
#[must_use]
pub fn parameters() -> Vec<Parameter> {
    SETTINGS
        .iter()
        .map(|(name, label, group, default)| Parameter {
            name: (*name).to_owned(),
            label: (*label).to_owned(),
            group: (*group).to_owned(),
            kind: "length".to_owned(),
            default: json!(default),
            options: Vec::new(),
        })
        .collect()
}

/// Why a ramp cannot be as asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    /// The width, the thickness or the rise is not above zero, or a landing's size is below it.
    NoSize,
    /// The slope would be this steep, in percent: more than [`MAX_PERCENT`].
    TooSteep(f64),
    /// A corner turns back too sharply, or two corners are too close, for the width.
    NoRoomForCorner,
}

/// A ramp's settings in the model's unit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    /// Across the ramp.
    pub width: f64,
    /// Of the slab, across the slope.
    pub thickness: f64,
    /// From the low end to the top.
    pub rise: f64,
    /// Up from the height the path is drawn at to the low end.
    pub base_offset: f64,
    /// The slope between two rest landings; 0 for none.
    pub landing_every: f64,
    /// The length of a rest landing.
    pub landing_length: f64,
}

impl Ramp {
    /// The settings an object keeps, each the type's own where it keeps none. `unit` is the
    /// millimetres of one model unit.
    #[must_use]
    pub fn of(values: &Values, unit: f64) -> Self {
        let [
            width,
            thickness,
            rise,
            base_offset,
            landing_every,
            landing_length,
        ] = SETTINGS.map(|(name, _, _, default)| {
            let metres = values.get(name).and_then(Value::as_f64);
            metres.unwrap_or(default) * 1000.0 / unit
        });
        Self {
            width,
            thickness,
            rise,
            base_offset,
            landing_every,
            landing_length,
        }
    }

    /// The settings as an object keeps them, in metres.
    #[must_use]
    pub fn values(&self, unit: f64) -> Values {
        let own = [
            self.width,
            self.thickness,
            self.rise,
            self.base_offset,
            self.landing_every,
            self.landing_length,
        ];
        SETTINGS
            .iter()
            .zip(own)
            .map(|((name, ..), size)| ((*name).to_owned(), json!(size * unit / 1000.0)))
            .collect()
    }

    /// The flights, corners and rest landings along the path.
    #[must_use]
    pub fn pieces(&self, path: &[Point]) -> Vec<Piece> {
        ramp_path::pieces(path, self.width, self.landing_every, self.landing_length)
    }

    /// The length of the flights in plan, which the rise is taken over. Corners and rest landings
    /// take none of it.
    #[must_use]
    pub fn sloped_length(&self, path: &[Point]) -> f64 {
        ramp_path::sloped_length(&self.pieces(path))
    }

    /// How far above its low end the ramp is, `along` its path.
    #[must_use]
    pub fn climbed(&self, path: &[Point], along: f64) -> f64 {
        let pieces = self.pieces(path);
        let below = pieces.iter().filter(|piece| piece.kind == Kind::Flight);
        let climbed: f64 = below
            .map(|piece| (along.min(piece.end) - piece.start).max(0.0))
            .sum();
        let total = ramp_path::sloped_length(&pieces);
        if total > 0.0 {
            self.rise * climbed / total
        } else {
            0.0
        }
    }

    /// The slope in percent. `None` for a path with no flight.
    #[must_use]
    pub fn percent(&self, path: &[Point]) -> Option<f64> {
        let run = self.sloped_length(path);
        (run > 0.0).then(|| self.rise / run * 100.0)
    }

    /// The rise a slope in percent gives over this path.
    #[must_use]
    pub fn rise_for(&self, percent: f64, path: &[Point]) -> f64 {
        percent / 100.0 * self.sloped_length(path)
    }

    /// Whether the ramp can be made along `path`.
    ///
    /// # Errors
    /// The first thing that is wrong with it.
    pub fn check(&self, path: &[Point]) -> Result<(), Refusal> {
        let sizes = [self.width, self.thickness, self.rise];
        let landings = [self.landing_every, self.landing_length];
        if !(sizes.iter().all(|size| *size > 0.0) && landings.iter().all(|size| *size >= 0.0)) {
            return Err(Refusal::NoSize);
        }
        if !ramp_path::corners_fit(path, self.width) {
            return Err(Refusal::NoRoomForCorner);
        }
        match self.percent(path) {
            // A rise worked out from 12 percent may come back a hair above it.
            Some(percent) if percent > MAX_PERCENT * (1.0 + 1e-9) => {
                Err(Refusal::TooSteep(percent))
            }
            Some(_) => Ok(()),
            None => Err(Refusal::NoSize),
        }
    }

    /// The ramp's bodies along its path, in order: its flights and its landings. Each landing is
    /// level at the height the flights have reached there. None for a path with no flight.
    ///
    /// # Errors
    /// The kernel's reason when a body cannot be made.
    pub fn bodies(&self, path: &[Point]) -> Result<Vec<Body>, KernelError> {
        let pieces = self.pieces(path);
        let total = ramp_path::sloped_length(&pieces);
        if total <= 0.0 {
            return Ok(Vec::new());
        }
        let legs = ramp_path::legs_of(path, self.width);
        let mut height = path.first().map_or(0.0, |p| p[2]) + self.base_offset;
        let mut corner = 0;
        let mut bodies = Vec::new();
        for piece in pieces {
            if piece.kind == Kind::Corner {
                if let Some(outline) = ramp_path::corner_outline(&legs, corner, self.width) {
                    let top = outline.map(|p| [p[0], p[1], height]);
                    let curve = Curve::polyline(top.to_vec(), true)?;
                    let down = [0.0, 0.0, -1.0];
                    bodies.push(Body::extruded(&[curve], down, self.thickness, true)?);
                }
                corner += 1;
                continue;
            }
            // The middle is on this leg whichever leg the ends round to.
            let Some(middle) = ramp_path::station(&legs, piece.middle()) else {
                continue;
            };
            let length = piece.length();
            let rise = match piece.kind {
                Kind::Flight => self.rise * length / total,
                Kind::Rest | Kind::Corner => 0.0,
            };
            let from = [
                middle.at[0] - middle.along[0] * length / 2.0,
                middle.at[1] - middle.along[1] * length / 2.0,
                height,
            ];
            bodies.push(ramps::flight(
                from,
                middle.along,
                length,
                rise,
                self.width,
                self.thickness,
            )?);
            height += rise;
        }
        Ok(bodies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ramp in millimetres with no rest landings.
    fn ramp(rise: f64) -> Ramp {
        Ramp {
            width: 1200.0,
            thickness: 150.0,
            rise,
            base_offset: 0.0,
            landing_every: 0.0,
            landing_length: 1500.0,
        }
    }

    fn straight(length: f64) -> Vec<Point> {
        vec![[0.0, 0.0, 0.0], [length, 0.0, 0.0]]
    }

    fn corner(first: f64, second: f64) -> Vec<Point> {
        vec![[0.0; 3], [first, 0.0, 0.0], [first, second, 0.0]]
    }

    fn cubic_metres(bodies: &[Body]) -> f64 {
        let volumes = bodies.iter().map(|b| b.volume().expect("a volume"));
        volumes.sum::<f64>() / 1e9
    }

    #[test]
    fn a_ramp_has_its_settings_as_rows_with_their_defaults() {
        let rows = parameters();
        let names: Vec<&str> = rows.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "width",
                "thickness",
                "rise",
                "base_offset",
                "landing_every",
                "landing_length"
            ]
        );
        assert_eq!(rows[2].default, json!(3.0));
    }

    /// Kept in metres and read in the model's unit, whichever it is.
    #[test]
    fn the_settings_are_kept_in_metres_and_read_in_the_models_unit() {
        let kept = ramp(3000.0).values(1.0);
        assert_eq!(kept["width"], json!(1.2));
        assert_eq!(kept["rise"], json!(3.0));
        assert_eq!(Ramp::of(&kept, 1.0), ramp(3000.0));
        assert!((Ramp::of(&kept, 1000.0).width - 1.2).abs() < 1e-12);
        // What an object does not keep is the type's own.
        assert_eq!(Ramp::of(&Values::new(), 1.0), ramp(3000.0));
    }

    #[test]
    fn a_straight_ramp_of_1200_by_150_rising_3000_over_50000_has_the_hand_worked_volume() {
        let bodies = ramp(3000.0).bodies(&straight(50000.0)).expect("it builds");
        assert_eq!(bodies.len(), 1, "a straight ramp has no landing");
        assert!((cubic_metres(&bodies) - 9.016186).abs() < 1e-4);
    }

    #[test]
    fn the_slope_is_worked_out_from_the_rise_and_the_run() {
        let path = straight(50000.0);
        assert!((ramp(3000.0).percent(&path).unwrap() - 6.0).abs() < 1e-9);
        assert!((ramp(1.0).rise_for(6.0, &path) - 3000.0).abs() < 1e-9);
    }

    /// 3000 mm needs a run of 25000 mm at the steepest: at that it passes, any shorter it does not.
    #[test]
    fn a_ramp_steeper_than_twelve_percent_is_refused() {
        assert_eq!(ramp(3000.0).check(&straight(25000.0)), Ok(()));
        let steep = ramp(3000.0).check(&straight(20000.0));
        assert!(matches!(steep, Err(Refusal::TooSteep(p)) if (p - 15.0).abs() < 1e-9));
    }

    #[test]
    fn a_size_of_nothing_is_refused() {
        let path = straight(50000.0);
        assert_eq!(ramp(0.0).check(&path), Err(Refusal::NoSize));
        assert_eq!(ramp(f64::NAN).check(&path), Err(Refusal::NoSize));
        let thin = Ramp {
            width: -1.0,
            ..ramp(3000.0)
        };
        assert_eq!(thin.check(&path), Err(Refusal::NoSize));
        assert_eq!(ramp(3000.0).check(&[[0.0; 3]]), Err(Refusal::NoSize));
    }

    /// Two 25 m legs, 48.8 m of them sloped, so 6 percent rises 2928 mm.
    #[test]
    fn the_corner_takes_no_rise() {
        let path = corner(25000.0, 25000.0);
        assert!((ramp(1.0).rise_for(6.0, &path) - 2928.0).abs() < 1e-6);
    }

    /// 10000 then 8000 at a right angle, width 1200: runs of 9400 and 7400, 16800 in all, so the
    /// first flight takes 900 x 9400 / 16800 = 503.57 mm of the rise.
    #[test]
    fn a_corner_adds_one_level_landing_at_the_height_reached_there() {
        let bodies = ramp(900.0)
            .bodies(&corner(10000.0, 8000.0))
            .expect("it builds");
        assert_eq!(bodies.len(), 3, "two flights with a landing between");
        let top = |body: &Body| body.bounds().expect("bounds").1[2];
        assert!((top(&bodies[0]) - 503.5714).abs() < 1e-3);
        assert!((top(&bodies[1]) - 503.5714).abs() < 1e-3);
        assert!((top(&bodies[2]) - 900.0).abs() < 1e-3);
        // The landing is 1200 square and 150 thick.
        assert!((cubic_metres(&bodies[1..2]) - 0.216).abs() < 1e-9);
    }

    /// Flights and landings meet and never overlap: seen from above they cover the path's length
    /// by its width, whichever way it turns.
    #[test]
    fn the_landing_meets_its_flights_edge_to_edge() {
        for second in [8000.0, -8000.0] {
            let bodies = ramp(900.0)
                .bodies(&corner(10000.0, second))
                .expect("it builds");
            let bounds: Vec<_> = bodies.iter().map(|b| b.bounds().expect("bounds")).collect();
            assert!((bounds[0].1[0] - bounds[1].0[0]).abs() < 1e-6, "{bounds:?}");
            // The first flight is as wide as the landing and beside it, the second above it.
            for (flight, axis) in [(0, 1), (2, 0)] {
                for end in [0, 1] {
                    let of =
                        |b: &([f64; 3], [f64; 3])| if end == 0 { b.0[axis] } else { b.1[axis] };
                    let (flight, landing) = (of(&bounds[flight]), of(&bounds[1]));
                    assert!((flight - landing).abs() < 1e-6, "{bounds:?}");
                }
            }
            let gap = if second > 0.0 {
                bounds[2].0[1] - bounds[1].1[1]
            } else {
                bounds[1].0[1] - bounds[2].1[1]
            };
            assert!(gap.abs() < 1e-6, "{bounds:?}");
        }
    }

    /// 900 over the flights: 503.57 at the landing, all along it, and all of it at the top.
    #[test]
    fn the_height_climbed_stays_level_along_the_landing() {
        let (ramp, path) = (ramp(900.0), corner(10000.0, 8000.0));
        for (along, want) in [
            (0.0, 0.0),
            (9400.0, 503.5714),
            (10000.0, 503.5714),
            (10600.0, 503.5714),
            (18000.0, 900.0),
        ] {
            let climbed = ramp.climbed(&path, along);
            assert!((climbed - want).abs() < 1e-3, "{climbed} at {along}");
        }
    }

    #[test]
    fn the_base_offset_lifts_the_low_end() {
        let lifted = Ramp {
            base_offset: 500.0,
            ..ramp(900.0)
        };
        let bodies = lifted.bodies(&straight(20000.0)).expect("it builds");
        let (_, high) = bodies[0].bounds().expect("bounds");
        assert!((high[2] - 1400.0).abs() < 1e-6, "{high:?}");
    }

    #[test]
    fn a_path_with_no_run_builds_nothing() {
        assert!(ramp(900.0).bodies(&[[0.0; 3]]).expect("nothing").is_empty());
    }

    /// 50 m straight with a rest landing of 1.5 m after each 10 m of slope: five flights and four
    /// landings, in millimetres and in metres alike.
    #[test]
    fn the_rest_landings_of_a_fifty_metre_ramp() {
        for scale in [1000.0, 1.0] {
            let ramp = Ramp {
                width: 1.2 * scale,
                thickness: 0.15 * scale,
                rise: 2.64 * scale,
                base_offset: 0.0,
                landing_every: 10.0 * scale,
                landing_length: 1.5 * scale,
            };
            let path = straight(50.0 * scale);
            assert_eq!(ramp.bodies(&path).expect("it builds").len(), 9);
            assert!((ramp.percent(&path).unwrap() - 6.0).abs() < 1e-9);
        }
    }
}

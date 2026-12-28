//! The fingerprint of an object's plan and the key of its sampled outlines: a hash of every word that
//! decides the page, so a change in any of them shows as a new fingerprint.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;

use super::*;

/// Two 64-bit hashes of the same words, one from a different start, so that the halves differ. The
/// words are the bits of every coordinate and every style field, hashed directly: no text is built.
struct PlanHash(DefaultHasher, DefaultHasher);

impl PlanHash {
    fn new() -> Self {
        let mut second = DefaultHasher::new();
        second.write_u8(1);
        Self(DefaultHasher::new(), second)
    }

    fn word(&mut self, value: u64) {
        self.0.write_u64(value);
        self.1.write_u64(value);
    }

    fn number(&mut self, value: f64) {
        self.word(value.to_bits());
    }

    fn count(&mut self, value: usize) {
        self.word(value as u64);
    }

    fn text(&mut self, value: &str) {
        self.count(value.len());
        self.0.write(value.as_bytes());
        self.1.write(value.as_bytes());
    }

    fn point(&mut self, point: &Point) {
        for value in point {
            self.number(*value);
        }
    }

    fn points(&mut self, points: &[Point]) {
        self.count(points.len());
        for point in points {
            self.point(point);
        }
    }

    fn finish(&self) -> u128 {
        (u128::from(self.0.finish()) << 64) | u128::from(self.1.finish())
    }
}

/// An interpolated curve's points and closedness, and the tangents given (none when absent, so
/// curves made without them hash as before).
fn hash_interpolated(
    hash: &mut PlanHash,
    points: &[Point],
    closed: bool,
    start_tangent: Option<Point>,
    end_tangent: Option<Point>,
) {
    hash.word(7);
    hash.points(points);
    hash.word(u64::from(closed));
    for (word, direction) in [(8, start_tangent), (9, end_tangent)] {
        if let Some(d) = direction {
            hash.word(word);
            hash.points(&[d]);
        }
    }
}

/// Every word of a curve, by its kind: each variant is taken apart in full.
fn hash_curve(hash: &mut PlanHash, curve: &Curve) {
    match curve {
        Curve::Point { at } => {
            hash.word(0);
            hash.point(at);
        }
        Curve::Line { start, end } => {
            hash.word(1);
            hash.point(start);
            hash.point(end);
        }
        Curve::Polyline { points, closed } => {
            hash.word(2);
            hash.points(points);
            hash.word(u64::from(*closed));
        }
        Curve::Circle {
            centre,
            radius,
            x,
            y,
        } => {
            hash.word(3);
            hash.point(centre);
            hash.number(*radius);
            hash.point(x);
            hash.point(y);
        }
        Curve::Arc {
            centre,
            radius,
            x,
            y,
            sweep,
        } => {
            hash.word(4);
            hash.point(centre);
            hash.number(*radius);
            hash.point(x);
            hash.point(y);
            hash.number(*sweep);
        }
        Curve::Nurbs {
            degree,
            knots,
            points,
            weights,
        } => {
            hash.word(5);
            hash.count(*degree);
            hash.count(knots.len());
            for knot in knots {
                hash.number(*knot);
            }
            hash.points(points);
            hash.count(weights.len());
            for weight in weights {
                hash.number(*weight);
            }
        }
        Curve::Compound { segments } => {
            hash.word(6);
            hash.count(segments.len());
            for segment in segments {
                hash_curve(hash, segment);
            }
        }
        Curve::Interpolated {
            points,
            closed,
            start_tangent,
            end_tangent,
        } => hash_interpolated(hash, points, *closed, *start_tangent, *end_tangent),
    }
}

/// The hatch's line families or solid colour, and its scale mode, every word.
fn hash_spec(hash: &mut PlanHash, spec: &Option<HatchSpec>) {
    match spec {
        None => hash.word(0),
        Some(HatchSpec::Lines { scale, families }) => {
            hash.word(1);
            hash.word(match scale {
                ScaleMode::Paper => 0,
                ScaleMode::Model => 1,
            });
            hash.count(families.len());
            for family in families {
                let LineFamily {
                    angle,
                    origin,
                    offset,
                    dashes,
                } = family;
                hash.number(*angle);
                hash.number(origin[0]);
                hash.number(origin[1]);
                hash.number(offset[0]);
                hash.number(offset[1]);
                hash.count(dashes.len());
                for dash in dashes {
                    hash.number(*dash);
                }
            }
        }
        Some(HatchSpec::Solid { colour }) => {
            hash.word(2);
            hash.text(colour);
        }
    }
}

/// A 128-bit fingerprint of an object's plan parts, hashed directly from every coordinate and style
/// field, so a change to any of them changes it. Each struct is taken apart in full: a field added
/// later does not compile until it is hashed too.
pub(super) fn fingerprint(part: &Option<Parts>) -> u128 {
    let mut hash = PlanHash::new();
    let Some(Parts {
        regions,
        samples,
        lines,
        below,
        above,
        above_choice,
        texts,
    }) = part
    else {
        hash.word(0);
        return hash.finish();
    };
    hash.word(1);
    hash.word(match above_choice {
        AboveChoice::ByStyle => 0,
        AboveChoice::Overhead => 1,
    });
    hash.count(regions.len());
    for region in regions {
        hash_region(&mut hash, region);
    }
    hash_samples(&mut hash, samples);
    hash.count(lines.len());
    for line in lines {
        hash_curve(&mut hash, line);
    }
    for group in [below, above] {
        hash.count(group.len());
        for line in group {
            hash_curve(&mut hash, line);
        }
    }
    hash.count(texts.len());
    for PlacedText { text, room } in texts {
        hash_text(&mut hash, text);
        hash.word(room.map_or(u64::MAX, f64::to_bits));
    }
    hash.finish()
}

/// One region's loops, level, layer, material and hatch, in that order.
fn hash_region(hash: &mut PlanHash, region: &PlanHatch) {
    let PlanHatch {
        loops,
        layer,
        level,
        hatch,
    } = region;
    hash.count(loops.len());
    for outline in loops {
        hash_curve(hash, outline);
    }
    hash.word(u64::from(*layer));
    hash.word(match level {
        Level::Low => 0,
        Level::Medium => 1,
        Level::High => 2,
    });
    let HatchDef { material, spec } = hatch;
    hash.text(material);
    hash_spec(hash, spec);
}

/// Each object's sampled loops: whether each loop was sampled, and its points if so.
fn hash_samples(hash: &mut PlanHash, samples: &[Vec<Option<Vec<Point>>>]) {
    hash.count(samples.len());
    for loops in samples {
        hash.count(loops.len());
        for sample in loops {
            match sample {
                None => hash.word(0),
                Some(points) => {
                    hash.word(1);
                    hash.points(points);
                }
            }
        }
    }
}

/// One label: its text, its anchor and axes, its height, font, alignment and style.
fn hash_text(hash: &mut PlanHash, text: &Text) {
    let Text {
        content,
        origin,
        x,
        y,
        height,
        font,
        align,
        style,
        columns,
        heading_rows,
        total_rows,
    } = text;
    hash.text(content);
    hash.point(origin);
    hash.point(x);
    hash.point(y);
    hash.number(*height);
    match font {
        None => hash.word(0),
        Some(name) => {
            hash.word(1);
            hash.text(name);
        }
    }
    hash.word(match align {
        TextAlign::Left => 0,
        TextAlign::Centre => 1,
        TextAlign::Right => 2,
    });
    hash.word(*style);
    // A table's columns and rows: a change of width, alignment or rows redraws the plan.
    hash.word(columns.len() as u64);
    for column in columns {
        hash.number(column.width);
        hash.word(match column.align {
            TextAlign::Left => 0,
            TextAlign::Centre => 1,
            TextAlign::Right => 2,
        });
    }
    hash.word(*heading_rows as u64);
    hash.word(*total_rows as u64);
}

/// The box of an object's sampled plan points in the sheet's plane, or a point at the origin when it
/// has none. The store uses it to find the objects that can meet this one.
pub(super) fn plan_box(parts: Option<&Parts>) -> Box2 {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    if let Some(parts) = parts {
        for point in parts.samples.iter().flatten().flatten().flatten() {
            for (axis, value) in point[..2].iter().enumerate() {
                lo[axis] = lo[axis].min(*value);
                hi[axis] = hi[axis].max(*value);
            }
        }
    }
    if lo[0] > hi[0] {
        return [[0.0; 2]; 2];
    }
    [lo, hi]
}

/// The key of an object's sampled outlines: its id and every loop of its placed regions.
pub(super) fn sample_key(id: u64, regions: &[PlanHatch]) -> u128 {
    let mut hash = PlanHash::new();
    hash.word(id);
    hash.count(regions.len());
    for region in regions {
        hash.count(region.loops.len());
        for curve in &region.loops {
            hash_curve(&mut hash, curve);
        }
    }
    hash.finish()
}

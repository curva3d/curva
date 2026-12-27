//! The `Pyramid` command.

use crate::Message;
use crate::commands::arguments::*;
use crate::commands::nurbs::curves::polygon::automatic_star;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_kernel::{Body, Curve, Point, cross, dot, sub, unit};

const STAR: &str = "Star";

/// `Pyramid`: a pyramid on a regular polygon: its centre, a corner (or, with `Circumscribed`,
/// the middle of a side), then its height. With `Star` the base is a star: a second radius comes
/// before the height, Enter taking the one Rhino 8 takes, as `Polygon` does. `NumSides` sets how
/// many sides.
#[derive(Default)]
pub struct Pyramid;

/// Where the height is among the answers: after the star's second radius, when there is one.
fn height_at(cx: &Context<'_>) -> usize {
    if cx.mode == Some(STAR) { 3 } else { 2 }
}

impl Recipe for Pyramid {
    const NAME: &'static str = "pyramid";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::whole("NumSides", 5, 3, 100),
        OptionDef::toggle("Circumscribed", false),
        OptionDef::mode(STAR),
    ];

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        let mut steps = vec![StepDef::point("prompt.pyramid.centre")];
        if let Some(c) = point(cx, 0) {
            // Circumscribed only changes a polygon, not a star, so it is not offered with Star.
            let offered: &[&str] = if cx.mode == Some(STAR) {
                &[]
            } else {
                &["Circumscribed"]
            };
            steps.push(
                StepDef::point("prompt.pyramid.corner")
                    .from(c)
                    .offering(offered),
            );
            if point(cx, 1).is_some() {
                if cx.mode == Some(STAR) {
                    steps.push(
                        StepDef::number("prompt.polygon.star_radius")
                            .from(c)
                            .optional(),
                    );
                }
                if cx.values.len() >= height_at(cx) {
                    steps.push(StepDef::along("prompt.pyramid.height", c, up(cx)));
                }
            }
        }
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let (Some(c), Some(corner)) = (point(cx, 0), point(cx, 1)) else {
            return Ok(Made::default());
        };
        let normal = up(cx);
        let toward = sub(corner, c);
        let flat = sub(toward, normal.map(|v| v * dot(toward, normal)));
        let x = unit(flat).ok_or_else(|| Message::new("error.reference_point"))?;
        let y = cross(normal, x);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let sides = cx.number("NumSides").round().max(3.0) as usize;
        let step = std::f64::consts::TAU / sides as f64;
        let mut radius = dot(flat, flat).sqrt();
        let mut start = 0.0;
        let star = cx.mode == Some(STAR);
        if cx.toggle("Circumscribed") && !star {
            radius /= (step / 2.0).cos();
            start = step / 2.0;
        }
        let at = |angle: f64, radius: f64| {
            plus(plus(c, x, radius * angle.cos()), y, radius * angle.sin())
        };
        let corners: Vec<Point> = if star {
            let inner = number(cx, 2).unwrap_or(radius * automatic_star(sides));
            if radius <= 1e-9 || inner <= 1e-9 {
                return Err(Message::new("error.bad_radius"));
            }
            (0..sides)
                .flat_map(|i| {
                    let angle = step * i as f64;
                    [at(angle, radius), at(angle + step / 2.0, inner)]
                })
                .collect()
        } else {
            (0..sides)
                .map(|i| at(start + step * i as f64, radius))
                .collect()
        };
        let base = Curve::polyline(corners, true).map_err(|e| failed(&e))?;
        if number(cx, height_at(cx)).is_some_and(|h| h.abs() <= 1e-9) {
            return Err(Message::new("error.bad_distance"));
        }
        let Some(height) = number(cx, height_at(cx)).filter(|h| h.abs() > 1e-9) else {
            return Ok(Made {
                guides: vec![base],
                ..Made::default()
            });
        };
        let body = Body::pyramid(&base, plus(c, normal, height)).map_err(|e| failed(&e))?;
        Ok(Made {
            add: vec![Shape::Body(body)],
            message: Some(Message::new("done.pyramid")),
            ..Made::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;

    use curva_document::Document;

    fn last_volume(doc: &Document) -> f64 {
        doc.state()
            .objects
            .last()
            .unwrap()
            .shape
            .body()
            .unwrap()
            .volume()
            .unwrap()
    }

    /// The volume Rhino 8 gave: 4 points, radius 4, second radius 1, 3 high. With Enter for the
    /// second radius, 5 points give Rhino's regular star.
    #[test]
    fn star_pyramids_as_rhino() {
        for (steps, expected) in [
            (
                ["pyramid", "NumSides", "4", "star", "0,0", "4,0", "1", "3"],
                11.313_71,
            ),
            (
                ["pyramid", "NumSides", "5", "star", "0,0", "4,0", "", "3"],
                17.961_12,
            ),
        ] {
            let mut doc = Document::default();
            run(&mut doc, &steps);
            let found = last_volume(&doc);
            assert!((found - expected).abs() < 1e-4, "{steps:?}: {found}");
        }
    }

    #[test]
    fn pyramids_on_regular_polygons() {
        let mut doc = Document::default();
        run(&mut doc, &["pyramid", "NumSides", "4", "0,0", "1,0", "3"]);
        // A square of diagonal 2 (area 2), 3 high: volume 2.
        assert!(
            (last_volume(&doc) - 2.0).abs() < 1e-6,
            "{}",
            last_volume(&doc)
        );
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "pyramid",
                "NumSides",
                "4",
                "Circumscribed",
                "0,0",
                "1,0",
                "3",
            ],
        );
        // Sides touching radius 1: a 2 × 2 square, volume 4.
        assert!(
            (last_volume(&doc) - 4.0).abs() < 1e-6,
            "{}",
            last_volume(&doc)
        );
    }
}

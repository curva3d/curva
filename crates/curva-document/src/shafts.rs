//! Shafts (lifts, stairs, risers): a closed outline with a base and a top, which cuts every slab
//! it crosses. The outline's holes come from the same hole links as a slab's holes made from
//! curves (`hole_links`); this module holds the rules that decide which slabs a shaft cuts.

/// Whether a shaft from `base` to `top` (metres, `base < top`) reaches into a slab whose
/// faces lie at `slab_bottom` and `slab_top`. A shaft that only touches a face does not cut it.
#[must_use]
pub fn reaches(base: f64, top: f64, slab_bottom: f64, slab_top: f64) -> bool {
    base < slab_top && top > slab_bottom
}

/// The key of the user text that marks a closed curve as a shaft. Its value is `base top`, in
/// metres, as [`format_span`] writes it.
pub const SHAFT_KEY: &str = ".curva.shaft";

/// The shaft span as the user text holds it: `base top`, in metres.
#[must_use]
pub fn format_span(base: f64, top: f64) -> String {
    format!("{base} {top}")
}

/// The base and top a shaft text holds, in metres, or `None` when it is not a shaft span with `base < top`.
#[must_use]
pub fn parse_span(text: &str) -> Option<(f64, f64)> {
    let mut parts = text.split_whitespace();
    let base: f64 = parts.next()?.parse().ok()?;
    let top: f64 = parts.next()?.parse().ok()?;
    (parts.next().is_none() && base.is_finite() && top.is_finite() && base < top)
        .then_some((base, top))
}

/// The user text key of a slab's span: its bottom and top faces in metres, as [`format_span`]
/// writes them. The slab's own build sets it with [`Document::set_slab_span`].
pub const SLAB_SPAN_KEY: &str = ".curva.slab_span";

/// The user text key of the shafts that make holes in a slab: their curve ids, by the sync.
pub const SLAB_SHAFTS_KEY: &str = ".curva.slab_shafts";

/// The input key of a slab's hole number `n` (see `curva_architecture::slabs::hole`).
fn hole_input(n: usize) -> String {
    format!("hole {n}")
}

/// A shaft as the sync reads it: its curve, its corners and its span in metres.
struct Shaft {
    id: u64,
    ring: Vec<curva_kernel::Point>,
    base: f64,
    top: f64,
}

/// Why a shaft's span or curve was refused. A refused change makes no edit, so it records no undo step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaftRefusal {
    /// The base is not below the top, or one of them is not a finite number.
    Span,
    /// The curve is not in the model.
    NoCurve,
}

impl crate::Document {
    /// Marks closed curve `curve` as a shaft from `base` to `top` metres. Refused, with the reason,
    /// when the curve is not there or the span is not one `base < top`; nothing is changed then.
    pub fn set_shaft(&mut self, curve: u64, base: f64, top: f64) -> Result<(), ShaftRefusal> {
        if base >= top || !base.is_finite() || !top.is_finite() {
            return Err(ShaftRefusal::Span);
        }
        let Some(object) = self.state.object_mut(curve) else {
            return Err(ShaftRefusal::NoCurve);
        };
        std::sync::Arc::make_mut(object)
            .user_text
            .insert(SHAFT_KEY.to_owned(), format_span(base, top));
        self.refresh_opo();
        Ok(())
    }

    /// Sets the span of slab `slab`: its bottom and top faces in metres. False when there is no
    /// such object or the span is not one `bottom < top`.
    pub fn set_slab_span(&mut self, slab: u64, bottom: f64, top: f64) -> bool {
        if bottom >= top || !bottom.is_finite() || !top.is_finite() {
            return false;
        }
        let Some(object) = self.state.object_mut(slab) else {
            return false;
        };
        std::sync::Arc::make_mut(object)
            .user_text
            .insert(SLAB_SPAN_KEY.to_owned(), format_span(bottom, top));
        self.refresh_opo();
        true
    }
}

/// The key of the user text that turns a shaft's plan diagonals off: `0`. Without it they show.
pub const SHAFT_DIAGONALS_KEY: &str = ".curva.shaft.diagonals";

/// Whether a shaft's plan diagonals show, from its user text. On unless it says `0`.
#[must_use]
pub fn diagonals_shown(text: Option<&str>) -> bool {
    text != Some("0")
}

/// Whether a shaft from `base` to `top` (metres) shows on the plan at `level` (metres): only on
/// the plans whose level lies between the two.
#[must_use]
pub fn plan_shows(base: f64, top: f64, level: f64) -> bool {
    base <= level && level <= top
}

/// The plan diagonals of a shaft outline, in plan (the z of its first corner). A four-corner
/// outline gets its two opposite pairs joined. Any other outline with corners gets the two
/// longest chords between non-adjacent corners that stay inside it. A round one (more than sixteen
/// corners) gets two diameters, at 45° and 135°.
#[must_use]
pub fn shaft_diagonals(corners: &[curva_kernel::Point]) -> Vec<[curva_kernel::Point; 2]> {
    let n = corners.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 4 {
        return vec![[corners[0], corners[2]], [corners[1], corners[3]]];
    }
    if n > 16 {
        let (lo, hi) = match bounds_of(corners) {
            Some(bounds) => bounds,
            None => return Vec::new(),
        };
        let centre = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let radius = corners
            .iter()
            .map(|p| ((p[0] - centre[0]).powi(2) + (p[1] - centre[1]).powi(2)).sqrt())
            .sum::<f64>()
            / n as f64;
        let z = corners[0][2];
        let diameter = |angle: f64| {
            let (s, c) = angle.sin_cos();
            [
                [centre[0] - radius * c, centre[1] - radius * s, z],
                [centre[0] + radius * c, centre[1] + radius * s, z],
            ]
        };
        return vec![
            diameter(std::f64::consts::FRAC_PI_4),
            diameter(3.0 * std::f64::consts::FRAC_PI_4),
        ];
    }
    let outline: Vec<curva_kernel::Point> = corners.to_vec();
    let edges: Vec<(curva_kernel::Point, curva_kernel::Point)> =
        (0..n).map(|i| (outline[i], outline[(i + 1) % n])).collect();
    let mut chords: Vec<(f64, [curva_kernel::Point; 2])> = Vec::new();
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (a, b) = (outline[i], outline[j]);
            let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, a[2]];
            let crossing = edges
                .iter()
                .any(|(c, d)| crate::hole_links::crosses(a, b, *c, *d));
            if crate::hole_links::inside(&outline, mid) && !crossing {
                let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
                chords.push((length, [a, b]));
            }
        }
    }
    chords.sort_by(|x, y| y.0.total_cmp(&x.0));
    chords.into_iter().take(2).map(|(_, pair)| pair).collect()
}

impl crate::Document {
    /// The span of a slab from its built copy: the lowest and highest faces of its solids, in
    /// metres. `None` until the slab is built.
    fn built_span(&self, object: &crate::opo::OpoObject) -> Option<(f64, f64)> {
        let definition = self
            .state
            .blocks
            .iter()
            .find(|d| Some(d.id) == object.built)?;
        let mut span: Option<(f64, f64)> = None;
        for part in &definition.objects {
            let Some((lo, hi)) = part.shape.bounds() else {
                continue;
            };
            span = Some(match span {
                None => (lo[2], hi[2]),
                Some((low, high)) => (low.min(lo[2]), high.max(hi[2])),
            });
        }
        let to_metres = self.state.unit.millimetres() / 1000.0;
        span.map(|(low, high)| (low * to_metres, high * to_metres))
            .filter(|(low, high)| low < high)
    }

    /// The top face of the highest slab under `outline`: a slab counts when its outline's box
    /// overlaps the outline's box in plan. `None` when no built slab is under it, in metres.
    #[must_use]
    pub fn top_of_slabs_under(&self, outline: &[curva_kernel::Point]) -> Option<f64> {
        let (lo, hi) = bounds_of(outline)?;
        self.state
            .objects
            .iter()
            .filter_map(|o| {
                let crate::Shape::Opo(slab) = &o.shape else {
                    return None;
                };
                let (slab_lo, slab_hi) = bounds_of(slab.inputs.get(crate::opo::BOUNDARY)?)?;
                let overlaps = (0..2).all(|i| slab_lo[i] <= hi[i] && slab_hi[i] >= lo[i]);
                overlaps.then(|| self.built_span(slab)).flatten()
            })
            .map(|(_, top)| top)
            .reduce(f64::max)
    }

    /// The slabs whose outline a shaft's `ring` touches at an edge or a corner without cutting
    /// them: the shaft leaves them whole, and the Shaft command says which. A slab its ring lies
    /// wholly inside, or one it lies wholly outside, is not named.
    #[must_use]
    pub fn slabs_touched_by(&self, ring: &[curva_kernel::Point]) -> Vec<u64> {
        let Some((lo, hi)) = bounds_of(ring) else {
            return Vec::new();
        };
        self.state
            .objects
            .iter()
            .filter(|o| {
                let crate::Shape::Opo(slab) = &o.shape else {
                    return false;
                };
                let Some(outline) = slab.inputs.get(crate::opo::BOUNDARY) else {
                    return false;
                };
                let Some((slab_lo, slab_hi)) = bounds_of(outline) else {
                    return false;
                };
                let boxes_meet = (0..2).all(|i| slab_lo[i] <= hi[i] && slab_hi[i] >= lo[i]);
                let shares_a_point = ring
                    .iter()
                    .any(|p| crate::hole_links::inside(outline, *p) || on_outline(outline, *p))
                    || outline
                        .iter()
                        .any(|p| crate::hole_links::inside(ring, *p) || on_outline(ring, *p));
                boxes_meet
                    && shares_a_point
                    && !crate::hole_links::fits(outline, ring)
                    && !crate::hole_links::fits(ring, outline)
            })
            .map(|o| o.id)
            .collect()
    }

    /// Makes each slab's shaft holes: one for each shaft that reaches the slab's span and fits in
    /// its outline. A hole made by a shaft that no longer does is taken out, so deleting a shaft,
    /// or moving it or the slab out of reach, closes the hole. Holes made from curves stay as
    /// they are. A slab with no span has no shaft holes.
    pub(crate) fn sync_shaft_holes(&mut self) -> bool {
        let mut any = false;
        let shafts = shafts_of(self);
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            let crate::Shape::Opo(slab) = &object.shape else {
                continue;
            };
            let outline = slab
                .inputs
                .get(crate::opo::BOUNDARY)
                .cloned()
                .unwrap_or_default();
            let span = object
                .user_text
                .get(SLAB_SPAN_KEY)
                .and_then(|text| parse_span(text))
                .or_else(|| self.built_span(slab));
            let previous: Vec<u64> = object
                .user_text
                .get(SLAB_SHAFTS_KEY)
                .map(|text| {
                    text.split_whitespace()
                        .filter_map(|s| s.parse().ok())
                        .collect()
                })
                .unwrap_or_default();
            let count = (0..)
                .take_while(|n| slab.inputs.contains_key(&hole_input(*n)))
                .count();
            let old: Vec<(Option<u64>, Vec<curva_kernel::Point>)> = (0..count)
                .map(|n| {
                    (
                        slab.hole_curves.get(n).copied().flatten(),
                        slab.inputs[&hole_input(n)].clone(),
                    )
                })
                .collect();
            let desired: Vec<&Shaft> = match span {
                Some((bottom, face)) => shafts
                    .iter()
                    .filter(|s| {
                        reaches(s.base, s.top, bottom, face)
                            && crate::hole_links::fits(&outline, &s.ring)
                    })
                    .collect(),
                None => Vec::new(),
            };
            let mut entries: Vec<(Option<u64>, Vec<curva_kernel::Point>)> = old
                .iter()
                .filter(|(link, _)| !link.is_some_and(|c| previous.contains(&c)))
                .cloned()
                .collect();
            entries.extend(desired.iter().map(|s| (Some(s.id), s.ring.clone())));
            let ids: Vec<u64> = desired.iter().map(|s| s.id).collect();
            let text = ids.iter().map(u64::to_string).collect::<Vec<_>>().join(" ");
            let was = object
                .user_text
                .get(SLAB_SHAFTS_KEY)
                .cloned()
                .unwrap_or_default();
            if entries == old && text == was {
                continue;
            }
            any = true;
            let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
            if let crate::Shape::Opo(slab) = &mut object.shape {
                write_holes(slab, count, &entries);
            }
            if text.is_empty() {
                object.user_text.remove(SLAB_SHAFTS_KEY);
            } else {
                object.user_text.insert(SLAB_SHAFTS_KEY.to_owned(), text);
            }
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::{format_span, parse_span, reaches};

    #[test]
    fn a_span_is_kept_as_base_and_top_in_metres() {
        assert_eq!(parse_span(&format_span(0.0, 6.0)), Some((0.0, 6.0)));
        assert_eq!(parse_span("3.2 6"), Some((3.2, 6.0)));
        assert_eq!(parse_span("6 0"), None);
        assert_eq!(parse_span("0 6 1"), None);
        assert_eq!(parse_span("nothing"), None);
    }

    #[test]
    fn a_shaft_cuts_only_the_slabs_its_height_reaches() {
        // Three slabs, 0.2 m thick at 0, 3 and 6 m; the shaft runs from 0 to 6 m.
        assert!(reaches(0.0, 6.0, 0.0, 0.2));
        assert!(reaches(0.0, 6.0, 3.0, 3.2));
        assert!(reaches(0.0, 6.0, 5.8, 6.0));
        // A shaft from 3.2 m to 6 m only touches the first slab's top face: not cut.
        assert!(!reaches(3.2, 6.0, 0.0, 0.2));
    }
}

#[cfg(test)]
mod document_tests {
    use crate::Document;
    use crate::opo::{BOUNDARY, OpoObject};
    use curva_kernel::Curve;

    /// A 6 m by 4 m slab outline in millimetres, and a 2 m by 3 m shaft inside it, from 0 to 6 m.
    fn slab_and_shaft(doc: &mut Document, bottom: f64) -> u64 {
        let outline = vec![
            [0.0, 0.0, 0.0],
            [6000.0, 0.0, 0.0],
            [6000.0, 4000.0, 0.0],
            [0.0, 4000.0, 0.0],
        ];
        let slab = doc.add_opo(OpoObject::new("IfcSlab").with_input(BOUNDARY, outline));
        assert!(doc.set_slab_span(slab, bottom, bottom + 0.2));
        slab
    }

    #[test]
    fn a_shaft_cuts_each_slab_it_reaches_and_closes_when_it_goes() {
        let mut doc = Document::default();
        let slabs: Vec<u64> = [0.0, 3.0, 6.0]
            .into_iter()
            .map(|bottom| slab_and_shaft(&mut doc, bottom))
            .collect();
        let shaft = doc.add(
            Curve::polyline(
                vec![
                    [1000.0, 500.0, 0.0],
                    [3000.0, 500.0, 0.0],
                    [3000.0, 3500.0, 0.0],
                    [1000.0, 3500.0, 0.0],
                ],
                true,
            )
            .expect("a closed polyline"),
        );
        assert!(doc.set_shaft(shaft, 0.0, 6.0).is_ok());
        let holes = |doc: &Document, id: u64| {
            doc.opo_object(id)
                .map(|o| o.inputs.keys().filter(|k| k.starts_with("hole ")).count())
                .unwrap_or(0)
        };
        // From 0 to 6 m the shaft reaches the slabs at 0 and 3 m; the slab at 6 m only has its
        // face at the shaft's top, so it is not cut.
        assert_eq!(holes(&doc, slabs[0]), 1);
        assert_eq!(holes(&doc, slabs[1]), 1);
        assert_eq!(holes(&doc, slabs[2]), 0);
        // Deleting the shaft closes its holes.
        doc.remove(&[shaft]);
        doc.refresh_opo();
        assert_eq!(holes(&doc, slabs[0]), 0);
        assert_eq!(holes(&doc, slabs[1]), 0);
    }
}

/// Whether plan point `p` lies on an edge of the closed outline `poly`, to within a micrometre.
fn on_outline(poly: &[curva_kernel::Point], p: curva_kernel::Point) -> bool {
    const TOLERANCE: f64 = 1e-6;
    (0..poly.len()).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let across = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        length > 0.0
            && across.abs() <= TOLERANCE * length
            && (0..2)
                .all(|k| p[k] >= a[k].min(b[k]) - TOLERANCE && p[k] <= a[k].max(b[k]) + TOLERANCE)
    })
}

/// The shafts of a document: each closed curve marked with a valid span, with its corners.
fn shafts_of(doc: &crate::Document) -> Vec<Shaft> {
    doc.state
        .objects
        .iter()
        .filter_map(|o| {
            let (base, top) = parse_span(o.user_text.get(SHAFT_KEY)?)?;
            let crate::Shape::Curve(curve) = &o.shape else {
                return None;
            };
            Some(Shaft {
                id: o.id,
                ring: crate::hole_links::closed_corners(curve)?,
                base,
                top,
            })
        })
        .collect()
}

/// Replaces the first `count` holes of `slab` with `entries`: each hole's link to its curve, and
/// its outline. The links are kept only when one of them is set.
fn write_holes(
    slab: &mut crate::opo::OpoObject,
    count: usize,
    entries: &[(Option<u64>, Vec<curva_kernel::Point>)],
) {
    for n in 0..count {
        slab.inputs.remove(&hole_input(n));
    }
    for (n, (_, ring)) in entries.iter().enumerate() {
        slab.inputs.insert(hole_input(n), ring.clone());
    }
    let links: Vec<Option<u64>> = entries.iter().map(|(link, _)| *link).collect();
    slab.hole_curves = if links.iter().all(Option::is_none) {
        Vec::new()
    } else {
        links
    };
}

/// The lowest and highest corners of `points` in plan, or `None` when there are none.
fn bounds_of(points: &[curva_kernel::Point]) -> Option<(curva_kernel::Point, curva_kernel::Point)> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(lo, hi), p| {
        (
            std::array::from_fn(|i| lo[i].min(p[i])),
            std::array::from_fn(|i| hi[i].max(p[i])),
        )
    }))
}

#[cfg(test)]
mod diagonal_tests {
    use super::{diagonals_shown, plan_shows, shaft_diagonals};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_turned_rectangle_is_crossed_by_its_opposite_corners() {
        // A 2 m square turned by 30 degrees, centred at the origin, in metres.
        let (s, c) = 30f64.to_radians().sin_cos();
        let corner = |x: f64, y: f64| [x * c - y * s, x * s + y * c, 0.0];
        let corners = [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ];
        let lines = shaft_diagonals(&corners);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], [corners[0], corners[2]]);
        assert_eq!(lines[1], [corners[1], corners[3]]);
        // Each diagonal of a 2 m square is 2 * sqrt(2) m long.
        let length =
            |l: &[[f64; 3]; 2]| ((l[1][0] - l[0][0]).powi(2) + (l[1][1] - l[0][1]).powi(2)).sqrt();
        assert!(close(length(&lines[0]), 2.0 * 2f64.sqrt()));
    }

    #[test]
    fn an_l_shape_gets_two_chords_inside_it() {
        // An L of 4 by 4 m with a 2 m by 2 m corner cut out, in metres.
        let corners = [
            [0.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [4.0, 2.0, 0.0],
            [2.0, 2.0, 0.0],
            [2.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ];
        let lines = shaft_diagonals(&corners);
        assert_eq!(lines.len(), 2);
        for line in &lines {
            // Each chord joins two corners, and its middle lies inside the L.
            assert!(corners.contains(&line[0]) && corners.contains(&line[1]));
            let mid = [
                (line[0][0] + line[1][0]) / 2.0,
                (line[0][1] + line[1][1]) / 2.0,
                0.0,
            ];
            assert!(crate::hole_links::inside(&corners, mid));
        }
    }

    #[test]
    fn a_round_shaft_gets_two_diameters_of_its_radius() {
        // A 20-sided shape of radius 1 m, in metres.
        let corners: Vec<[f64; 3]> = (0..20)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 20.0;
                [a.cos(), a.sin(), 0.0]
            })
            .collect();
        let lines = shaft_diagonals(&corners);
        assert_eq!(lines.len(), 2);
        for line in &lines {
            let len =
                ((line[1][0] - line[0][0]).powi(2) + (line[1][1] - line[0][1]).powi(2)).sqrt();
            assert!(close(len, 2.0));
        }
    }

    #[test]
    fn the_switch_is_on_unless_the_shaft_says_zero() {
        assert!(diagonals_shown(None));
        assert!(!diagonals_shown(Some("0")));
        assert!(diagonals_shown(Some("1")));
    }

    #[test]
    fn a_shaft_shows_on_the_plans_between_its_base_and_top() {
        // A shaft from 0 to 6 m: the plans at 0, 3 and 6 m show it; one at 7 m does not.
        assert!(plan_shows(0.0, 6.0, 0.0));
        assert!(plan_shows(0.0, 6.0, 3.0));
        assert!(plan_shows(0.0, 6.0, 6.0));
        assert!(!plan_shows(0.0, 6.0, 7.0));
    }
}

#[cfg(test)]
mod touch_tests {
    use crate::Document;
    use crate::opo::{BOUNDARY, OpoObject};

    #[test]
    fn a_shaft_that_touches_a_slab_edge_names_it_and_one_inside_does_not() {
        let mut doc = Document::default();
        let slab = doc.add_opo(OpoObject::new("IfcSlab").with_input(
            BOUNDARY,
            vec![
                [0.0, 0.0, 0.0],
                [6000.0, 0.0, 0.0],
                [6000.0, 4000.0, 0.0],
                [0.0, 4000.0, 0.0],
            ],
        ));
        // A 2 m by 2 m shaft outside the slab, sharing its east edge from 1 m to 3 m.
        let touching = [
            [6000.0, 1000.0, 0.0],
            [8000.0, 1000.0, 0.0],
            [8000.0, 3000.0, 0.0],
            [6000.0, 3000.0, 0.0],
        ];
        assert_eq!(doc.slabs_touched_by(&touching), vec![slab]);
        // A 2 m by 3 m shaft wholly inside the slab touches no edge.
        let inside = [
            [1000.0, 500.0, 0.0],
            [3000.0, 500.0, 0.0],
            [3000.0, 3500.0, 0.0],
            [1000.0, 3500.0, 0.0],
        ];
        assert!(doc.slabs_touched_by(&inside).is_empty());
    }
}

#[cfg(test)]
mod refusal_tests {
    use super::ShaftRefusal;
    use crate::Document;

    #[test]
    fn a_base_at_or_above_the_top_is_refused_with_its_reason() {
        let mut doc = Document::default();
        assert_eq!(doc.set_shaft(1, 6.0, 6.0), Err(ShaftRefusal::Span));
        assert_eq!(doc.set_shaft(1, 7.0, 6.0), Err(ShaftRefusal::Span));
    }

    #[test]
    fn a_missing_curve_is_refused_with_its_reason() {
        let mut doc = Document::default();
        assert_eq!(doc.set_shaft(1, 0.0, 6.0), Err(ShaftRefusal::NoCurve));
    }
}

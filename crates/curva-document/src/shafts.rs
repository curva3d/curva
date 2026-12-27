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
    (parts.next().is_none() && base.is_finite() && top.is_finite() && base < top).then_some((base, top))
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

impl crate::Document {
    /// Marks closed curve `curve` as a shaft from `base` to `top` metres. False when the curve is
    /// not there or the span is not one `base < top`.
    pub fn set_shaft(&mut self, curve: u64, base: f64, top: f64) -> bool {
        if base >= top || !base.is_finite() || !top.is_finite() {
            return false;
        }
        let Some(object) = self.state.object_mut(curve) else {
            return false;
        };
        std::sync::Arc::make_mut(object)
            .user_text
            .insert(SHAFT_KEY.to_owned(), format_span(base, top));
        self.refresh_opo();
        true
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

    /// The span of a slab from its built copy: the lowest and highest faces of its solids, in
    /// metres. `None` until the slab is built.
    fn built_span(&self, object: &crate::opo::OpoObject) -> Option<(f64, f64)> {
        let definition = self.state.blocks.iter().find(|d| Some(d.id) == object.built)?;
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

    /// Makes each slab's shaft holes: one for each shaft that reaches the slab's span and fits in
    /// its outline. A hole made by a shaft that no longer does is taken out, so deleting a shaft,
    /// or moving it or the slab out of reach, closes the hole. Holes made from curves stay as
    /// they are. A slab with no span has no shaft holes.
    pub(crate) fn sync_shaft_holes(&mut self) -> bool {
        let mut any = false;
        let shafts: Vec<Shaft> = self
            .state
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
            .collect();
        for index in 0..self.state.objects.len() {
            let object = &self.state.objects[index];
            let crate::Shape::Opo(slab) = &object.shape else {
                continue;
            };
            let outline = slab.inputs.get(crate::opo::BOUNDARY).cloned().unwrap_or_default();
            let span = object
                .user_text
                .get(SLAB_SPAN_KEY)
                .and_then(|text| parse_span(text))
                .or_else(|| self.built_span(slab));
            let previous: Vec<u64> = object
                .user_text
                .get(SLAB_SHAFTS_KEY)
                .map(|text| text.split_whitespace().filter_map(|s| s.parse().ok()).collect())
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
            let text = ids
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(" ");
            let was = object.user_text.get(SLAB_SHAFTS_KEY).cloned().unwrap_or_default();
            if entries == old && text == was {
                continue;
            }
            any = true;
            let object = std::sync::Arc::make_mut(&mut self.state.objects[index]);
            if let crate::Shape::Opo(slab) = &mut object.shape {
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
        assert!(doc.set_shaft(shaft, 0.0, 6.0));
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

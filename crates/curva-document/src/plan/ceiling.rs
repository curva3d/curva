//! The ceiling plan's selection: the same cut as the floor plan, with what lies above it, read from
//! below. An object shows when it reaches above the cut and does not rise above the ceiling, which is
//! the next slab's top (or the next level, or everything when there is none). Nothing is mirrored:
//! x and y are kept, and the lines are ordered from below so that nearer things hide farther ones.

use super::PlanCurve;
use std::collections::HashMap;

/// The heights an object reaches, in the model's unit: its bottom and its top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The lowest point of the object.
    pub bottom: f64,
    /// The highest point of the object.
    pub top: f64,
}

/// The lines of the ceiling plan, from the floor plan's lines and each object's heights. `parts`
/// pairs each line with the object it belongs to; `cut` is the plan's cut height and `limit` the
/// height the ceiling reaches. A line of an object without a span is left out.
#[must_use]
pub fn ceiling_selection(
    parts: &[(u64, PlanCurve)],
    spans: &HashMap<u64, Span>,
    cut: f64,
    limit: f64,
) -> Vec<PlanCurve> {
    let mut kept: Vec<(f64, PlanCurve)> = parts
        .iter()
        .filter_map(|(id, line)| {
            let span = spans.get(id)?;
            let shows = span.top > cut && span.bottom <= limit;
            shows.then(|| (span.bottom, line.clone()))
        })
        .collect();
    // Higher things first, so the lower, nearer ones are drawn over them.
    kept.sort_by(|a, b| b.0.total_cmp(&a.0));
    kept.into_iter().map(|(_, line)| line).collect()
}

/// The height the ceiling reaches above `cut`: the top of the lowest slab whose underside is at or
/// above the cut, since the slab is the ceiling and its own edges and openings show. Without a
/// slab, the next level's height, and without one of those no limit at all.
#[must_use]
pub fn ceiling_limit(slabs: &[Span], cut: f64, next_level: Option<f64>) -> f64 {
    slabs
        .iter()
        .filter(|span| span.bottom >= cut)
        .min_by(|a, b| a.bottom.total_cmp(&b.bottom))
        .map_or_else(|| next_level.unwrap_or(f64::INFINITY), |span| span.top)
}

impl crate::Document {
    /// The lowest and highest heights an object reaches: its built copy's solids for an OPO object,
    /// since the object itself has no extent, and its own bounds otherwise. `None` when it has none.
    #[must_use]
    pub fn object_span(&self, id: u64) -> Option<Span> {
        let object = self.state().objects.iter().find(|o| o.id == id)?;
        let boxes: Vec<(curva_kernel::Point, curva_kernel::Point)> = match &object.shape {
            crate::Shape::Opo(opo) => {
                let instance = opo.instance()?;
                self.instance_shapes(&instance)
                    .iter()
                    .filter_map(|(shape, _)| shape.bounds())
                    .collect()
            }
            other => other.bounds().into_iter().collect(),
        };
        boxes.into_iter().fold(None, |span, (lo, hi)| {
            Some(match span {
                None => Span {
                    bottom: lo[2],
                    top: hi[2],
                },
                Some(s) => Span {
                    bottom: s.bottom.min(lo[2]),
                    top: s.top.max(hi[2]),
                },
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    fn line(category: &str) -> PlanCurve {
        PlanCurve {
            curve: Curve::line([1000.0, 0.0, 0.0], [1000.0, 4000.0, 0.0]).expect("a line"),
            role: super::super::PlanRole::Projected,
            category: category.to_owned(),
            level: super::super::Level::Medium,
            hatch: None,
        }
    }

    fn scene(objects: &[(u64, &str, f64, f64)]) -> (Vec<(u64, PlanCurve)>, HashMap<u64, Span>) {
        let parts = objects
            .iter()
            .map(|&(id, cat, _, _)| (id, line(cat)))
            .collect();
        let spans = objects
            .iter()
            .map(|&(id, _, bottom, top)| (id, Span { bottom, top }))
            .collect();
        (parts, spans)
    }

    #[test]
    fn a_ceiling_is_the_slab_above_the_cut_or_the_next_level() {
        let slab = [
            Span {
                bottom: 3000.0,
                top: 3300.0,
            },
            Span {
                bottom: 6000.0,
                top: 6300.0,
            },
        ];
        assert_eq!(ceiling_limit(&slab, 1000.0, Some(4500.0)), 3300.0);
        assert_eq!(ceiling_limit(&[], 1000.0, Some(4500.0)), 4500.0);
        assert!(ceiling_limit(&[], 1000.0, None).is_infinite());
    }

    #[test]
    fn a_wall_point_stays_where_it_is_in_the_ceiling_plan() {
        let (parts, spans) = scene(&[(1, "wall", 0.0, 2700.0)]);
        let shown = ceiling_selection(&parts, &spans, 1000.0, 3000.0);
        assert_eq!(shown.len(), 1);
        assert_eq!(
            shown[0].curve, parts[0].1.curve,
            "the same place, not moved"
        );
    }

    #[test]
    fn a_beam_under_the_slab_shows() {
        let (parts, spans) = scene(&[(2, "beam", 2500.0, 2900.0)]);
        assert_eq!(ceiling_selection(&parts, &spans, 1000.0, 3000.0).len(), 1);
    }

    #[test]
    fn a_table_on_the_floor_does_not_show() {
        let (parts, spans) = scene(&[(3, "furniture", 0.0, 750.0)]);
        assert!(ceiling_selection(&parts, &spans, 1000.0, 3000.0).is_empty());
    }

    #[test]
    fn something_above_the_ceiling_does_not_show() {
        let (parts, spans) = scene(&[(4, "beam", 3300.0, 3600.0)]);
        assert!(ceiling_selection(&parts, &spans, 1000.0, 3000.0).is_empty());
    }
}

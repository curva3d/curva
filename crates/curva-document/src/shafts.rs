//! Shafts (lifts, stairs, risers): a closed outline with a base and a top, which cuts every slab
//! it crosses. The outline's holes come from the same hole links as a slab's holes made from
//! curves (`hole_links`); this module holds the rules that decide which slabs a shaft cuts.

/// Whether a shaft from `base` to `top` (millimetres, `base < top`) reaches into a slab whose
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

#[cfg(test)]
mod tests {
    use super::{format_span, parse_span, reaches};

    #[test]
    fn a_span_is_kept_as_base_and_top_in_millimetres() {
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

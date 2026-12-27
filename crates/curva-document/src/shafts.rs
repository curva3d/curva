//! Shafts (lifts, stairs, risers): a closed outline with a base and a top, which cuts every slab
//! it crosses. The outline's holes come from the same hole links as a slab's holes made from
//! curves (`hole_links`); this module holds the rules that decide which slabs a shaft cuts.

/// Whether a shaft from `base` to `top` (millimetres, `base < top`) reaches into a slab whose
/// faces lie at `slab_bottom` and `slab_top`. A shaft that only touches a face does not cut it.
#[must_use]
pub fn reaches(base: f64, top: f64, slab_bottom: f64, slab_top: f64) -> bool {
    base < slab_top && top > slab_bottom
}

#[cfg(test)]
mod tests {
    use super::reaches;

    #[test]
    fn a_shaft_cuts_only_the_slabs_its_height_reaches() {
        // Three slabs, 200 mm thick at 0, 3000 and 6000 mm; the shaft runs from 0 to 6000 mm.
        assert!(reaches(0.0, 6000.0, 0.0, 200.0));
        assert!(reaches(0.0, 6000.0, 3000.0, 3200.0));
        assert!(reaches(0.0, 6000.0, 5800.0, 6000.0));
        // A shaft from 3200 mm to 6000 mm only touches the first slab's top face: not cut.
        assert!(!reaches(3200.0, 6000.0, 0.0, 200.0));
        // In metres: from 3.2 m up, touching the slab at 0 to 0.2 m.
        assert!(!reaches(3200.0, 6000.0, 0.0, 200.0));
    }
}

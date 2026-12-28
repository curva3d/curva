//! An opening's elevation above zero, beside its sill height above the wall's base. The sill stays
//! the stored value; the elevation is the base plus the sill, and typing either one gives the other.
//! Both are in metres, as the openings' values store them.

/// Why an elevation cannot be typed: it is below the wall's base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BelowBase {
    /// The elevation is under the wall's base, so the sill would be negative.
    Yes,
}

/// The elevation above zero of an opening with this sill, on a wall whose base is `base`.
#[must_use]
pub fn elevation_of(base: f64, sill: f64) -> f64 {
    base + sill
}

/// The sill that puts an opening at this elevation, on a wall whose base is `base`.
///
/// # Errors
///
/// [`BelowBase::Yes`] when the elevation is under the wall's base.
pub fn sill_of(base: f64, elevation: f64) -> Result<f64, BelowBase> {
    let sill = elevation - base;
    if sill < -1e-9 {
        Err(BelowBase::Yes)
    } else {
        Ok(sill.max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_elevation_is_the_base_plus_the_sill_and_back() {
        assert!((elevation_of(2.8, 0.9) - 3.7).abs() < 1e-9);
        assert!((sill_of(2.8, 3.7).unwrap() - 0.9).abs() < 1e-9);
    }

    #[test]
    fn an_elevation_under_the_wall_base_is_refused() {
        assert_eq!(sill_of(2.8, 2.0), Err(BelowBase::Yes));
        assert_eq!(sill_of(2.8, 2.8), Ok(0.0));
    }
}

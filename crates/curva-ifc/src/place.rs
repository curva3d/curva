//! Moving a file's model near the origin. A model drawn or georeferenced far from the origin is moved
//! so its products lie in a box about zero; the move is reported, so the coordinates can be put back.

/// A model with an origin farther than this many metres from zero is moved.
pub const FAR_METRES: f64 = 100.0;

/// The move, in model units, that puts the centre of the products' box at the origin, when some origin
/// lies farther than `limit` from zero. `None` when the model is near enough as it is, or has no
/// products.
#[must_use]
pub fn shift_for(origins: &[[f64; 3]], limit: f64) -> Option<[f64; 3]> {
    let (first, rest) = origins.split_first()?;
    let far = origins.iter().any(|p| p.iter().any(|c| c.abs() > limit));
    if !far {
        return None;
    }
    let (mut low, mut high) = (*first, *first);
    for p in rest {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    Some(std::array::from_fn(|i| -(low[i] + high[i]) / 2.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_far_from_the_origin_is_moved_to_its_centre() {
        let origins = [[1_000_000.0, 0.0, 0.0], [1_002_000.0, 0.0, 0.0]];
        let shift = shift_for(&origins, 100_000.0).expect("a shift");
        assert_eq!(shift, [-1_001_000.0, 0.0, 0.0]);
    }

    #[test]
    fn a_model_near_the_origin_is_not_moved() {
        let origins = [[1000.0, 0.0, 0.0], [2000.0, 500.0, 0.0]];
        assert_eq!(shift_for(&origins, 100_000.0), None);
    }

    #[test]
    fn a_model_without_products_is_not_moved() {
        assert_eq!(shift_for(&[], 100_000.0), None);
    }
}

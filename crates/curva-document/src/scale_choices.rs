//! The scales a detail can be set to in the Properties panel: the usual ones, from 1:1 to 1:1000 and
//! the enlargements, and the detail's own scale when it is not one of them, so that a typed scale
//! stays in the list.

/// The usual scales, in the order the Properties panel lists them.
pub const USUAL: [f64; 15] = [
    1.0, 0.5, 0.2, 0.1, 0.05, 0.04, 0.02, 0.01, 0.005, 0.004, 0.002, 0.001, 2.0, 5.0, 10.0,
];

/// The scales to list for a detail whose scale is `current`: the usual ones, then `current` at the
/// end when it is not one of them.
#[must_use]
pub fn choices(current: Option<f64>) -> Vec<f64> {
    let mut list = USUAL.to_vec();
    if let Some(scale) = current
        && !list.iter().any(|usual| (usual - scale).abs() < 1e-12)
    {
        list.push(scale);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_usual_scales_are_listed_once_each() {
        assert_eq!(choices(None).len(), USUAL.len());
        assert_eq!(choices(Some(0.02)).len(), USUAL.len());
    }

    #[test]
    fn a_typed_scale_is_listed_after_the_usual_ones() {
        let list = choices(Some(1.0 / 37.0));
        assert_eq!(list.len(), USUAL.len() + 1);
        assert_eq!(list.last().copied(), Some(1.0 / 37.0));
    }
}

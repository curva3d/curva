//! A wall's plan length and its thickness. The thickness is the total of the wall's layers. Both are
//! shown and typed as shared sizes of [`crate::size_dimensions`], and the thickness grips of
//! [`crate::wall_handles`] change it.

use curva_kernel::Point;

/// The plan length between a wall's two ends, in the model's unit (millimetres).
pub(crate) fn plan_length(a: Point, b: Point) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The total thickness of a wall's layers in millimetres, from the layers OPO keeps in metres.
pub(crate) fn thickness_mm(layers: &[serde_json::Value]) -> f64 {
    layers
        .iter()
        .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
        .sum::<f64>()
        * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_length_is_the_plan_distance_between_the_ends() {
        assert_eq!(plan_length([0.0, 0.0, 0.0], [3000.0, 4000.0, 0.0]), 5000.0);
        assert_eq!(plan_length([1.0, 2.0, 9.0], [1.0, 2.0, 0.0]), 0.0);
    }

    #[test]
    fn the_thickness_is_the_sum_of_the_layers_in_millimetres() {
        let layers = [
            json!({"material": "brick", "thickness": 0.1}),
            json!({"material": "insulation", "thickness": 0.05}),
            json!({"material": "plaster"}),
        ];
        assert!((thickness_mm(&layers) - 150.0).abs() < 1e-9);
        assert_eq!(thickness_mm(&[]), 0.0);
    }
}

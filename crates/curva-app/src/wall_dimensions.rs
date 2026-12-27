//! The thickness of a selected wall, drawn in the view. Its length and height are the shared sizes
//! of [`crate::size_dimensions`], which a click types in. The thickness is the total of the wall's
//! layers, which a style may set, so it is not typed: a click on it brings Properties forward,
//! where the style is chosen. It is read from the wall and is temporary: drawn over the view and
//! never printed or saved.

/// The total thickness of a wall's layers in millimetres, from the layers OPO keeps in metres.
pub(crate) fn thickness_mm(layers: &[serde_json::Value]) -> f64 {
    layers
        .iter()
        .filter_map(|layer| layer.get("thickness").and_then(serde_json::Value::as_f64))
        .sum::<f64>()
        * 1000.0
}

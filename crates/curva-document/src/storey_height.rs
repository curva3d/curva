//! Storey heights, and the one start-up flag that waits on the first drawing.

use crate::Shape;

/// Set once the model has been drawn for the first time (#1190): background repairs then use the
/// cores the opening does not need.
pub static OPENING_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A wall that reaches the storey above keeps its height, which its storeys give: a change moves
/// its path only. Any other shape is as `mapped` left it.
pub fn keep_storey_height(before: &Shape, mapped: Shape) -> Shape {
    match (before, mapped) {
        (Shape::Opo(old), Shape::Opo(mut new))
            if old.level.is_some_and(|level| level.reaches_above) =>
        {
            if let Some(height) = old.values.get("unconnected_height") {
                new.values
                    .insert("unconnected_height".to_owned(), height.clone());
            }
            Shape::Opo(new)
        }
        (_, mapped) => mapped,
    }
}

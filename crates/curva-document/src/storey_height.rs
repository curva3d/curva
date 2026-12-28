//! The height a wall keeps when its storeys give it one.

use crate::Shape;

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

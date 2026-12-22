//! The top line a wall takes from the object above it (`WallExtend`), and stopping that
//! (`WallUnextend`). The line is the wall's `top_line` input, so the wall keeps it when the object
//! goes.

use curva_architecture::curtain_walls::{HEIGHT, HEIGHT_BEFORE, height_value};
use curva_document::Document;
use curva_document::opo::TOP_LINE;
use curva_kernel::Point;

/// Makes wall `wall` follow `object` with `line` as its top line, or, with both `None`, stops it.
pub(super) fn apply(doc: &mut Document, wall: u64, object: Option<u64>, line: Option<Vec<Point>>) {
    doc.edit_opo(wall, |o| {
        o.follows = object;
        match line {
            Some(line) => {
                o.inputs.insert(TOP_LINE.to_owned(), line);
            }
            None => {
                o.inputs.remove(TOP_LINE);
            }
        }
    });
}

/// Makes curtain wall `wall` follow `object` at `height` mm, keeping the height it had in
/// `HEIGHT_BEFORE` (once, so a second extension keeps the first), or, with both `None`, puts back
/// the height it had before.
pub(super) fn apply_curtain(
    doc: &mut Document,
    wall: u64,
    object: Option<u64>,
    height: Option<f64>,
) {
    doc.edit_opo(wall, |o| match (object, height) {
        (Some(object), Some(height)) => {
            if let Some(before) = o.values.get(HEIGHT).cloned() {
                o.values.entry(HEIGHT_BEFORE.to_owned()).or_insert(before);
            }
            o.follows = Some(object);
            o.values.insert(HEIGHT.to_owned(), height_value(height));
        }
        _ => {
            o.follows = None;
            if let Some(before) = o.values.remove(HEIGHT_BEFORE) {
                o.values.insert(HEIGHT.to_owned(), before);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_architecture::curtain_walls::CURTAIN_TYPE;
    use curva_document::opo::{OpoObject, PATH};

    #[test]
    fn extending_a_curtain_wall_keeps_its_height_for_unextend() {
        let mut doc = Document::default();
        let mut curtain = OpoObject::new(CURTAIN_TYPE)
            .with_input(PATH, vec![[0.0, 0.0, 0.0], [5000.0, 0.0, 0.0]]);
        curtain
            .values
            .insert(HEIGHT.to_owned(), height_value(2700.0));
        let id = doc.add_opo(curtain);
        apply_curtain(&mut doc, id, Some(9), Some(3000.0));
        apply_curtain(&mut doc, id, Some(9), Some(3100.0));
        let extended = doc.opo_object(id).expect("curtain wall");
        assert_eq!(extended.follows, Some(9));
        assert_eq!(extended.values.get(HEIGHT), Some(&height_value(3100.0)));
        assert_eq!(
            extended.values.get(HEIGHT_BEFORE),
            Some(&height_value(2700.0))
        );
        apply_curtain(&mut doc, id, None, None);
        let back = doc.opo_object(id).expect("curtain wall");
        assert_eq!(back.follows, None);
        assert_eq!(back.values.get(HEIGHT), Some(&height_value(2700.0)));
        assert!(!back.values.contains_key(HEIGHT_BEFORE));
    }
}

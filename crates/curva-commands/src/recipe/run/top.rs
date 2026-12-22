//! The top line a wall takes from the object above it (`WallExtend`), and stopping that
//! (`WallUnextend`). The line is the wall's `top_line` input, so the wall keeps it when the object
//! goes.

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

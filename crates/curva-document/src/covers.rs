//! A column's stepped top: where a slab covers the column's section, the section's part under the
//! slab is kept as the column's `covered` outline, and the outline follows the slab as it moves or
//! changes. A slab that is deleted leaves the column's last top in place, and undo brings the link
//! back, as doors keep their walls. The outline is in the column's own frame: across (its width)
//! and depth (its second side), in metres, with the column's roll turning that frame.

use crate::opo::{BOUNDARY, Cover, OpoObject, PATH, fingerprint};
use crate::{Document, Shape};
use curva_kernel::Point;
use serde_json::{Value, json};
use std::sync::Arc;

/// A point in the column's frame or in plan, in metres.
type Plane = [f64; 2];

/// The part of a slab's plan `boundary` (metres) that covers a column's section: the section, a
/// `width` by `depth` rectangle centred on `base` and turned by `roll_deg`, grown by `extension`.
/// Returned in the column's frame (across, depth), or empty when the slab does not reach it.
#[must_use]
pub fn covered_outline(
    boundary: &[Plane],
    base: Plane,
    width: f64,
    depth: f64,
    roll_deg: f64,
    extension: f64,
) -> Vec<Plane> {
    let (sin, cos) = roll_deg.to_radians().sin_cos();
    let mut outline: Vec<Plane> = boundary
        .iter()
        .map(|p| {
            let (dx, dy) = (p[0] - base[0], p[1] - base[1]);
            [dx * cos + dy * sin, -dx * sin + dy * cos]
        })
        .collect();
    let (half_width, half_depth) = (width / 2.0 + extension, depth / 2.0 + extension);
    outline = clip(&outline, 0, -half_width, true);
    outline = clip(&outline, 0, half_width, false);
    outline = clip(&outline, 1, -half_depth, true);
    outline = clip(&outline, 1, half_depth, false);
    if outline.len() < 3 {
        Vec::new()
    } else {
        outline
    }
}

/// Cuts a polygon by the line `axis` = `bound`, keeping the side at or above it (`keep_above`) or
/// at or below it (Sutherland–Hodgman, which is exact for a rectangle's sides).
fn clip(poly: &[Plane], axis: usize, bound: f64, keep_above: bool) -> Vec<Plane> {
    let inside = |p: &Plane| {
        if keep_above {
            p[axis] >= bound
        } else {
            p[axis] <= bound
        }
    };
    let mut out = Vec::new();
    for (i, &a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (inside_a, inside_b) = (inside(&a), inside(&b));
        if inside_a {
            out.push(a);
        }
        if inside_a != inside_b {
            let t = (bound - a[axis]) / (b[axis] - a[axis]);
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
        }
    }
    out
}

/// A plan point of model coordinates, in metres.
fn metres(point: &Point, unit: f64) -> Plane {
    [point[0] * unit, point[1] * unit]
}

/// A number of a column's own values, or zero.
fn number(object: &OpoObject, name: &str) -> f64 {
    object
        .values
        .get(name)
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
}

impl Document {
    /// Links column `column` to slab `slab`, so the column's top is cut where the slab covers its
    /// section, grown by `extension` metres. Returns false when either is not an OPO object of
    /// the right kind. The caller records the change.
    pub fn link_column_cover(&mut self, column: u64, slab: u64, extension: f64) -> bool {
        let column_ok = self
            .opo_object(column)
            .is_some_and(|o| o.inputs.get(PATH).is_some_and(|p| p.len() >= 2));
        let slab_ok = self
            .opo_object(slab)
            .is_some_and(|o| o.inputs.contains_key(BOUNDARY));
        if !column_ok || !slab_ok {
            return false;
        }
        self.edit_opo(column, |object| {
            object.cover = Some(Cover {
                slab,
                extension,
                from: 0,
            });
        });
        true
    }

    /// Recomputes the `covered` outline of each linked column whose slab, or own width, depth,
    /// roll or path, changed since it was last worked out. A column whose slab is gone keeps its
    /// last outline.
    pub(crate) fn refresh_covers(&mut self) {
        let unit = self.state.unit.millimetres() / 1000.0;
        let mut updates: Vec<(usize, OpoObject)> = Vec::new();
        for (index, object) in self.state.objects.iter().enumerate() {
            let Shape::Opo(column) = &object.shape else {
                continue;
            };
            let Some(cover) = column.cover else {
                continue;
            };
            let Some(slab) = self.opo_object(cover.slab) else {
                continue;
            };
            let Some(first) = column.inputs.get(PATH).and_then(|path| path.first()) else {
                continue;
            };
            let Some(boundary) = slab.inputs.get(BOUNDARY) else {
                continue;
            };
            let key = fingerprint(&format!(
                "{boundary:?} {first:?} {:?} {:?} {:?} {:?}",
                column.values.get("width"),
                column.values.get("depth"),
                column.values.get("roll"),
                cover.extension,
            ));
            if key == cover.from {
                continue;
            }
            let plan: Vec<Plane> = boundary.iter().map(|p| metres(p, unit)).collect();
            let outline = covered_outline(
                &plan,
                metres(first, unit),
                number(column, "width"),
                number(column, "depth"),
                number(column, "roll"),
                cover.extension,
            );
            let mut updated = column.clone();
            let loops: Vec<Vec<Plane>> = if outline.is_empty() {
                Vec::new()
            } else {
                vec![outline]
            };
            updated.values.insert("covered".into(), json!(loops));
            updated
                .values
                .insert("covered_extension".into(), json!(cover.extension));
            updated.cover = Some(Cover { from: key, ..cover });
            updates.push((index, updated));
        }
        for (index, updated) in updates {
            Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
        }
    }

    /// After copies are made: a copied column whose slab was copied with it takes the copy of the
    /// slab. A column whose slab was not copied keeps its link to that same slab.
    pub(crate) fn remap_covers(&mut self, old: &[u64], new: &[u64]) {
        for &id in new {
            let Some(index) = self.state.objects.iter().position(|o| o.id == id) else {
                continue;
            };
            let Shape::Opo(column) = &self.state.objects[index].shape else {
                continue;
            };
            let Some(cover) = column.cover else {
                continue;
            };
            let Some(at) = old.iter().position(|&o| o == cover.slab) else {
                continue;
            };
            let mut updated = column.clone();
            updated.cover = Some(Cover {
                slab: new[at],
                ..cover
            });
            Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLUMN: &str = "IfcColumn";
    const SLAB: &str = "IfcSlab";

    /// The area of a closed outline.
    fn area(outline: &[Plane]) -> f64 {
        let n = outline.len();
        let twice: f64 = (0..n)
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        (twice / 2.0).abs()
    }

    /// A square slab of `half` millimetres each way from the origin.
    fn square(half: f64) -> Vec<Point> {
        vec![
            [-half, -half, 0.0],
            [half, -half, 0.0],
            [half, half, 0.0],
            [-half, half, 0.0],
        ]
    }

    /// A 300 mm square column rising from the origin, in a millimetre model.
    fn column(doc: &mut Document, roll: f64) -> u64 {
        let mut object =
            OpoObject::new(COLUMN).with_input(PATH, vec![[0.0, 0.0, 0.0], [0.0, 0.0, 3000.0]]);
        object.values.insert("width".into(), json!(0.3));
        object.values.insert("depth".into(), json!(0.3));
        object.values.insert("roll".into(), json!(roll));
        doc.add_opo(object)
    }

    fn slab(doc: &mut Document, outline: Vec<Point>) -> u64 {
        doc.add_opo(OpoObject::new(SLAB).with_input(BOUNDARY, outline))
    }

    fn covered_area(doc: &Document, column: u64) -> f64 {
        let loops: Vec<Vec<Plane>> = doc
            .opo_object(column)
            .and_then(|o| o.values.get("covered"))
            .map(|v| serde_json::from_value(v.clone()).expect("loops"))
            .unwrap_or_default();
        loops.iter().map(|l| area(l)).sum()
    }

    #[test]
    fn a_slab_over_the_whole_section_covers_all_of_it() {
        let outline = covered_outline(
            &[[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            [0.0, 0.0],
            0.3,
            0.3,
            0.0,
            0.0,
        );
        assert!((area(&outline) - 0.09).abs() < 1e-9);
    }

    #[test]
    fn a_slab_edge_through_the_middle_covers_half_at_any_roll() {
        for roll in [0.0, 30.0, 90.0] {
            // The slab's edge is the line x = 0: half the section lies on its far side.
            let outline = covered_outline(
                &[[0.0, -1.0], [1.0, -1.0], [1.0, 1.0], [0.0, 1.0]],
                [0.0, 0.0],
                0.3,
                0.3,
                roll,
                0.0,
            );
            assert!((area(&outline) - 0.045).abs() < 1e-9, "roll {roll}");
        }
    }

    #[test]
    fn a_slab_turned_thirty_degrees_still_cuts_half_of_the_column() {
        let (sin, cos) = 30.0_f64.to_radians().sin_cos();
        // A slab whose one edge runs through the column's centre at 30 degrees.
        let rotate = |a: f64, b: f64| [a * cos - b * sin, a * sin + b * cos];
        let boundary = [
            rotate(0.0, -1.0),
            rotate(2.0, -1.0),
            rotate(2.0, 1.0),
            rotate(0.0, 1.0),
        ];
        let outline = covered_outline(&boundary, [0.0, 0.0], 0.3, 0.3, 0.0, 0.0);
        assert!((area(&outline) - 0.045).abs() < 1e-9);
    }

    #[test]
    fn a_slab_that_misses_the_column_covers_nothing() {
        let outline = covered_outline(
            &[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]],
            [0.0, 0.0],
            0.3,
            0.3,
            0.0,
            0.0,
        );
        assert!(outline.is_empty());
    }

    #[test]
    fn an_extension_grows_the_part_the_slab_may_cover() {
        // A slab that covers only the section's middle third in width, the rest beyond it.
        let boundary = [[0.05, -1.0], [1.0, -1.0], [1.0, 1.0], [0.05, 1.0]];
        let plain = covered_outline(&boundary, [0.0, 0.0], 0.3, 0.3, 0.0, 0.0);
        let grown = covered_outline(&boundary, [0.0, 0.0], 0.3, 0.3, 0.0, 0.1);
        assert!(area(&grown) > area(&plain));
    }

    #[test]
    fn a_stepped_top_covers_the_half_of_the_section_under_the_slab() {
        let mut doc = Document::default();
        let col = column(&mut doc, 0.0);
        // A slab whose edge is at x = 0 mm: half the 300 mm section lies under it.
        let plate = slab(
            &mut doc,
            vec![
                [0.0, -1000.0, 0.0],
                [1000.0, -1000.0, 0.0],
                [1000.0, 1000.0, 0.0],
                [0.0, 1000.0, 0.0],
            ],
        );
        assert!(doc.link_column_cover(col, plate, 0.0));
        doc.refresh_history();
        assert!((covered_area(&doc, col) - 0.045).abs() < 1e-9);
    }

    #[test]
    fn moving_the_slab_moves_the_cover_and_a_rotated_column_follows_too() {
        let mut doc = Document::default();
        let col = column(&mut doc, 30.0);
        let plate = slab(&mut doc, square(1000.0));
        assert!(doc.link_column_cover(col, plate, 0.0));
        doc.refresh_history();
        assert!((covered_area(&doc, col) - 0.09).abs() < 1e-9);
        // The slab is moved so that it covers nothing of the column.
        doc.edit_opo(plate, |object| {
            object.inputs.insert(
                BOUNDARY.to_owned(),
                vec![
                    [2000.0, 2000.0, 0.0],
                    [3000.0, 2000.0, 0.0],
                    [3000.0, 3000.0, 0.0],
                    [2000.0, 3000.0, 0.0],
                ],
            );
        });
        doc.refresh_history();
        assert!(covered_area(&doc, col).abs() < 1e-9);
    }

    #[test]
    fn a_column_whose_slab_is_unchanged_is_not_remade() {
        let mut doc = Document::default();
        let col = column(&mut doc, 0.0);
        let plate = slab(&mut doc, square(1000.0));
        assert!(doc.link_column_cover(col, plate, 0.0));
        doc.refresh_history();
        let index = doc
            .state()
            .objects
            .iter()
            .position(|o| o.id == col)
            .unwrap();
        let before = Arc::clone(&doc.state().objects[index]);
        doc.refresh_history();
        assert!(Arc::ptr_eq(&before, &doc.state().objects[index]));
    }

    #[test]
    fn deleting_the_slab_keeps_the_last_top_and_undo_brings_the_link_back() {
        let mut doc = Document::default();
        let col = column(&mut doc, 0.0);
        let plate = slab(&mut doc, square(1000.0));
        assert!(doc.link_column_cover(col, plate, 0.0));
        doc.refresh_history();
        let before = doc.state().clone();
        doc.remove(&[plate]);
        doc.refresh_history();
        assert!((covered_area(&doc, col) - 0.09).abs() < 1e-9);
        doc.record_change(before.clone());
        assert!(doc.undo());
        assert_eq!(doc.state(), &before);
        assert!(doc.opo_object(col).and_then(|o| o.cover).is_some());
    }

    #[test]
    fn a_linked_column_and_its_slab_open_as_they_were_saved() {
        let mut doc = Document::default();
        let col = column(&mut doc, 30.0);
        let plate = slab(&mut doc, square(1000.0));
        assert!(doc.link_column_cover(col, plate, 0.05));
        doc.refresh_history();
        let folder = std::env::temp_dir().join(format!("curva-covers-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("covers.curva");
        doc.save(&path).unwrap();
        let opened = Document::open(&path).unwrap();
        assert_eq!(opened.state(), doc.state());
        assert_eq!(
            opened.opo_object(col).and_then(|o| o.cover).map(|c| c.slab),
            Some(plate)
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_column_copied_with_its_slab_follows_the_copy_of_the_slab() {
        let mut doc = Document::default();
        let col = column(&mut doc, 0.0);
        let plate = slab(&mut doc, square(1000.0));
        assert!(doc.link_column_cover(col, plate, 0.0));
        doc.refresh_history();
        let copies = doc.copy(&[col, plate], [5000.0, 0.0, 0.0]);
        let (new_col, new_plate) = (copies[0], copies[1]);
        doc.refresh_history();
        let linked = doc
            .opo_object(new_col)
            .and_then(|o| o.cover)
            .map(|c| c.slab);
        assert_eq!(linked, Some(new_plate));
        assert!((covered_area(&doc, new_col) - 0.09).abs() < 1e-9);
        // The original keeps its own link to the original slab.
        let original = doc.opo_object(col).and_then(|o| o.cover).map(|c| c.slab);
        assert_eq!(original, Some(plate));
    }

    #[test]
    fn a_column_copied_alone_keeps_its_own_link_to_the_same_slab() {
        let mut doc = Document::default();
        let col = column(&mut doc, 0.0);
        let plate = slab(&mut doc, square(1000.0));
        assert!(doc.link_column_cover(col, plate, 0.0));
        doc.refresh_history();
        let copy = doc.copy(&[col], [5000.0, 0.0, 0.0])[0];
        doc.refresh_history();
        let linked = doc.opo_object(copy).and_then(|o| o.cover).map(|c| c.slab);
        assert_eq!(linked, Some(plate));
    }
}

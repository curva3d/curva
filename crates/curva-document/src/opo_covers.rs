//! A column's cover: the slab or roof that covers its top, the column standing under its
//! underside, and the cover's link kept when a copy is made.

use crate::opo::{OpoObject, PATH};
use crate::{Document, Shape};
use curva_kernel::Point;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A column's link to the slab or roof that covers its top: its top stands at the cover's lowest
/// height plus `extension`, in the model's unit. A cover that is deleted unlinks the column,
/// which keeps the top it had.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cover {
    /// The covering object, by id.
    pub object: u64,
    /// How far the column's top goes past the cover's lowest height, in the model's unit.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub extension: f64,
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

impl Document {
    /// The underside of a cover on the vertical axis through `(x, y)`: the lowest height where
    /// that line meets its built copy. `None` when the line misses the cover (outside it, or in
    /// an opening), or when the cover has no built copy yet.
    #[must_use]
    pub fn cover_underside(&self, id: u64, x: f64, y: f64) -> Option<f64> {
        let instance = self.opo_object(id)?.instance()?;
        let mut low: Option<f64> = None;
        for (shape, _) in self.instance_shapes(&instance) {
            let Shape::Body(body) = shape else {
                continue;
            };
            let Ok(mesh) = body.mesh() else {
                continue;
            };
            for triangle in &mesh.triangles {
                let [a, b, c] = triangle.map(|i| mesh.positions[i as usize]);
                if let Some(z) = height_under(a, b, c, x, y) {
                    low = Some(low.map_or(z, |l| l.min(z)));
                }
            }
        }
        low
    }

    /// Stands each covered column under its cover's underside on the column's axis. A cover that
    /// is gone unlinks its column, which keeps its top. A column whose axis misses its cover, or
    /// whose cover is not built yet, keeps its height. Returns whether any column changed.
    pub(crate) fn follow_covers(&mut self) -> bool {
        let mut changed = false;
        for index in 0..self.state.objects.len() {
            let Shape::Opo(object) = &self.state.objects[index].shape else {
                continue;
            };
            let Some(cover) = object.cover else {
                continue;
            };
            let mut updated = object.clone();
            if self.opo_object(cover.object).is_none() {
                updated.cover = None;
            } else if let Some(axis) = object.inputs.get(PATH).and_then(|path| path.first())
                && let Some(low) = self.cover_underside(cover.object, axis[0], axis[1])
            {
                set_top(&mut updated, low + cover.extension);
            }
            if updated != *object {
                changed = true;
                Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
            }
        }
        changed
    }

    /// After a copy: each copied column keeps its cover when the cover was copied along with it,
    /// and is linked to the copy. Otherwise it loses the link and keeps its top. `from` and `to`
    /// are the originals and their copies, in the same order.
    pub(crate) fn keep_covers(&mut self, from: &[u64], to: &[u64]) {
        let copies: BTreeMap<u64, u64> = from.iter().copied().zip(to.iter().copied()).collect();
        for &id in to {
            let Some(index) = self.state.objects.iter().position(|o| o.id == id) else {
                continue;
            };
            let Shape::Opo(object) = &self.state.objects[index].shape else {
                continue;
            };
            let Some(cover) = object.cover else {
                continue;
            };
            let mut updated = object.clone();
            updated.cover = copies
                .get(&cover.object)
                .map(|&object| Cover { object, ..cover });
            if updated != *object {
                Arc::make_mut(&mut self.state.objects[index]).shape = Shape::Opo(updated);
            }
        }
    }
}

/// The height where the vertical line through `(x, y)` meets triangle `a b c`, when it meets it
/// inside the triangle. A vertical or degenerate triangle is a miss.
fn height_under(a: Point, b: Point, c: Point, x: f64, y: f64) -> Option<f64> {
    let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    if det.abs() < 1e-12 {
        return None;
    }
    let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / det;
    let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / det;
    let w = 1.0 - u - v;
    const EDGE: f64 = 1e-9;
    if u < -EDGE || v < -EDGE || w < -EDGE {
        return None;
    }
    Some(a[2] * w + b[2] * u + c[2] * v)
}

/// Puts a column's top at `top`, in the model's unit: its last point, when that is above its first.
fn set_top(object: &mut OpoObject, top: f64) {
    let Some(path) = object.inputs.get_mut(PATH) else {
        return;
    };
    let Some(first) = path.first().copied() else {
        return;
    };
    if let Some(last) = path.last_mut().filter(|_| top > first[2]) {
        last[2] = top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copied_column_keeps_its_cover_when_the_cover_is_copied_with_it() {
        let mut doc = Document::default();
        let slab = doc.add_opo(OpoObject::new("IfcSlab"));
        let column = doc.add_opo(
            OpoObject::new("IfcColumn").with_input(PATH, vec![[0.0; 3], [0.0, 0.0, 3000.0]]),
        );
        doc.edit_opo(column, |o| {
            o.cover = Some(Cover {
                object: slab,
                extension: 0.0,
            });
        });
        let copies = doc.copy(&[slab, column], [5000.0, 0.0, 0.0]);
        let copied_column = doc.opo_object(copies[1]).unwrap();
        let cover = copied_column.cover.expect("the copy keeps its cover");
        assert!(copies.contains(&cover.object), "linked to the copied slab");
        assert_ne!(cover.object, slab, "not to the original slab");
        assert_eq!(doc.opo_object(column).unwrap().cover.unwrap().object, slab);
    }

    #[test]
    fn a_column_copied_without_its_cover_loses_the_link() {
        let mut doc = Document::default();
        let slab = doc.add_opo(OpoObject::new("IfcSlab"));
        let column = doc.add_opo(
            OpoObject::new("IfcColumn").with_input(PATH, vec![[0.0; 3], [0.0, 0.0, 3000.0]]),
        );
        doc.edit_opo(column, |o| {
            o.cover = Some(Cover {
                object: slab,
                extension: 0.0,
            });
        });
        let copies = doc.copy(&[column], [5000.0, 0.0, 0.0]);
        assert_eq!(doc.opo_object(copies[0]).unwrap().cover, None);
    }
}

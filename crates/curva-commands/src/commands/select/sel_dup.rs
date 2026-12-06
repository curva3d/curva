//! `SelDup` and `SelDupAll`: add copies to the selection, as Rhino 8 finds them (#851, measured 5
//! December 2026). Only objects in the model count, not those on layouts, and layers, colours and
//! names do not matter. Curves are copies when their NURBS forms are the same, either way round:
//! a line, the same line as a polyline and the same line reversed are copies, while a closed
//! curve starting at another point, or lines 1e-9 apart, are not. Other shapes must be equal.
//! `SelDup` leaves the first of each set made; `SelDupAll` takes them all.

use super::support::adding;
use crate::Message;
use crate::recipe::{Context, Made, Recipe, StepDef};
use curva_document::Document;
use curva_kernel::{Curve, Point};
use std::collections::HashSet;

/// Whether two numbers of two shapes are the same but for rounding.
fn same_number(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-13 * (1.0 + a.abs().max(b.abs()))
}

/// A curve as copies are compared: its NURBS form, knots running from 0 to 1 and a weight for each
/// point; a point is one point of degree 0.
#[derive(Clone, Debug)]
struct Form {
    degree: usize,
    knots: Vec<f64>,
    points: Vec<Point>,
    weights: Vec<f64>,
}

impl Form {
    fn of(curve: &Curve) -> Option<Self> {
        if let Curve::Point { at } = curve {
            return Some(Self {
                degree: 0,
                knots: Vec::new(),
                points: vec![*at],
                weights: vec![1.0],
            });
        }
        let Ok(Curve::Nurbs {
            degree,
            knots,
            points,
            weights,
        }) = curve.to_nurbs()
        else {
            return None;
        };
        let (first, last) = (*knots.first()?, *knots.last()?);
        let span = last - first;
        if span.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return None;
        }
        let weights = if weights.is_empty() {
            vec![1.0; points.len()]
        } else {
            weights
        };
        Some(Self {
            degree,
            knots: knots.iter().map(|k| (k - first) / span).collect(),
            points,
            weights,
        })
    }

    /// The same curve running the other way.
    fn reversed(&self) -> Self {
        Self {
            degree: self.degree,
            knots: self.knots.iter().rev().map(|k| 1.0 - k).collect(),
            points: self.points.iter().rev().copied().collect(),
            weights: self.weights.iter().rev().copied().collect(),
        }
    }

    fn equals(&self, other: &Self) -> bool {
        let numbers = |a: &[f64], b: &[f64]| {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_number(*x, *y))
        };
        self.degree == other.degree
            && numbers(&self.knots, &other.knots)
            && numbers(&self.weights, &other.weights)
            && numbers(self.points.as_flattened(), other.points.as_flattened())
    }

    /// Whether `other` is the same curve, either way round.
    fn same(&self, other: &Self) -> bool {
        self.equals(other) || self.equals(&other.reversed())
    }
}

/// The places in the model of pairs of copies, the earlier first.
fn copies(doc: &Document) -> Vec<(usize, usize)> {
    let open: HashSet<u64> = doc.selectable().into_iter().collect();
    let objects = &doc.state().objects;
    // Curves are sorted by the sum of their points' coordinates, the same either way round, so
    // each is compared only with those whose sum is near its own.
    let mut curves: Vec<(f64, f64, usize, Form)> = Vec::new();
    let mut others = Vec::new();
    for (place, object) in objects.iter().enumerate() {
        if !open.contains(&object.id) || object.space.is_some() {
            continue;
        }
        match object.curve().and_then(Form::of) {
            Some(form) => {
                let numbers = form.points.as_flattened();
                let sum: f64 = numbers.iter().sum();
                #[allow(clippy::cast_precision_loss)]
                let slack =
                    4e-13 * (numbers.len() as f64 + numbers.iter().map(|v| v.abs()).sum::<f64>());
                curves.push((sum, slack, place, form));
            }
            None => others.push(place),
        }
    }
    curves.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut pairs = Vec::new();
    for (k, (sum, slack, place, form)) in curves.iter().enumerate() {
        for (other_sum, _, other_place, other_form) in &curves[k + 1..] {
            if other_sum - sum > *slack {
                break;
            }
            if form.same(other_form) {
                pairs.push(((*place).min(*other_place), (*place).max(*other_place)));
            }
        }
    }
    for (k, &a) in others.iter().enumerate() {
        for &b in &others[k + 1..] {
            if objects[a].shape == objects[b].shape {
                pairs.push((a, b));
            }
        }
    }
    pairs
}

/// `SelDup` (`ALL` false) or `SelDupAll`.
#[derive(Default)]
pub struct SelDupOf<const ALL: bool>;

impl<const ALL: bool> Recipe for SelDupOf<ALL> {
    const NAME: &'static str = if ALL { "SelDupAll" } else { "SelDup" };

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        Vec::new()
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut places: Vec<usize> = copies(cx.doc)
            .into_iter()
            .flat_map(|(first, later)| if ALL { vec![first, later] } else { vec![later] })
            .collect();
        places.sort_unstable();
        places.dedup();
        let objects = &cx.doc.state().objects;
        Ok(adding(
            cx.doc,
            places.into_iter().map(|place| objects[place].id),
        ))
    }
}

/// `SelDup`: the copies, leaving the first of each set.
pub type SelDup = SelDupOf<false>;
/// `SelDupAll`: every copy, the first of each set too.
pub type SelDupAll = SelDupOf<true>;

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::{Document, Shape};
    use curva_kernel::{Body, Curve};

    fn line(doc: &mut Document, from: [f64; 3], to: [f64; 3]) -> u64 {
        doc.add(Curve::line(from, to).unwrap())
    }

    #[test]
    fn only_the_later_copy_is_selected() {
        let mut doc = Document::default();
        let line = Curve::line([0.0; 3], [1.0, 0.0, 0.0]).unwrap();
        doc.add(line.clone());
        let copy = doc.add(line);
        doc.add(Curve::line([0.0; 3], [0.0, 1.0, 0.0]).unwrap());
        run(&mut doc, &["seldup"]);
        assert_eq!(doc.selection(), [copy]);
    }

    /// The copies Rhino 8 found, and those it did not (5 December 2026): `(first, copies, not)`.
    fn rhino_scene(doc: &mut Document) -> (Vec<u64>, Vec<u64>, Vec<u64>) {
        let red = doc.add_layer("Red".to_owned());
        let a = line(doc, [0.0, 72.0, 0.0], [3.0, 72.0, 0.0]);
        let same = line(doc, [0.0, 72.0, 0.0], [3.0, 72.0, 0.0]);
        let reversed = line(doc, [3.0, 72.0, 0.0], [0.0, 72.0, 0.0]);
        let on_red = line(doc, [0.0, 72.0, 0.0], [3.0, 72.0, 0.0]);
        doc.move_to_layer(&[on_red], red);
        let coloured = line(doc, [0.0, 72.0, 0.0], [3.0, 72.0, 0.0]);
        doc.set_colour(&[coloured], Some([1.0, 0.0, 0.0]));
        let as_polyline =
            doc.add(Curve::polyline(vec![[0.0, 72.0, 0.0], [3.0, 72.0, 0.0]], false).unwrap());
        let near = line(doc, [0.0, 72.0 + 1e-9, 0.0], [3.0, 72.0 + 1e-9, 0.0]);
        let shorter = line(doc, [0.0, 72.0, 0.0], [2.0, 72.0, 0.0]);
        let circle = doc.add(Curve::circle([0.0, 60.0, 0.0], 1.0).unwrap());
        let circle_back = doc.add(
            Curve::circle_on([0.0, 60.0, 0.0], 1.0, [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]).unwrap(),
        );
        let (s, c) = 0.5_f64.sin_cos();
        let circle_turned =
            doc.add(Curve::circle_on([0.0, 60.0, 0.0], 1.0, [c, s, 0.0], [-s, c, 0.0]).unwrap());
        let corners = [
            [5.0, 70.0, 0.0],
            [7.0, 70.0, 0.0],
            [7.0, 72.0, 0.0],
            [5.0, 72.0, 0.0],
        ];
        let square = doc.add(Curve::polyline(corners.to_vec(), true).unwrap());
        let square_elsewhere = doc.add(
            Curve::polyline(vec![corners[1], corners[2], corners[3], corners[0]], true).unwrap(),
        );
        let point = doc.add(Curve::Point {
            at: [10.0, 80.0, 0.0],
        });
        let point_same = doc.add(Curve::Point {
            at: [10.0, 80.0, 0.0],
        });
        let point_near = doc.add(Curve::Point {
            at: [10.0, 80.0, 1e-9],
        });
        let cube = Body::cuboid([0.0, 80.0, 0.0], [2.0, 2.0, 2.0]).unwrap();
        let box_a = doc.add_shape(Shape::Body(cube.clone()));
        let box_b = doc.add_shape(Shape::Body(cube));
        (
            vec![a, circle, point, box_a],
            vec![
                same,
                reversed,
                on_red,
                coloured,
                as_polyline,
                circle_back,
                point_same,
                box_b,
            ],
            vec![
                near,
                shorter,
                circle_turned,
                square,
                square_elsewhere,
                point_near,
            ],
        )
    }

    #[test]
    fn copies_are_found_as_rhino_found_them() {
        let mut doc = Document::default();
        let (first, copies, not) = rhino_scene(&mut doc);
        let other = line(&mut doc, [0.0, 90.0, 0.0], [1.0, 90.0, 0.0]);
        doc.select(&[other]);
        run(&mut doc, &["SelDup"]);
        let picked = doc.selection();
        // They add to the selection, as Rhino's kept a point selected.
        assert!(picked.contains(&other), "{picked:?}");
        for id in &copies {
            assert!(picked.contains(id), "copy {id} missed: {picked:?}");
        }
        for id in first.iter().chain(&not) {
            assert!(!picked.contains(id), "{id} taken: {picked:?}");
        }
        assert_eq!(picked.len(), copies.len() + 1);
    }

    #[test]
    fn sel_dup_all_takes_the_first_of_each_set_too() {
        let mut doc = Document::default();
        let (first, copies, not) = rhino_scene(&mut doc);
        doc.select(&[]);
        run(&mut doc, &["SelDupAll"]);
        let picked = doc.selection();
        for id in first.iter().chain(&copies) {
            assert!(picked.contains(id), "{id} missed: {picked:?}");
        }
        for id in &not {
            assert!(!picked.contains(id), "{id} taken: {picked:?}");
        }
        assert_eq!(picked.len(), first.len() + copies.len());
    }
}

//! The sizes of a primitive solid (a box, a cylinder, a sphere), read from the numbers it was made
//! from. Each size is a line, its value in millimetres, and the dimension a typed value changes.
//! Everything here is pure: no document, so a millimetre model and a metre model give the same
//! rows in their own units, and only `millimetres` differs between them.

use curva_kernel::Point;

/// A primitive solid, described by the numbers it was made from, in the model's units.
#[derive(Clone, Debug, PartialEq)]
pub enum Primitive {
    /// A box from its base corner along the three unit directions of `frame`, with a length
    /// along each.
    Box {
        /// The base corner.
        corner: Point,
        /// The three unit directions the sides run along.
        frame: [Point; 3],
        /// The length of each side, along the matching direction of `frame`.
        sides: [f64; 3],
    },
    /// A cylinder standing on the centre of its base. `x` is a unit direction across the base and
    /// `axis` the unit direction it rises along.
    Cylinder {
        /// The centre of the base.
        centre: Point,
        /// A unit direction across the base.
        x: Point,
        /// The unit direction the cylinder rises along.
        axis: Point,
        /// The radius of the base.
        radius: f64,
        /// The height along `axis`.
        height: f64,
    },
    /// A sphere: its centre, a unit direction `x` through it, and its radius.
    Sphere {
        /// The centre.
        centre: Point,
        /// A unit direction through the centre.
        x: Point,
        /// The radius.
        radius: f64,
    },
}

/// The dimension a size sets in its primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    /// One of a box's three sides, counted from 0.
    Side(usize),
    /// A cylinder's or a sphere's diameter: a typed value sets the radius to half of it.
    Diameter,
    /// A cylinder's height.
    Height,
}

/// One size of a primitive: the line it is drawn along, its value in millimetres, and the
/// dimension a typed value sets.
#[derive(Clone, Debug, PartialEq)]
pub struct PrimitiveSize {
    /// The name of the size, as shown beside its line.
    pub name: String,
    /// The start of the line it is drawn along.
    pub from: Point,
    /// The end of that line.
    pub to: Point,
    /// Its value in millimetres.
    pub mm: f64,
    /// The dimension a typed value sets.
    pub dimension: Dimension,
}

fn along(p: Point, d: Point, by: f64) -> Point {
    std::array::from_fn(|k| p[k] + d[k] * by)
}

/// The sizes of `primitive`, in the order they are numbered. `millimetres` is how many
/// millimetres one model unit is (1 for a millimetre model, 1000 for a metre model).
#[must_use]
pub fn sizes(primitive: &Primitive, millimetres: f64) -> Vec<PrimitiveSize> {
    match primitive {
        Primitive::Box {
            corner,
            frame,
            sides,
        } => (0..3)
            .map(|i| PrimitiveSize {
                name: format!("Side {}", i + 1),
                from: *corner,
                to: along(*corner, frame[i], sides[i]),
                mm: sides[i] * millimetres,
                dimension: Dimension::Side(i),
            })
            .collect(),
        Primitive::Cylinder {
            centre,
            x,
            axis,
            radius,
            height,
        } => vec![
            PrimitiveSize {
                name: "Diameter".to_owned(),
                from: along(*centre, *x, -radius),
                to: along(*centre, *x, *radius),
                mm: 2.0 * radius * millimetres,
                dimension: Dimension::Diameter,
            },
            PrimitiveSize {
                name: "Height".to_owned(),
                from: *centre,
                to: along(*centre, *axis, *height),
                mm: height * millimetres,
                dimension: Dimension::Height,
            },
        ],
        Primitive::Sphere { centre, x, radius } => vec![PrimitiveSize {
            name: "Diameter".to_owned(),
            from: along(*centre, *x, -radius),
            to: along(*centre, *x, *radius),
            mm: 2.0 * radius * millimetres,
            dimension: Dimension::Diameter,
        }],
    }
}

/// The primitive with `dimension` set to `value` (in the model's units), its other numbers and its
/// place kept. None when the value is not a positive number, or the primitive has no such
/// dimension.
#[must_use]
pub fn set(primitive: &Primitive, dimension: Dimension, value: f64) -> Option<Primitive> {
    if !value.is_finite() || value <= 0.0 {
        return None;
    }
    match (primitive, dimension) {
        (
            Primitive::Box {
                corner,
                frame,
                sides,
            },
            Dimension::Side(i),
        ) if i < 3 => {
            let mut sides = *sides;
            sides[i] = value;
            Some(Primitive::Box {
                corner: *corner,
                frame: *frame,
                sides,
            })
        }
        (
            Primitive::Cylinder {
                centre,
                x,
                axis,
                height,
                ..
            },
            Dimension::Diameter,
        ) => Some(Primitive::Cylinder {
            centre: *centre,
            x: *x,
            axis: *axis,
            radius: value / 2.0,
            height: *height,
        }),
        (
            Primitive::Cylinder {
                centre,
                x,
                axis,
                radius,
                ..
            },
            Dimension::Height,
        ) => Some(Primitive::Cylinder {
            centre: *centre,
            x: *x,
            axis: *axis,
            radius: *radius,
            height: value,
        }),
        (Primitive::Sphere { centre, x, .. }, Dimension::Diameter) => Some(Primitive::Sphere {
            centre: *centre,
            x: *x,
            radius: value / 2.0,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: Point = [1.0, 0.0, 0.0];
    const Y: Point = [0.0, 1.0, 0.0];
    const Z: Point = [0.0, 0.0, 1.0];

    fn near(a: Point, b: Point) -> bool {
        (0..3).all(|k| (a[k] - b[k]).abs() < 1e-6)
    }

    fn a_box() -> Primitive {
        Primitive::Box {
            corner: [0.0; 3],
            frame: [X, Y, Z],
            sides: [2.0, 1.0, 0.5],
        }
    }

    #[test]
    fn a_metre_box_reads_its_sides_in_millimetres() {
        let rows = sizes(&a_box(), 1000.0);
        let mm: Vec<f64> = rows.iter().map(|r| r.mm).collect();
        assert_eq!(mm, vec![2000.0, 1000.0, 500.0]);
        assert_eq!(rows[0].name, "Side 1");
        assert!(near(rows[0].to, [2.0, 0.0, 0.0]));
    }

    #[test]
    fn a_typed_box_side_changes_only_that_side_and_keeps_the_corner() {
        let changed = set(&a_box(), Dimension::Side(0), 3.0).unwrap();
        assert_eq!(
            changed,
            Primitive::Box {
                corner: [0.0; 3],
                frame: [X, Y, Z],
                sides: [3.0, 1.0, 0.5],
            }
        );
        assert!((sizes(&changed, 1000.0)[0].mm - 3000.0).abs() < 1e-6);
    }

    #[test]
    fn a_millimetre_cylinder_diameter_sets_its_radius_and_keeps_its_centre() {
        let cylinder = Primitive::Cylinder {
            centre: [1000.0, 0.0, 0.0],
            x: X,
            axis: Z,
            radius: 1500.0,
            height: 3000.0,
        };
        let rows = sizes(&cylinder, 1.0);
        assert!((rows[0].mm - 3000.0).abs() < 1e-6);
        assert!(near(rows[0].from, [-500.0, 0.0, 0.0]));
        assert!(near(rows[1].to, [1000.0, 0.0, 3000.0]));
        let wider = set(&cylinder, Dimension::Diameter, 4000.0).unwrap();
        let after = sizes(&wider, 1.0);
        assert!(near(after[0].from, [-1000.0, 0.0, 0.0]));
        assert!(near(after[0].to, [3000.0, 0.0, 0.0]));
        let taller = set(&wider, Dimension::Height, 2500.0).unwrap();
        assert!((sizes(&taller, 1.0)[1].mm - 2500.0).abs() < 1e-6);
    }

    #[test]
    fn a_metre_sphere_diameter_is_read_and_typed_in_metres() {
        let sphere = Primitive::Sphere {
            centre: [0.0; 3],
            x: X,
            radius: 0.5,
        };
        let rows = sizes(&sphere, 1000.0);
        assert!((rows[0].mm - 1000.0).abs() < 1e-6);
        let bigger = set(&sphere, Dimension::Diameter, 2.0).unwrap();
        assert!((sizes(&bigger, 1000.0)[0].mm - 2000.0).abs() < 1e-6);
        assert!(near(sizes(&bigger, 1000.0)[0].to, [1.0, 0.0, 0.0]));
    }

    #[test]
    fn a_dimension_the_primitive_lacks_or_a_value_not_positive_changes_nothing() {
        assert_eq!(set(&a_box(), Dimension::Height, 2.0), None);
        assert_eq!(set(&a_box(), Dimension::Side(0), 0.0), None);
        assert_eq!(set(&a_box(), Dimension::Side(0), f64::NAN), None);
        let sphere = Primitive::Sphere {
            centre: [0.0; 3],
            x: X,
            radius: 1.0,
        };
        assert_eq!(set(&sphere, Dimension::Height, 2.0), None);
    }
}

//! Choosing objects by a boundary drawn on screen, as Rhino 8's SelBoundary does with Precise=No
//! (#851): by the points and lines each object is drawn through, as a window or crossing box
//! chooses ([`Outlines::in_box`]).

use crate::{Camera, Outlines};

use super::{ScreenBox, add_new, apart, box_round, chosen_by_pieces, inside_box, to_segment};

impl Outlines {
    /// The objects chosen by a boundary drawn on screen: `polygon`, its corners in pixels, closed.
    ///
    /// As a window (`window`), it takes objects wholly inside: every point each is drawn
    /// through lies inside, and none of its lines meets the boundary or comes within `margin`
    /// pixels of it. Rhino 8 counts the boundary's own pixels as outside, a margin of 1; 0 is
    /// the exact test. As a crossing boundary, it also takes objects it touches, by their faces
    /// too where the view's `style` draws them so that Rhino 8 counts them
    /// ([`crate::Style::boundary_takes_faces`]). Parts behind the camera are off screen, so they
    /// stop an object counting as wholly inside and cannot be touched.
    #[must_use]
    pub fn in_polygon(
        &self,
        camera: &Camera,
        polygon: &[[f64; 2]],
        window: bool,
        margin: f64,
        size: [f64; 2],
        style: &crate::Style,
    ) -> Vec<u64> {
        let Some(boundary) = Boundary::new(polygon, margin) else {
            return Vec::new();
        };
        let view = camera.projector(size);
        let passes: Vec<(u64, bool)> = self
            .selectable()
            .map(|(id, points)| {
                let projected: Vec<Option<[f64; 2]>> =
                    points.iter().map(|p| view.project(*p)).collect();
                let pass = if window {
                    boundary.holds(&projected)
                } else {
                    boundary.touches(&projected)
                };
                (*id, pass)
            })
            .collect();
        let mut chosen = chosen_by_pieces(&passes, window);
        if !window {
            let reaches = |a, b| boundary.reaches(a, b);
            let takes = |kind| style.boundary_takes_faces(kind);
            add_new(
                &mut chosen,
                self.crossed_faces(camera, size, polygon, &reaches, &takes),
            );
        }
        chosen
    }
}

/// A closed boundary on screen, with the box round it and how far inside a window wants lines.
struct Boundary<'a> {
    corners: &'a [[f64; 2]],
    margin: f64,
    low: [f64; 2],
    high: [f64; 2],
    /// The box round each edge, widened by the margin: a line outside it is clear of the edge.
    reach: Vec<ScreenBox>,
}

impl<'a> Boundary<'a> {
    /// The boundary through `corners`; `None` with fewer than three, which enclose nothing.
    fn new(corners: &'a [[f64; 2]], margin: f64) -> Option<Self> {
        let (low, high) = box_round(corners.iter().copied())?;
        let margin = margin.max(0.0);
        let mut boundary = Self {
            corners,
            margin,
            low,
            high,
            reach: Vec::new(),
        };
        boundary.reach = boundary
            .edges()
            .map(|(c, d)| {
                (
                    [c[0].min(d[0]) - margin, c[1].min(d[1]) - margin],
                    [c[0].max(d[0]) + margin, c[1].max(d[1]) + margin],
                )
            })
            .collect();
        (corners.len() >= 3).then_some(boundary)
    }

    /// Its edges, the last back to the first corner.
    fn edges(&self) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
        let count = self.corners.len();
        (0..count).map(move |i| (self.corners[i], self.corners[(i + 1) % count]))
    }

    /// Whether a piece drawn through `projected` is wholly inside: all on screen, every point
    /// inside, and every line clear of the edges by the margin (in a boundary that bends
    /// inwards, a line between two points inside can still leave it).
    fn holds(&self, projected: &[Option<[f64; 2]>]) -> bool {
        let Some(points) = projected.iter().copied().collect::<Option<Vec<_>>>() else {
            return false;
        };
        let Some(around) = box_round(points.iter().copied()) else {
            return false;
        };
        if !(inside_box(around.0, self.low, self.high) && inside_box(around.1, self.low, self.high))
        {
            return false;
        }
        // Only the edges whose reach meets the box round the piece can come that close to it.
        let near: Vec<([f64; 2], [f64; 2])> = self
            .edges()
            .zip(&self.reach)
            .filter(|(_, reach)| !apart(**reach, around))
            .map(|(edge, _)| edge)
            .collect();
        let clear = |a: [f64; 2], b: [f64; 2]| {
            near.iter()
                .all(|&(c, d)| !meet(a, b, c, d) && gap(a, b, c, d) >= self.margin)
        };
        let lines_clear = match points.as_slice() {
            [p] => clear(*p, *p),
            _ => points.windows(2).all(|pair| clear(pair[0], pair[1])),
        };
        // No line meets the boundary, so the piece lies wholly on one side of it, and every
        // point is inside if one is.
        lines_clear && self.inside(points[0])
    }

    /// Whether a piece drawn through `projected` reaches the boundary: a point object inside or
    /// on it, or a line of it on screen inside or meeting an edge, as a crossing box asks.
    fn touches(&self, projected: &[Option<[f64; 2]>]) -> bool {
        // Far from the boundary, nothing can.
        let near = box_round(projected.iter().flatten().copied())
            .is_some_and(|around| !apart(around, (self.low, self.high)));
        if !near {
            return false;
        }
        if let [Some(p)] = projected {
            return self.reaches(*p, *p);
        }
        projected.windows(2).any(|pair| match pair {
            [Some(a), Some(b)] => self.reaches(*a, *b),
            _ => false,
        })
    }

    /// Whether the line from `a` to `b` on screen reaches the boundary: an end inside, or
    /// meeting an edge.
    fn reaches(&self, a: [f64; 2], b: [f64; 2]) -> bool {
        if self.inside(a) || self.inside(b) {
            return true;
        }
        // Only an edge whose box meets the line's can meet the line.
        let around = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        );
        self.edges()
            .zip(&self.reach)
            .any(|((c, d), reach)| !apart(*reach, around) && meet(a, b, c, d))
    }

    /// Whether `p` is inside, by whether a line from it to the right crosses the edges an odd
    /// number of times.
    fn inside(&self, p: [f64; 2]) -> bool {
        if !inside_box(p, self.low, self.high) {
            return false;
        }
        let mut inside = false;
        for (a, b) in self.edges() {
            if (a[1] > p[1]) != (b[1] > p[1]) {
                let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                if p[0] < x {
                    inside = !inside;
                }
            }
        }
        inside
    }
}

/// Whether the segments `a`–`b` and `c`–`d` meet, touching included.
fn meet(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    // Which side of the line `p`–`q` the point `r` is on: positive left, negative right.
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| {
        (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
    };
    let (ab_c, ab_d, cd_a, cd_b) = (side(a, b, c), side(a, b, d), side(c, d, a), side(c, d, b));
    let one_side = |u: f64, v: f64| (u > 0.0 && v > 0.0) || (u < 0.0 && v < 0.0);
    if one_side(ab_c, ab_d) || one_side(cd_a, cd_b) {
        return false;
    }
    // Not along one line: each straddles or ends on the other's line, so they cross or touch.
    if [ab_c, ab_d, cd_a, cd_b].iter().any(|s| *s != 0.0) {
        return true;
    }
    // Along one line: they meet where they overlap.
    (0..2).all(|axis| {
        a[axis].min(b[axis]) <= c[axis].max(d[axis]) && c[axis].min(d[axis]) <= a[axis].max(b[axis])
    })
}

/// The distance between the segments `a`–`b` and `c`–`d`, which do not meet.
fn gap(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    to_segment(a, c, d)
        .min(to_segment(b, c, d))
        .min(to_segment(c, a, b))
        .min(to_segment(d, a, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pick::{box_on_screen, inside_triangle, touches_box};
    use crate::{StandardView, Style};
    use curva_document::Document;
    use curva_kernel::{Body, Curve};

    const SIZE: [f64; 2] = [800.0, 600.0];

    /// A top view showing 1 unit as 1 pixel, with the origin at the screen's middle, and how to
    /// put a model point on screen.
    fn top() -> Camera {
        let mut camera = StandardView::Top.camera();
        camera.frame([-400.0, -300.0, 0.0], [400.0, 300.0, 0.0]);
        camera
    }

    /// Where model point `x`, `y` shows in `camera`.
    fn at(camera: &Camera, x: f64, y: f64) -> [f64; 2] {
        camera.project([x, y, 0.0], SIZE).unwrap()
    }

    /// A boundary shaped like a C: a square from -100 to 100 with a notch cut into its right
    /// side, from x = 0 to 100 and y = -20 to 20, on screen.
    fn notched(camera: &Camera) -> Vec<[f64; 2]> {
        [
            (-100.0, -100.0),
            (100.0, -100.0),
            (100.0, -20.0),
            (0.0, -20.0),
            (0.0, 20.0),
            (100.0, 20.0),
            (100.0, 100.0),
            (-100.0, 100.0),
        ]
        .iter()
        .map(|&(x, y)| at(camera, x, y))
        .collect()
    }

    #[test]
    fn a_window_boundary_takes_what_lies_wholly_inside_and_a_crossing_one_what_it_touches() {
        let mut doc = Document::default();
        let inside = doc.add(Curve::line([-80.0, -80.0, 0.0], [-80.0, 80.0, 0.0]).unwrap());
        // Both ends inside, but it runs through the notch, outside.
        let through = doc.add(Curve::line([50.0, -50.0, 0.0], [50.0, 50.0, 0.0]).unwrap());
        // Wholly in the notch: outside, touching nothing.
        let notch = doc.add(Curve::line([20.0, 0.0, 0.0], [90.0, 0.0, 0.0]).unwrap());
        let across = doc.add(Curve::line([-150.0, 0.0, 0.0], [-50.0, 0.0, 0.0]).unwrap());
        let far = doc.add(Curve::line([200.0, 200.0, 0.0], [250.0, 250.0, 0.0]).unwrap());
        let point = doc.add(Curve::Point {
            at: [-50.0, 50.0, 0.0],
        });
        // A circle round the whole boundary encloses it but touches nothing.
        let round = doc.add(Curve::circle([0.0, 0.0, 0.0], 250.0).unwrap());
        let outlines = Outlines::of(doc.state());
        let camera = top();
        let boundary = notched(&camera);
        let sorted = |mut ids: Vec<u64>| {
            ids.sort_unstable();
            ids
        };
        assert_eq!(
            sorted(outlines.in_polygon(&camera, &boundary, true, 0.0, SIZE, &Style::wireframe())),
            sorted(vec![inside, point])
        );
        assert_eq!(
            sorted(outlines.in_polygon(&camera, &boundary, false, 0.0, SIZE, &Style::wireframe())),
            sorted(vec![inside, through, across, point])
        );
        for id in [notch, far, round] {
            assert!(
                !outlines
                    .in_polygon(&camera, &boundary, false, 0.0, SIZE, &Style::wireframe())
                    .contains(&id)
            );
        }
    }

    #[test]
    fn a_window_boundary_leaves_out_lines_within_its_margin() {
        let camera = top();
        let boundary = notched(&camera);
        let pixel = 100.0 / (at(&camera, 0.0, 0.0)[1] - at(&camera, 0.0, 100.0)[1]).abs();
        let mut doc = Document::default();
        // Ends a tenth of a pixel inside the boundary's top edge, as Rhino 8 was measured with,
        // and three pixels inside.
        let close =
            doc.add(Curve::line([-50.0, 0.0, 0.0], [-50.0, 100.0 - 0.1 * pixel, 0.0]).unwrap());
        let clear =
            doc.add(Curve::line([-60.0, 0.0, 0.0], [-60.0, 100.0 - 3.0 * pixel, 0.0]).unwrap());
        let outlines = Outlines::of(doc.state());
        let mut exact =
            outlines.in_polygon(&camera, &boundary, true, 0.0, SIZE, &Style::wireframe());
        exact.sort_unstable();
        assert_eq!(exact, [close, clear]);
        assert_eq!(
            outlines.in_polygon(&camera, &boundary, true, 1.0, SIZE, &Style::wireframe()),
            [clear]
        );
        // Lying on the boundary is outside even for the exact test.
        let mut doc = Document::default();
        let on = doc.add(Curve::line([-50.0, 0.0, 0.0], [-50.0, 100.0, 0.0]).unwrap());
        let outlines = Outlines::of(doc.state());
        assert!(
            outlines
                .in_polygon(&camera, &boundary, true, 0.0, SIZE, &Style::wireframe())
                .is_empty()
        );
        assert_eq!(
            outlines.in_polygon(&camera, &boundary, false, 0.0, SIZE, &Style::wireframe()),
            [on]
        );
    }

    #[test]
    fn a_solid_counts_by_all_its_edges_for_a_window_and_any_for_crossing() {
        let mut doc = Document::default();
        let half_out = doc.add_body(Body::cuboid([-50.0, 80.0, 0.0], [20.0, 40.0, 10.0]).unwrap());
        let within = doc.add_body(Body::cuboid([-50.0, -50.0, 0.0], [20.0, 20.0, 10.0]).unwrap());
        let outlines = Outlines::of(doc.state());
        let camera = top();
        let boundary = notched(&camera);
        assert_eq!(
            outlines.in_polygon(&camera, &boundary, true, 1.0, SIZE, &Style::wireframe()),
            [within]
        );
        let mut crossing =
            outlines.in_polygon(&camera, &boundary, false, 1.0, SIZE, &Style::wireframe());
        crossing.sort_unstable();
        let mut both = vec![half_out, within];
        both.sort_unstable();
        assert_eq!(crossing, both);
    }

    /// Rhino 8, measured by the features stream: a region inside one face of a box and of a
    /// one-quad mesh, touching none of their lines, takes them by their faces as Rhino's
    /// SelBoundary and crossing box do in each style, and never as a window.
    #[test]
    fn a_crossing_region_takes_faces_as_rhino_does_in_each_style() {
        let mut doc = Document::default();
        let block = doc.add_body(Body::cuboid([-90.0, -90.0, 0.0], [80.0, 180.0, 10.0]).unwrap());
        let quad = curva_mesh::Mesh::new(
            vec![
                [10.0, -90.0, 0.0],
                [90.0, -90.0, 0.0],
                [90.0, 90.0, 0.0],
                [10.0, 90.0, 0.0],
            ],
            &[[0, 1, 2, 3]],
        )
        .unwrap();
        let mesh = doc.add_shape(curva_document::Shape::Mesh(quad));
        let outlines = Outlines::of(doc.state());
        let camera = top();
        let square = |x: f64| -> Vec<[f64; 2]> {
            [(-5.0, -5.0), (5.0, -5.0), (5.0, 5.0), (-5.0, 5.0)]
                .iter()
                .map(|&(dx, dy)| at(&camera, x + dx, dy))
                .collect()
        };
        // In the box's face and in the mesh's.
        let (on_block, on_mesh) = (square(-50.0), square(50.0));
        // What a crossing boundary and a crossing box take in each, as Rhino 8 was measured.
        let styles = [
            (
                "Wireframe",
                Style::wireframe(),
                [false, false],
                [false, false],
            ),
            ("Shaded", Style::shaded(), [true, true], [true, true]),
            ("Ghosted", Style::ghosted(), [true, true], [true, false]),
            (
                "Technical",
                Style::technical(),
                [false, false],
                [true, false],
            ),
        ];
        for (name, style, boundary, boxed) in styles {
            for ((region, id), (by_boundary, by_box)) in [(&on_block, block), (&on_mesh, mesh)]
                .into_iter()
                .zip(boundary.into_iter().zip(boxed))
            {
                let crossing = outlines.in_polygon(&camera, region, false, 1.0, SIZE, &style);
                assert_eq!(crossing == [id], by_boundary, "{name}: {crossing:?}");
                assert!(
                    outlines
                        .in_polygon(&camera, region, true, 1.0, SIZE, &style)
                        .is_empty()
                );
                let (low, high) = (region[3], region[1]);
                let crossing = outlines.in_box(&camera, high, low, SIZE, &style);
                assert_eq!(crossing == [id], by_box, "{name}: {crossing:?}");
                assert!(outlines.in_box(&camera, low, high, SIZE, &style).is_empty());
                if !by_boundary {
                    assert!(
                        outlines
                            .in_polygon(&camera, region, false, 1.0, SIZE, &style)
                            .is_empty()
                    );
                }
            }
        }
    }

    /// A number from 0 to 1 that looks random, the same each run.
    fn shuffled(seed: &mut u64) -> f64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// What a window boundary holds, checked only against the edges near each piece and by one
    /// point, is what checking every point and every line against every edge held, over random
    /// pieces in and round a boundary bent like a C, some partly off screen, for three margins.
    #[test]
    fn holding_by_near_edges_and_one_point_holds_as_checking_everything() {
        let camera = top();
        let corners = notched(&camera);
        let mut seed = 11_u64;
        for margin in [0.0, 1.0, 6.0] {
            let boundary = Boundary::new(&corners, margin).unwrap();
            let clear = |a: [f64; 2], b: [f64; 2]| {
                boundary
                    .edges()
                    .all(|(c, d)| !meet(a, b, c, d) && gap(a, b, c, d) >= margin)
            };
            // Pieces start in and a little round the box round the boundary, and spread over
            // up to a third of its width.
            let (low, high) = (boundary.low, boundary.high);
            let width = high[0] - low[0];
            let mut held = 0;
            for _ in 0..4000 {
                let count = 1 + (shuffled(&mut seed) * 5.0) as usize;
                let start = [
                    low[0] - 10.0 + shuffled(&mut seed) * (width + 20.0),
                    low[1] - 10.0 + shuffled(&mut seed) * (high[1] - low[1] + 20.0),
                ];
                let spread = 2.0 + shuffled(&mut seed) * width / 3.0;
                let piece: Vec<Option<[f64; 2]>> = (0..count)
                    .map(|_| {
                        (shuffled(&mut seed) > 0.02).then(|| {
                            [
                                start[0] + (shuffled(&mut seed) - 0.5) * spread,
                                start[1] + (shuffled(&mut seed) - 0.5) * spread,
                            ]
                        })
                    })
                    .collect();
                let everything = piece
                    .iter()
                    .copied()
                    .collect::<Option<Vec<_>>>()
                    .is_some_and(|points| {
                        points.iter().all(|p| boundary.inside(*p))
                            && match points.as_slice() {
                                [p] => clear(*p, *p),
                                _ => points.windows(2).all(|pair| clear(pair[0], pair[1])),
                            }
                    });
                assert_eq!(
                    boundary.holds(&piece),
                    everything,
                    "{piece:?}, margin {margin}"
                );
                held += usize::from(everything);
            }
            assert!((200..3800).contains(&held), "{held}");
        }
    }

    /// Whether a line reaches a boundary, meeting only the edges whose boxes meet the line's, is
    /// what meeting every edge said, over random lines in and round a boundary bent like a C.
    #[test]
    fn reaching_by_near_edges_reaches_as_meeting_every_edge() {
        let camera = top();
        let corners = notched(&camera);
        let boundary = Boundary::new(&corners, 1.0).unwrap();
        let mut seed = 3_u64;
        let mut reached = 0;
        for _ in 0..20_000 {
            let a = [
                260.0 + shuffled(&mut seed) * 280.0,
                160.0 + shuffled(&mut seed) * 280.0,
            ];
            let b = [
                a[0] + (shuffled(&mut seed) - 0.5) * 80.0,
                a[1] + (shuffled(&mut seed) - 0.5) * 80.0,
            ];
            let every = boundary.inside(a)
                || boundary.inside(b)
                || boundary.edges().any(|(c, d)| meet(a, b, c, d));
            assert_eq!(boundary.reaches(a, b), every, "{a:?} to {b:?}");
            reached += usize::from(every);
        }
        assert!((2000..18_000).contains(&reached), "{reached}");
    }

    /// Passing over bodies and triangles whose boxes show wholly beside a crossing box takes
    /// the faces testing every triangle took, in a view in perspective from among the bodies,
    /// some of them partly behind the camera, for boxes all over the view.
    #[test]
    fn faces_passed_over_by_their_boxes_are_those_no_crossing_box_reaches() {
        let mut doc = Document::default();
        let post = Body::cuboid([0.0; 3], [4.0, 4.0, 30.0]).unwrap();
        for i in 0..48 {
            let (x, y) = (
                f64::from(i % 8) * 20.0 - 70.0,
                f64::from(i / 8) * 20.0 - 50.0,
            );
            if i % 3 == 0 {
                doc.add_body(Body::sphere([x, y, 5.0], 6.0).unwrap());
            } else {
                doc.add_body(post.translated([x, y, 0.0]));
            }
        }
        let outlines = Outlines::of(doc.state());
        let mut camera = StandardView::Perspective.camera();
        camera.target = [0.0, 0.0, 10.0];
        camera.distance = 25.0;
        let every_triangle = |low: [f64; 2], high: [f64; 2]| -> Vec<u64> {
            let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
            let reaches = |a, b| touches_box(a, b, low, high);
            outlines
                .faces
                .iter()
                .filter(|faces| {
                    faces.mesh.triangles.iter().any(|triangle| {
                        let on_screen: Vec<[f64; 2]> = triangle
                            .iter()
                            .filter_map(|&c| faces.corner(c))
                            .filter_map(|p| camera.project(p, SIZE))
                            .collect();
                        let &[a, b, c] = on_screen.as_slice() else {
                            return false;
                        };
                        reaches(a, b)
                            || reaches(b, c)
                            || reaches(c, a)
                            || corners.iter().any(|q| inside_triangle(*q, a, b, c))
                    })
                })
                .map(|faces| faces.id)
                .collect()
        };
        let mut seed = 5_u64;
        let mut some = 0;
        for _ in 0..300 {
            let a = [shuffled(&mut seed) * 800.0, shuffled(&mut seed) * 600.0];
            let side = 2.0 + shuffled(&mut seed) * 200.0;
            let (low, high) = (a, [a[0] + side, a[1] + side * 0.6]);
            let corners = [low, [high[0], low[1]], high, [low[0], high[1]]];
            let reaches = |p, q| touches_box(p, q, low, high);
            let found = outlines.crossed_faces(&camera, SIZE, &corners, &reaches, &|_| true);
            let expected = every_triangle(low, high);
            assert_eq!(found, expected, "{low:?} to {high:?}");
            some += usize::from(!found.is_empty() && found.len() < outlines.faces.len());
        }
        assert!(some > 50, "{some}");
        // Some bodies stand partly behind the camera, so their boxes cannot be passed over.
        let view = camera.projector(SIZE);
        assert!(
            outlines
                .faces
                .iter()
                .any(|faces| box_on_screen(&view, faces.around).is_none())
        );
    }

    #[test]
    fn fewer_than_three_corners_take_nothing() {
        let mut doc = Document::default();
        doc.add(Curve::line([-50.0, 0.0, 0.0], [50.0, 0.0, 0.0]).unwrap());
        let outlines = Outlines::of(doc.state());
        let camera = top();
        let line = [at(&camera, 0.0, -100.0), at(&camera, 0.0, 100.0)];
        assert!(
            outlines
                .in_polygon(&camera, &line, false, 0.0, SIZE, &Style::wireframe())
                .is_empty()
        );
    }

    /// Boxes and boundaries choose, in one pass over the pieces, the objects the search over all
    /// pieces for each piece chose before, in the same order.
    #[test]
    fn choosing_in_one_pass_chooses_as_searching_every_piece() {
        fn searched(passes: &[(u64, bool)], window: bool) -> Vec<u64> {
            let mut chosen: Vec<u64> = Vec::new();
            for (id, _) in passes {
                if chosen.contains(id) {
                    continue;
                }
                let mut pieces = passes.iter().filter(|(other, _)| other == id);
                let taken = if window {
                    pieces.all(|(_, pass)| *pass)
                } else {
                    pieces.any(|(_, pass)| *pass)
                };
                if taken {
                    chosen.push(*id);
                }
            }
            chosen
        }
        let mut seed = 7_u64;
        let mut next = || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            seed >> 33
        };
        let passes: Vec<(u64, bool)> = (0..3000).map(|_| (next() % 400, next() % 4 != 0)).collect();
        for window in [true, false] {
            let chosen = chosen_by_pieces(&passes, window);
            assert!(chosen.len() > 20, "{}", chosen.len());
            assert_eq!(chosen, searched(&passes, window));
        }
    }

    #[test]
    fn segments_meet_where_they_cross_touch_or_overlap() {
        assert!(meet([0.0, 0.0], [2.0, 2.0], [0.0, 2.0], [2.0, 0.0]));
        // Touching end to middle, and end to end.
        assert!(meet([0.0, 0.0], [1.0, 0.0], [1.0, -1.0], [1.0, 1.0]));
        assert!(meet([0.0, 0.0], [1.0, 0.0], [1.0, 0.0], [3.0, 5.0]));
        // Along one line, overlapping and apart.
        assert!(meet([0.0, 0.0], [2.0, 0.0], [1.0, 0.0], [3.0, 0.0]));
        assert!(!meet([0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [3.0, 0.0]));
        // On the other's line but past its end.
        assert!(!meet([0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 1.0]));
        // A point on a segment and off it.
        assert!(meet([1.0, 0.0], [1.0, 0.0], [0.0, 0.0], [2.0, 0.0]));
        assert!(!meet([1.0, 1.0], [1.0, 1.0], [0.0, 0.0], [2.0, 0.0]));
        assert!((gap([0.0, 1.0], [2.0, 1.0], [0.0, 0.0], [2.0, 0.0]) - 1.0).abs() < 1e-12);
    }
}

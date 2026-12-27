use super::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// Points at height 0 from plan pairs, in the order given.
    fn plan(points: &[[f64; 2]]) -> Vec<Point> {
        points.iter().map(|p| [p[0], p[1], 0.0]).collect()
    }

    /// The points turned by `angle_deg` about `origin`, in plan.
    fn turn(points: &[Point], origin: [f64; 2], angle_deg: f64) -> Vec<Point> {
        let (c, s) = (angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
        points
            .iter()
            .map(|p| {
                [
                    origin[0] + p[0] * c - p[1] * s,
                    origin[1] + p[0] * s + p[1] * c,
                    p[2],
                ]
            })
            .collect()
    }

    /// A 10 by 6 metre rectangle turned by `angle_deg` about `origin`, in millimetres.
    fn rectangle_mm(origin: [f64; 2], angle_deg: f64) -> Vec<Point> {
        let rect = plan(&[[0.0, 0.0], [10000.0, 0.0], [10000.0, 6000.0], [0.0, 6000.0]]);
        turn(&rect, origin, angle_deg)
    }

    /// The library sheet's L: 10 by 10 m, arms 4 m wide, in metres.
    fn l_metres() -> Vec<Point> {
        plan(&[
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 4.0],
            [4.0, 4.0],
            [4.0, 10.0],
            [0.0, 10.0],
        ])
    }

    fn number(roof: &Evaluated<'_>, expr: &str) -> f64 {
        roof.value(expr)
            .expect("evaluates")
            .as_f64()
            .expect("number")
    }

    fn volume(solids: &[Body]) -> f64 {
        solids.iter().map(|b| b.volume().expect("a solid")).sum()
    }

    /// The plan extent of the solids: low and high corners.
    fn plan_extent(solids: &[Body]) -> ([f64; 2], [f64; 2]) {
        let bounds: Vec<_> = solids
            .iter()
            .filter_map(|b| curva_document::Shape::Body(b.clone()).bounds())
            .collect();
        let low = std::array::from_fn(|k| bounds.iter().map(|b| b.0[k]).fold(f64::MAX, f64::min));
        let high = std::array::from_fn(|k| bounds.iter().map(|b| b.1[k]).fold(f64::MIN, f64::max));
        (low, high)
    }

    #[test]
    fn a_gable_at_30_degrees_has_its_slopes_ridge_and_rise_from_the_library_sheet() {
        let rect = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let roof = evaluate(&rect, &[], &values("gable", 30.0), 1000.0).expect("builds");
        assert!((number(&roof, "slopes_area") - 69.282).abs() < 1e-3);
        assert!((number(&roof, "ridge_length") - 10.0).abs() < 1e-6);
        assert!((number(&roof, "ridge_rise") - 1.732).abs() < 1e-3);
    }

    #[test]
    fn a_hip_at_30_degrees_has_a_ridge_four_metres_long() {
        let rect = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let roof = evaluate(&rect, &[], &values("hip", 30.0), 1000.0).expect("builds");
        assert!((number(&roof, "ridge_length") - 4.0).abs() < 1e-6);
        assert!((number(&roof, "slopes_area") - 69.282).abs() < 1e-3);
    }

    #[test]
    fn an_l_hip_with_arms_of_4_metres_has_its_six_slopes_and_valley() {
        // The library sheet's L at 30 degrees: slopes together 73.901 m2, valley 2.828 m.
        let roof = evaluate(&l_metres(), &[], &values("hip", 30.0), 1000.0).expect("builds");
        assert!((number(&roof, "slopes_area") - 73.901).abs() < 1e-3);
        assert!((number(&roof, "valley_length") - 2.828).abs() < 1e-3);
    }

    #[test]
    fn an_l_that_is_not_a_hip_is_refused_by_opo() {
        assert!(evaluate(&l_metres(), &[], &values("gable", 30.0), 1000.0).is_err());
    }

    #[test]
    fn a_rectangle_is_one_with_right_angles_and_refused_otherwise() {
        let square = rectangle_mm([0.0, 0.0], 37.0);
        assert!(rectangle(&square).is_some());
        let skewed = plan(&[[0.0, 0.0], [10000.0, 0.0], [11000.0, 6000.0], [0.0, 6000.0]]);
        assert!(rectangle(&skewed).is_none());
        assert!(rectangle(&square[..3]).is_none(), "three corners");
    }

    #[test]
    fn a_roof_at_an_odd_angle_is_where_its_rectangle_was_drawn() {
        // A 10 by 6 m rectangle turned by 37 degrees about (2, 3) m: its roof's plan extent is the
        // rectangle's own corners, not the axis-aligned box around them.
        let corners = rectangle_mm([2000.0, 3000.0], 37.0);
        let solids = solids(&corners, &[], &values("gable", 30.0), 1.0).expect("builds");
        let (low, high) = plan_extent(&solids);
        let xs: Vec<f64> = corners.iter().map(|p| p[0]).collect();
        let ys: Vec<f64> = corners.iter().map(|p| p[1]).collect();
        let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        assert!((low[0] - min(&xs)).abs() < 1e-3, "{low:?} {xs:?}");
        assert!((low[1] - min(&ys)).abs() < 1e-3, "{low:?} {ys:?}");
        assert!((high[0] - max(&xs)).abs() < 1e-3, "{high:?} {xs:?}");
        assert!((high[1] - max(&ys)).abs() < 1e-3, "{high:?} {ys:?}");
    }

    #[test]
    fn a_roof_at_an_odd_angle_has_the_volume_of_the_same_roof_on_the_axes() {
        let axis = solids(
            &rectangle_mm([0.0, 0.0], 0.0),
            &[],
            &values("gable", 30.0),
            1.0,
        )
        .expect("builds");
        let turned = solids(
            &rectangle_mm([2000.0, 3000.0], 37.0),
            &[],
            &values("gable", 30.0),
            1.0,
        )
        .expect("builds");
        let (a, b) = (volume(&axis), volume(&turned));
        assert!((a - b).abs() / a < 1e-6, "{a} {b}");
    }

    #[test]
    fn an_l_at_an_odd_angle_is_where_it_was_drawn() {
        let corners = turn(
            &plan(&[
                [0.0, 0.0],
                [10000.0, 0.0],
                [10000.0, 4000.0],
                [4000.0, 4000.0],
                [4000.0, 10000.0],
                [0.0, 10000.0],
            ]),
            [2000.0, 3000.0],
            37.0,
        );
        let solids = solids(&corners, &[], &values("hip", 30.0), 1.0).expect("builds");
        let (low, high) = plan_extent(&solids);
        let xs: Vec<f64> = corners.iter().map(|p| p[0]).collect();
        let ys: Vec<f64> = corners.iter().map(|p| p[1]).collect();
        let min = |v: &[f64]| v.iter().copied().fold(f64::MAX, f64::min);
        let max = |v: &[f64]| v.iter().copied().fold(f64::MIN, f64::max);
        assert!((low[0] - min(&xs)).abs() < 1e-3 && (high[0] - max(&xs)).abs() < 1e-3);
        assert!((low[1] - min(&ys)).abs() < 1e-3 && (high[1] - max(&ys)).abs() < 1e-3);
    }

    #[test]
    fn a_hole_takes_its_area_out_of_every_layer() {
        // A 10 by 6 m rectangle with a 2 by 2 m hole: the net area is 56 m2 of the 60, so the
        // roof's volume is 56/60 of the same roof without the hole.
        let outline = rectangle_mm([0.0, 0.0], 0.0);
        let hole = plan(&[
            [4000.0, 2000.0],
            [6000.0, 2000.0],
            [6000.0, 4000.0],
            [4000.0, 4000.0],
        ]);
        let plain = solids(&outline, &[], &values("gable", 30.0), 1.0).expect("builds");
        let holed = solids(&outline, &[hole], &values("gable", 30.0), 1.0).expect("builds");
        let (a, b) = (volume(&plain), volume(&holed));
        assert!((b / a - 56.0 / 60.0).abs() < 1e-6, "{a} {b}");
    }

    #[test]
    fn a_roof_object_in_a_document_is_built() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let id = doc.add_opo(
            OpoObject::new(ROOF_TYPE).with_input(BOUNDARY, rectangle_mm([0.0, 0.0], 37.0)),
        );
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }

    #[test]
    fn a_roof_object_in_a_document_is_built_with_its_holes() {
        let mut doc = Document::default();
        doc.set_opo_builder(Some(crate::builder::rebuild));
        let hole = plan(&[
            [4000.0, 2000.0],
            [6000.0, 2000.0],
            [6000.0, 4000.0],
            [4000.0, 4000.0],
        ]);
        let id = doc.add_opo(
            OpoObject::new(ROOF_TYPE)
                .with_input(BOUNDARY, rectangle_mm([0.0, 0.0], 0.0))
                .with_input(&slabs::hole(0), hole),
        );
        doc.refresh_history();
        assert!(doc.opo_object(id).and_then(|o| o.built).is_some());
    }

    #[test]
    fn a_shed_at_10_degrees_has_the_slope_the_sheet_gives() {
        // 60 m2 of boundary over cos 10 degrees: the sheet's 60.926 m2.
        let rect = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let roof = evaluate(&rect, &[], &values("shed", 10.0), 1000.0).expect("builds");
        assert!((number(&roof, "slopes_area") - 60.926).abs() < 1e-3);
    }

    #[test]
    fn a_rectangle_turned_a_quarter_turn_gives_the_same_slope_area() {
        let axis = plan(&[[0.0, 0.0], [10.0, 0.0], [10.0, 6.0], [0.0, 6.0]]);
        let quarter = plan(&[[0.0, 0.0], [0.0, 10.0], [-6.0, 10.0], [-6.0, 0.0]]);
        let a = evaluate(&axis, &[], &values("gable", 30.0), 1000.0).expect("builds");
        let b = evaluate(&quarter, &[], &values("gable", 30.0), 1000.0).expect("builds");
        assert!((number(&a, "slopes_area") - number(&b, "slopes_area")).abs() < 1e-6);
    }

    /// The lowest point of the solids, in millimetres (the test unit).
    fn lowest(solids: &[Body]) -> f64 {
        solids
            .iter()
            .flat_map(|body| body.mesh().expect("meshes").positions)
            .map(|p| p[2])
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_roof_on_an_upper_level_is_lifted_once_by_its_elevation_offset() {
        let outline: Vec<Point> = rectangle_mm([0.0, 0.0], 0.0)
            .iter()
            .map(|p| [p[0], p[1], 3000.0])
            .collect();
        let plain = solids(&outline, &[], &values("gable", 30.0), 1.0).expect("builds");
        let mut offset = values("gable", 30.0);
        offset.insert("elevation_offset".to_owned(), json!(0.5));
        let lifted = solids(&outline, &[], &offset, 1.0).expect("builds");
        let rise = lowest(&lifted) - lowest(&plain);
        assert!((rise - 500.0).abs() < 1.0, "lifted by {rise} mm, not 500");
    }
}

#[cfg(test)]
mod edge_slope_tests {
    use super::{set_edge_slope, values};
    use serde_json::json;

    #[test]
    fn an_edge_slope_makes_a_slope_for_each_edge_and_keeps_the_others() {
        let mut v = values("hip", 30.0);
        set_edge_slope(&mut v, 1, 45.0);
        set_edge_slope(&mut v, 3, 90.0);
        set_edge_slope(&mut v, 1, 40.0);
        assert_eq!(v["form"], "by_edge");
        assert_eq!(v["slope"], 30.0, "the roof's own slope stays");
        assert_eq!(v["edge_slopes"], json!([[3, 90.0], [1, 40.0]]));
    }
}

#[cfg(test)]
mod edge_rule_tests {
    use super::{edge_slope, gable_ends, values};
    use crate::roofs::{DEFAULT_SLOPE, dot, plan_lines, ridge_edges, solids, sub};
    use curva_kernel::Point;
    use serde_json::json;

    const RECT: [[f64; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 6.0, 0.0],
        [0.0, 6.0, 0.0],
    ];

    /// Points at height 0 from plan pairs, in the order given.
    fn plan(points: &[[f64; 2]]) -> Vec<Point> {
        points.iter().map(|p| [p[0], p[1], 0.0]).collect()
    }

    fn highest(solids: &[curva_kernel::Body]) -> f64 {
        solids
            .iter()
            .flat_map(|body| body.mesh().expect("meshes").positions)
            .map(|p| p[2])
            .fold(f64::NEG_INFINITY, f64::max)
    }

    #[test]
    fn a_hip_roof_on_10_by_6_m_rises_to_a_ridge_about_1_92_m_above_its_eaves() {
        // Millimetres, as the roof is drawn: a 10 m by 6 m box at the default slope of 32.66
        // degrees. Its half width of 3 m at that slope gives a ridge 1.93 m above the eaves.
        let rect = plan(&[[0.0, 0.0], [10000.0, 0.0], [10000.0, 6000.0], [0.0, 6000.0]]);
        let rect: Vec<Point> = rect.iter().map(|p| [p[0], p[1], 0.0]).collect();
        let solids = solids(&rect, &[], &values("hip", DEFAULT_SLOPE), 1.0).expect("builds");
        let rise = highest(&solids);
        assert!(
            (rise - 1928.0).abs() < 60.0,
            "the ridge rises {:.0} mm, expected about 1928 mm (1.93 m)",
            rise
        );
    }

    #[test]
    fn a_gable_roof_on_10_by_6_m_is_closed_and_has_a_volume() {
        // Each layer of the gable roof is a closed solid: every edge shared by two faces, with a
        // positive volume that fits inside the box its outline and ridge make.
        let rect = plan(&[[0.0, 0.0], [10000.0, 0.0], [10000.0, 6000.0], [0.0, 6000.0]]);
        let solids = solids(&rect, &[], &values("gable", DEFAULT_SLOPE), 1.0).expect("builds");
        assert!(!solids.is_empty());
        for body in &solids {
            assert!(
                body.is_solid(),
                "a gable layer is an open surface, not a closed solid"
            );
            let volume = body.volume().expect("a solid");
            let (low, high) = body.bounds().expect("bounds");
            let boxed = (high[0] - low[0]) * (high[1] - low[1]) * (high[2] - low[2]);
            assert!(
                volume > 0.0 && volume < boxed,
                "volume {volume} in a box of {boxed}"
            );
        }
    }

    #[test]
    fn a_gable_roof_on_10_by_6_m_rises_the_same_height_as_its_hip() {
        let rect = plan(&[[0.0, 0.0], [10000.0, 0.0], [10000.0, 6000.0], [0.0, 6000.0]]);
        let solids = solids(&rect, &[], &values("gable", DEFAULT_SLOPE), 1.0).expect("builds");
        let rise = highest(&solids);
        assert!(
            (rise - 1928.0).abs() < 60.0,
            "the gable ridge rises {:.0} mm, expected about 1928 mm",
            rise
        );
    }

    #[test]
    fn a_gable_on_the_longer_side_has_its_ends_on_the_short_sides() {
        assert_eq!(gable_ends(&RECT, "auto"), Some(vec![2, 4]));
        assert_eq!(gable_ends(&RECT, "x"), Some(vec![2, 4]));
        assert_eq!(gable_ends(&RECT, "y"), Some(vec![1, 3]));
    }

    #[test]
    fn a_skew_outline_has_no_gable_ends() {
        let skew = [
            [0.0, 0.0, 0.0],
            [10.0, 1.0, 0.0],
            [10.0, 6.0, 0.0],
            [0.0, 6.0, 0.0],
        ];
        assert_eq!(gable_ends(&skew, "auto"), None);
    }

    #[test]
    fn a_gable_keeps_its_ends_when_one_side_gets_its_own_slope() {
        let mut v = values("gable", 30.0);
        edge_slope(&mut v, &RECT, 1, 45.0).expect("a rectangle");
        assert_eq!(v["form"], "by_edge");
        assert_eq!(
            v["edge_slopes"],
            json!([[2, 90.0], [4, 90.0], [1, 45.0]]),
            "the ends first, then the picked side"
        );
    }

    #[test]
    fn a_hip_gets_only_the_picked_side() {
        let mut v = values("hip", 30.0);
        edge_slope(&mut v, &RECT, 3, 40.0).expect("a hip");
        assert_eq!(v["edge_slopes"], json!([[3, 40.0]]));
    }

    #[test]
    fn a_shed_is_refused_with_a_reason() {
        let mut v = values("shed", 10.0);
        assert!(edge_slope(&mut v, &RECT, 1, 30.0).is_err());
        assert!(v.get("edge_slopes").is_none(), "nothing written");
    }

    #[test]
    fn an_l_shaped_roof_is_drawn_with_its_inner_corner_in_plan() {
        // An L of 4 m by 4 m with a 2 m notch: six sides, perimeter 16 m. A convex hull of its
        // corners would be four sides, so six lines show the inner corner at (2, 2).
        let l = plan(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 2.0],
            [2.0, 2.0],
            [2.0, 4.0],
            [0.0, 4.0],
        ]);
        let data = plan_lines(&l, &[], &[]);
        assert_eq!(data.curves.len(), 6, "six sides");
        let perimeter: f64 = data
            .curves
            .iter()
            .map(|line| line.curve.length().expect("a length"))
            .sum();
        assert!((perimeter - 16.0).abs() < 1e-6, "{perimeter}");
        assert!(data.curves.iter().all(|line| line.category == "roof"));
    }

    fn ridges_of(outline: &[Point], type_name: &str) -> Vec<(Point, Point)> {
        let bodies = solids(outline, &[], &values(type_name, 30.0), 1000.0).expect("builds");
        ridge_edges(&bodies)
    }

    fn plan_length(line: &(Point, Point)) -> f64 {
        let d = sub(line.1, line.0);
        dot(d, d).sqrt()
    }

    /// The longest and the shortest side of the rectangle `RECT`, in model units.
    fn rect_sides() -> (f64, f64) {
        let sides: Vec<f64> = (0..4)
            .map(|i| plan_length(&(RECT[i], RECT[(i + 1) % 4])))
            .collect();
        let longest = sides.iter().copied().fold(0.0, f64::max);
        let shortest = sides.iter().copied().fold(f64::MAX, f64::min);
        (longest, shortest)
    }

    #[test]
    fn a_gable_roof_has_one_ridge_the_length_of_its_longer_side() {
        let ridges = ridges_of(&RECT, "gable");
        assert_eq!(ridges.len(), 1, "{ridges:?}");
        let (longest, _) = rect_sides();
        assert!((plan_length(&ridges[0]) - longest).abs() < 1e-3 * longest);
    }

    #[test]
    fn a_hip_roof_on_a_rectangle_has_one_ridge_and_four_hips() {
        let ridges = ridges_of(&RECT, "hip");
        assert_eq!(ridges.len(), 5, "{ridges:?}");
        let (longest, shortest) = rect_sides();
        let ridge = ridges.iter().map(plan_length).fold(0.0, f64::max);
        assert!(
            (ridge - (longest - shortest)).abs() < 1e-3 * longest,
            "{ridge}"
        );
    }

    #[test]
    fn an_l_shaped_hip_roof_has_a_valley_at_its_inner_corner() {
        // The inner corner of an L of 4 m by 4 m with a 2 m notch is (2, 2), in model units.
        let l = plan(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 2.0],
            [2.0, 2.0],
            [2.0, 4.0],
            [0.0, 4.0],
        ]);
        let ridges = ridges_of(&l, "hip");
        let at_corner = |p: Point| (p[0] - 2.0).abs() < 1e-3 && (p[1] - 2.0).abs() < 1e-3;
        assert!(
            ridges.iter().any(|(a, b)| at_corner(*a) || at_corner(*b)),
            "{ridges:?}"
        );
    }
}

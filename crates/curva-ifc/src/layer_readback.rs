//! Layer sets, usage and flags, read back from the STEP text (not from the structs).

use super::*;
use std::collections::BTreeMap;

/// Entity number to its text after the `=`, without the `;`.
fn bodies(text: &str) -> BTreeMap<u32, String> {
    text.lines()
        .filter_map(|line| {
            let (id, body) = line.trim().strip_prefix('#')?.split_once('=')?;
            Some((id.parse().ok()?, body.trim_end_matches(';').to_owned()))
        })
        .collect()
}

/// The entities of one kind, by number.
fn of_kind(all: &BTreeMap<u32, String>, kind: &str) -> Vec<(u32, String)> {
    all.iter()
        .filter(|(_, body)| body.starts_with(&format!("{kind}(")))
        .map(|(id, body)| (*id, body.clone()))
        .collect()
}

/// The entity numbers in a body, in the order they appear.
fn refs(body: &str) -> Vec<u32> {
    body.split('#')
        .skip(1)
        .filter_map(|part| {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            digits.parse().ok()
        })
        .collect()
}

/// The first quoted string in a body.
fn text_of(body: &str) -> String {
    body.split('\'').nth(1).expect("a quoted string").to_owned()
}

fn wall_with(layers: Vec<Layer>, offset: Option<f64>, load_bearing: Option<bool>) -> Building {
    Building {
        name: "House".into(),
        storey: "Ground floor".into(),
        time_stamp: "2026-12-14T00:00:00".into(),
        walls: vec![Wall {
            name: "Wall 1".into(),
            type_name: "Layered".into(),
            start: [0.0, 0.0],
            end: [5000.0, 0.0],
            base: 0.0,
            height: 2700.0,
            thickness: 250.0,
            openings: Vec::new(),
            is_external: Some(false),
            footprint: None,
            layers,
            load_bearing,
            layer_offset: offset,
            custom: Vec::new(),
        }],
    }
}

fn three_layers() -> Vec<Layer> {
    [("render", 20.0), ("insulation", 100.0), ("concrete", 130.0)]
        .into_iter()
        .map(|(material, thickness)| Layer {
            material: material.into(),
            thickness,
        })
        .collect()
}

#[test]
fn the_layers_read_back_in_the_order_given_with_their_thicknesses() {
    let text = reference_view(&wall_with(three_layers(), Some(125.0), Some(true)));
    let all = bodies(&text);
    let sets = of_kind(&all, "IFCMATERIALLAYERSET");
    assert_eq!(sets.len(), 1, "{text}");
    assert_eq!(text_of(&sets[0].1), "Layered", "{text}");
    let layers: Vec<(String, f64)> = refs(&sets[0].1)
        .iter()
        .map(|id| {
            let body = &all[id];
            let material = refs(body)[0];
            let thickness = body
                .split(',')
                .nth(1)
                .expect("a thickness")
                .parse()
                .expect("real");
            (text_of(&all[&material]), thickness)
        })
        .collect();
    assert_eq!(
        layers,
        [
            ("render".to_owned(), 20.0),
            ("insulation".to_owned(), 100.0),
            ("concrete".to_owned(), 130.0),
        ],
        "{text}"
    );
}

#[test]
fn the_usage_runs_along_axis_two_positive_from_the_offset_and_is_given_to_the_wall() {
    let text = reference_view(&wall_with(three_layers(), Some(125.0), None));
    let all = bodies(&text);
    let usage = of_kind(&all, "IFCMATERIALLAYERSETUSAGE");
    assert_eq!(usage.len(), 1, "{text}");
    assert!(
        usage[0].1.ends_with(",.AXIS2.,.NEGATIVE.,125.,$)"),
        "{}",
        usage[0].1
    );
    let set = of_kind(&all, "IFCMATERIALLAYERSET")[0].0;
    assert_eq!(refs(&usage[0].1)[0], set, "the usage is of the type's set");
    let wall = of_kind(&all, "IFCWALL")[0].0;
    let given = of_kind(&all, "IFCRELASSOCIATESMATERIAL")
        .into_iter()
        .find(|(_, body)| refs(body).last() == Some(&usage[0].0))
        .expect("the usage is given to something");
    assert_eq!(refs(&given.1)[0], wall, "{}", given.1);
}

#[test]
fn a_wall_without_a_known_location_has_its_type_set_but_no_usage() {
    let text = reference_view(&wall_with(three_layers(), None, None));
    assert_eq!(text.matches("=IFCMATERIALLAYERSET(").count(), 1, "{text}");
    assert!(!text.contains("IFCMATERIALLAYERSETUSAGE"), "{text}");
}

#[test]
fn is_external_and_load_bearing_share_pset_wall_common() {
    let text = reference_view(&wall_with(Vec::new(), None, Some(true)));
    let all = bodies(&text);
    let set = of_kind(&all, "IFCPROPERTYSET")
        .into_iter()
        .find(|(_, body)| body.split('\'').nth(3) == Some("Pset_WallCommon"))
        .expect("Pset_WallCommon");
    let names: Vec<String> = refs(&set.1).iter().map(|id| text_of(&all[id])).collect();
    assert_eq!(names, ["IsExternal", "LoadBearing"], "{text}");
    assert!(text.contains("'LoadBearing',$,IFCBOOLEAN(.T.),$"), "{text}");
    assert!(text.contains("'IsExternal',$,IFCBOOLEAN(.F.),$"), "{text}");
}

#[test]
fn a_flag_the_type_does_not_know_is_left_out() {
    let mut building = wall_with(Vec::new(), None, None);
    building.walls[0].is_external = None;
    let text = reference_view(&building);
    assert!(!text.contains("'LoadBearing'"), "{text}");
    assert!(!text.contains("'IsExternal'"), "{text}");
    assert!(!text.contains("Pset_WallCommon"), "{text}");
}

/// Where the first layer lies, from the STEP text alone: the wall's placement (its origin and the
/// local X and Z axes) and its layer set usage. The local Y is Z × X; the first layer runs from the
/// usage's offset along the sense of its direction, and must be on the left of the drawn line
/// (the side OPO puts the front on), the last layer on the right.
#[test]
fn the_first_layer_is_on_the_left_of_the_drawn_line_for_any_direction() {
    let numbers = |body: &str| -> Vec<f64> {
        body.split(['(', ')', ','])
            .filter_map(|s| s.trim().parse().ok())
            .collect()
    };
    let cases: [([f64; 2], [f64; 2]); 5] = [
        ([0.0, 0.0], [5000.0, 0.0]),
        ([5000.0, 0.0], [0.0, 0.0]),
        ([0.0, 3000.0], [0.0, 8000.0]),
        (
            [0.0, 6000.0],
            [5000.0 * 0.866_025_403_784_438_6, 6000.0 + 2500.0],
        ),
        ([0.0, 9000.0], [5000.0, 9000.0]),
    ];
    let offsets = [125.0, 125.0, 125.0, 125.0, 250.0];
    let walls: Vec<Wall> = cases
        .iter()
        .zip(offsets)
        .map(|((start, end), offset)| {
            let mut wall = wall_with(three_layers(), Some(offset), None)
                .walls
                .remove(0);
            wall.start = *start;
            wall.end = *end;
            wall
        })
        .collect();
    let building = Building {
        name: "House".into(),
        storey: "Ground floor".into(),
        time_stamp: "2026-12-14T00:00:00".into(),
        walls,
    };
    let text = reference_view(&building);
    let all = bodies(&text);
    let walls_ids: Vec<u32> = of_kind(&all, "IFCWALL")
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let usages = of_kind(&all, "IFCMATERIALLAYERSETUSAGE");
    assert_eq!(walls_ids.len(), cases.len(), "{text}");
    assert_eq!(usages.len(), cases.len(), "{text}");
    for (k, ((start, end), (wall_id, (_, usage)))) in cases
        .iter()
        .zip(walls_ids.iter().zip(usages.iter()))
        .enumerate()
    {
        // The wall's placement: origin, X (the drawn direction), Z.
        let placement = refs(&all[wall_id])[0];
        let frame = refs(&all[&placement])[1];
        let parts = refs(&all[&frame]);
        let origin = numbers(&all[&parts[0]]);
        let z_axis = numbers(&all[&parts[1]]);
        let x_axis = numbers(&all[&parts[2]]);
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let len = dx.hypot(dy);
        let left = [-dy / len, dx / len];
        // Local Y is Z × X; it must be the left of the drawn line.
        let y_axis = [
            z_axis[1] * x_axis[2] - z_axis[2] * x_axis[1],
            z_axis[2] * x_axis[0] - z_axis[0] * x_axis[2],
            z_axis[0] * x_axis[1] - z_axis[1] * x_axis[0],
        ];
        assert!(
            (origin[0] - start[0]).abs() < 1e-3 && (origin[1] - start[1]).abs() < 1e-3,
            "case {k}"
        );
        assert!(
            (y_axis[0] * left[0] + y_axis[1] * left[1]).abs() > 0.999
                && y_axis[0] * left[0] + y_axis[1] * left[1] > 0.0,
            "case {k}: local Y {y_axis:?} is not the left {left:?}"
        );
        // The usage: its offset and sense; the first layer is the front layer (layer 1).
        let fields: Vec<&str> = usage.split(',').collect();
        let sense = if fields[2].contains("NEGATIVE") {
            -1.0
        } else {
            1.0
        };
        let offset: f64 = fields[3].parse().expect("offset");
        let set = refs(usage)[0];
        let first = refs(&all[&set])[0];
        let front_thickness = numbers(&all[&first])[0];
        let centre = offset + sense * front_thickness / 2.0;
        let first_side = centre * (y_axis[0] * left[0] + y_axis[1] * left[1]);
        assert!(
            first_side > 0.0,
            "case {k}: the first layer lies on the right"
        );
        // The layers lie between the front face (at the offset, left of the path) and the back face
        // (offset less the total, on or right of the path): the path is inside the wall, or on its
        // right face.
        let layers = refs(&all[&set]);
        let total: f64 = layers.iter().map(|l| numbers(&all[l])[0]).sum();
        let side = y_axis[0] * left[0] + y_axis[1] * left[1];
        let back_face = offset + sense * total;
        assert!(
            offset * side >= 0.0 && back_face * side <= 1e-9,
            "case {k}: front {offset}, back {back_face}"
        );
    }
}

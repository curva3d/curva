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
    let text = reference_view(&wall_with(three_layers(), Some(-125.0), Some(true)));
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
    let text = reference_view(&wall_with(three_layers(), Some(-125.0), None));
    let all = bodies(&text);
    let usage = of_kind(&all, "IFCMATERIALLAYERSETUSAGE");
    assert_eq!(usage.len(), 1, "{text}");
    assert!(
        usage[0].1.ends_with(",.AXIS2.,.POSITIVE.,-125.,$)"),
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

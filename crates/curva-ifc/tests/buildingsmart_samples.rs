//! buildingSMART's sample files, read by IFClite (test-only, decision 0031), to check that the
//! IFC we are given is read as its files say. The files are copied unchanged from buildingSMART's
//! Sample-Test-Files (CC-BY-4.0); see `tests/data/buildingsmart/NOTICE.md`.

use ifc_lite_core::{EntityDecoder, EntityScanner, build_entity_index};
use ifc_lite_geometry::{GeometryRouter, propagate_voids_to_parts};
use rustc_hash::FxHashMap;
use std::collections::BTreeMap;

fn sample(name: &str) -> String {
    let path = format!(
        "{}/tests/data/buildingsmart/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// How many entities of each kind the file holds, as IFClite scans them.
fn kinds(text: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let mut scanner = EntityScanner::new(text);
    while let Some((_, kind, _, _)) = scanner.next_entity() {
        *counts.entry(kind.to_owned()).or_insert(0) += 1;
    }
    counts
}

fn count(counts: &BTreeMap<String, usize>, kind: &str) -> usize {
    counts.get(kind).copied().unwrap_or(0)
}

#[test]
fn the_wall_with_its_opening_and_window_is_read_as_the_file_says() {
    let text = sample("wall-with-opening-and-window.ifc");
    let counts = kinds(&text);
    // Entity #45 is the wall, #80 its opening, #85 the relation that voids the wall, #102 the window.
    assert_eq!(count(&counts, "IFCWALL"), 1);
    assert_eq!(count(&counts, "IFCOPENINGELEMENT"), 1);
    assert_eq!(count(&counts, "IFCRELVOIDSELEMENT"), 1);
    assert_eq!(count(&counts, "IFCWINDOW"), 1);
}

#[test]
fn the_wall_with_its_opening_meshes_with_the_opening_cut() {
    let text = sample("wall-with-opening-and-window.ifc");
    let index = build_entity_index(&text);
    let mut decoder = EntityDecoder::with_index(&text, index);
    let router = GeometryRouter::with_units(&text, &mut decoder);
    let mut voids: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    let mut wall = None;
    let mut scanner = EntityScanner::new(&text);
    while let Some((id, kind, start, end)) = scanner.next_entity() {
        match kind {
            "IFCRELVOIDSELEMENT" => {
                let entity = decoder
                    .decode_at_with_id(id, start, end)
                    .expect("a void relation");
                if let (Some(host), Some(opening)) = (entity.get_ref(4), entity.get_ref(5)) {
                    voids.entry(host).or_default().push(opening);
                }
            }
            "IFCWALL" => wall = Some(id),
            _ => {}
        }
    }
    let _ = propagate_voids_to_parts(&mut voids, &text, &mut decoder);
    let wall = decoder
        .decode_by_id(wall.expect("a wall"))
        .expect("the wall decodes");
    let mesh = router
        .process_element_with_voids(&wall, &mut decoder, &voids)
        .expect("the wall with its opening meshes");
    assert!(!mesh.indices.is_empty(), "the wall has triangles");
}

#[test]
fn the_building_architecture_scene_is_read_as_the_file_says() {
    let text = sample("Building-Architecture.ifc");
    let counts = kinds(&text);
    assert_eq!(count(&counts, "IFCWALL"), 4);
    assert_eq!(count(&counts, "IFCBUILDINGSTOREY"), 1);
    assert_eq!(count(&counts, "IFCSLAB"), 3);
}

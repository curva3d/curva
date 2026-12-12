//! Decision 0031 head-to-head, IFClite side: read the sample IFC files, and mesh the test building
//! OpenBIM.rs wrote (the wall with its opening cut, the door) as an independent check.

use ifc_lite_core::{build_entity_index, EntityDecoder, EntityScanner};
use ifc_lite_geometry::{propagate_voids_to_parts, GeometryRouter, Mesh};
use rustc_hash::FxHashMap;
use std::time::Instant;

fn volume(m: &Mesh) -> f64 {
    let v = |i: u32| {
        let b = i as usize * 3;
        [m.positions[b] as f64, m.positions[b + 1] as f64, m.positions[b + 2] as f64]
    };
    (m.indices
        .chunks_exact(3)
        .map(|t| {
            let (a, b, c) = (v(t[0]), v(t[1]), v(t[2]));
            a[0] * (b[1] * c[2] - b[2] * c[1])
                + a[1] * (b[2] * c[0] - b[0] * c[2])
                + a[2] * (b[0] * c[1] - b[1] * c[0])
        })
        .sum::<f64>()
        / 6.0)
        .abs()
}

fn main() {
    let samples = std::env::args().nth(1).expect("samples folder");
    let building = std::env::args().nth(2).expect("test building");
    let mut names: Vec<_> = std::fs::read_dir(&samples).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    let (mut ok, mut entities, mut meshed, mut products) = (0, 0usize, 0usize, 0usize);
    let start = Instant::now();
    for path in &names {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let index = build_entity_index(&text);
        let mut decoder = EntityDecoder::with_index(&text, index);
        let router = GeometryRouter::with_units(&text, &mut decoder);
        let mut scanner = EntityScanner::new(&text);
        let mut count = 0;
        let mut ids = Vec::new();
        while let Some((id, type_name, _, _)) = scanner.next_entity() {
            count += 1;
            if matches!(
                type_name,
                "IFCWALL" | "IFCWALLSTANDARDCASE" | "IFCSLAB" | "IFCDOOR" | "IFCWINDOW" | "IFCBEAM" | "IFCCOLUMN" | "IFCROOF" | "IFCBUILDINGELEMENTPROXY"
            ) {
                ids.push(id);
            }
        }
        for id in ids {
            products += 1;
            if let Ok(e) = decoder.decode_by_id(id) {
                if router.process_element(&e, &mut decoder).is_ok_and(|m| m.triangle_count() > 0) {
                    meshed += 1;
                }
            }
        }
        ok += 1;
        entities += count;
    }
    println!(
        "read {ok}/{} samples, {entities} entities, meshed {meshed}/{products} products, {:.0} ms",
        names.len(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    // The test building: the wall with its opening, and the door.
    let text = std::fs::read_to_string(&building).unwrap();
    let index = build_entity_index(&text);
    let mut decoder = EntityDecoder::with_index(&text, index);
    let router = GeometryRouter::with_units(&text, &mut decoder);
    let mut voids: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
    let (mut wall, mut door) = (None, None);
    let mut scanner = EntityScanner::new(&text);
    while let Some((id, type_name, s, e)) = scanner.next_entity() {
        match type_name {
            "IFCRELVOIDSELEMENT" => {
                let entity = decoder.decode_at_with_id(id, s, e).unwrap();
                if let (Some(h), Some(o)) = (entity.get_ref(4), entity.get_ref(5)) {
                    voids.entry(h).or_default().push(o);
                }
            }
            "IFCWALL" => wall = Some(id),
            "IFCDOOR" => door = Some(id),
            _ => {}
        }
    }
    let _ = propagate_voids_to_parts(&mut voids, &text, &mut decoder);
    let w = decoder.decode_by_id(wall.unwrap()).unwrap();
    let mesh = router.process_element_with_voids(&w, &mut decoder, &voids).unwrap();
    let want = (5000.0 * 230.0 * 2700.0 - 900.0 * 230.0 * 2100.0) / 1e9;
    println!(
        "wall with opening: {} triangles, volume {:.4} m3 (expected {want:.4})",
        mesh.triangle_count(),
        volume(&mesh)
    );
    let d = decoder.decode_by_id(door.unwrap()).unwrap();
    let door_mesh = router.process_element(&d, &mut decoder).unwrap();
    println!("door: volume {:.4} m3 (expected {:.4})", volume(&door_mesh), 900.0 * 40.0 * 2100.0 / 1e9);
    if let Some(svg) = std::env::args().nth(3) {
        std::fs::write(svg, picture(&[(&mesh, (200, 200, 205)), (&door_mesh, (190, 140, 90))])).unwrap();
    }
}

/// The meshes in an isometric view, each triangle shaded by how it faces the light.
fn picture(meshes: &[(&Mesh, (u8, u8, u8))]) -> String {
    let (cx, sx) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let project = |p: [f64; 3]| [(p[0] - p[1]) * cx, -(p[0] + p[1]) * sx - p[2]];
    let mut tris = Vec::new();
    for (m, colour) in meshes {
        let o = m.origin;
        let v = |i: u32| {
            let b = i as usize * 3;
            [m.positions[b] as f64 + o[0], m.positions[b + 1] as f64 + o[1], m.positions[b + 2] as f64 + o[2]]
        };
        for t in m.indices.chunks_exact(3) {
            let (a, b, c) = (v(t[0]), v(t[1]), v(t[2]));
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-12);
            // Facing the viewer (looking from +x+y+z towards the origin).
            if n[0] + n[1] + n[2] <= 0.0 && (n[0] + n[1]).abs() + n[2].abs() > 0.0 {
                let facing = (n[0] + n[1] + n[2]) / len;
                if facing < 0.0 {
                    continue;
                }
            }
            let light = 0.55 + 0.45 * ((0.3 * n[0] - 0.5 * n[1] + 0.8 * n[2]) / len).abs();
            let depth = a[0] + a[1] + a[2] + b[0] + b[1] + b[2] + c[0] + c[1] + c[2];
            tris.push((depth, [project(a), project(b), project(c)], *colour, light));
        }
    }
    tris.sort_by(|x, y| x.0.total_cmp(&y.0));
    let all: Vec<[f64; 2]> = tris.iter().flat_map(|t| t.1).collect();
    let (minx, maxx) = all.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let (miny, maxy) = all.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    let (w, h) = (maxx - minx, maxy - miny);
    let pad = 0.08 * w.max(h);
    let mut s = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{} {} {} {}' width='900'><rect x='{}' y='{}' width='{}' height='{}' fill='white'/>",
        minx - pad, miny - pad, w + 2.0 * pad, h + 2.0 * pad, minx - pad, miny - pad, w + 2.0 * pad, h + 2.0 * pad
    );
    for (_, p, (r, g, b), l) in &tris {
        let k = |c: u8| (f64::from(c) * l) as u8;
        s.push_str(&format!(
            "<polygon points='{:.2},{:.2} {:.2},{:.2} {:.2},{:.2}' fill='rgb({},{},{})' stroke='rgb(60,60,60)' stroke-width='0.004'/>",
            p[0][0], p[0][1], p[1][0], p[1][1], p[2][0], p[2][1], k(*r), k(*g), k(*b)
        ));
    }
    s.push_str("</svg>");
    s
}

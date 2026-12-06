//! Test of OPO walls and doors in Curva (#973). Not production code.
//!
//! Loads the library's wall (class template `IfcWall`) and single swing door, built by `opo build`
//! and `opo generate` into `<built>`, places a door in a wall, asks the OPO engine for the scene
//! at each level of detail, turns it into Curva solids, curves and hatches, and saves `.curva`
//! files that Curva's own picture mode draws. Then times a house-sized scene.
//!
//! Usage: `opo-wall-door <built> <out>`

mod convert;

use curva_document::annotation::{Annotation, Hatch};
use curva_document::{Document, Shape};
use opo_engine::{Evaluated, Library, Object, Placement, Scene, build_scene};
use opo_model::Lod;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn map(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

/// The wall's values for these tests: 2.7 m high, unconnected (the engine can't be given a
/// storey yet, so `storey` would always mean the engine's own 3 m default).
fn wall_values() -> Map<String, Value> {
    map(json!({"top_mode": "unconnected", "unconnected_height": 2.7}))
}

fn evaluate_walls<'a>(
    lib: &Library,
    wall: &'a Object,
    paths: &[Value],
) -> Result<Vec<Evaluated<'a>>, String> {
    paths
        .iter()
        .map(|p| {
            wall.evaluate(lib, &wall_values(), &map(json!({ "path": p })), None)
                .map_err(|e| format!("wall {p}: {e}"))
        })
        .collect()
}

/// What a scene turned into in Curva, and how long each part took.
struct Converted {
    doc: Document,
    tally: convert::Tally,
    kernel_ms: f64,
}

fn layer(doc: &mut Document, name: &str, colour: [f32; 3]) -> u64 {
    let id = doc.add_layer(name.to_owned());
    doc.set_layer_colour(id, colour);
    id
}

fn to_curva(scene: &Scene) -> Result<Converted, String> {
    let started = Instant::now();
    let mut doc = Document::default();
    let walls = layer(&mut doc, "Walls", [0.6, 0.6, 0.6]);
    let doors = layer(&mut doc, "Doors", [0.55, 0.35, 0.2]);
    let symbols = layer(&mut doc, "Door symbols", [0.1, 0.1, 0.1]);
    let hatches = layer(&mut doc, "Wall layers", [0.3, 0.3, 0.3]);
    let mut tally = convert::Tally::default();
    for w in &scene.walls {
        if let Some(b) = convert::body(&w.body, &mut tally).map_err(|e| e.to_string())? {
            doc.add_shape_on(Shape::Body(b), Some(walls));
        }
        // Each layer band hatched where the wall is cut (decision 0028).
        for (i, (area, _material)) in w.layers.iter().enumerate() {
            let loops = convert::hatch_loops(&convert::area(area));
            if loops.is_empty() {
                continue;
            }
            let pattern = if i % 2 == 1 { "ANSI31" } else { "Solid" };
            let hatch = Hatch {
                loops,
                pattern: pattern.into(),
                scale: 10.0,
                rotation: 0.0,
                base: [0.0; 3],
                x: [1.0, 0.0, 0.0],
                y: [0.0, 1.0, 0.0],
            };
            doc.add_shape_on(Shape::Annotation(Annotation::Hatch(hatch)), Some(hatches));
        }
    }
    for o in &scene.objects {
        for part in &o.parts {
            if let Some(b) = convert::body(&part.body, &mut tally).map_err(|e| e.to_string())? {
                doc.add_shape_on(Shape::Body(b), Some(doors));
            }
        }
        for s in &o.symbols {
            for c in &s.curves {
                let c = convert::curve(c).map_err(|e| e.to_string())?;
                doc.add_shape_on(Shape::Curve(c), Some(symbols));
            }
        }
    }
    Ok(Converted {
        doc,
        tally,
        kernel_ms: started.elapsed().as_secs_f64() * 1000.0,
    })
}

fn lod_name(lod: Lod) -> &'static str {
    match lod {
        Lod::Low => "low",
        Lod::Medium => "medium",
        _ => "high",
    }
}

fn save(doc: &mut Document, path: &Path) -> Result<(), String> {
    doc.save(path)
        .map_err(|e| format!("{}: {e:?}", path.display()))
}

/// One wall corner with a door: the picture for the owner.
fn corner(lib: &Library, wall: &Object, door: &Object, out: &Path) -> Result<(), String> {
    let paths = [json!([[0, 0], [5, 0]]), json!([[5, 0], [5, 4]])];
    let ws = evaluate_walls(lib, wall, &paths)?;
    let host = ws[0].provides().map_err(|e| e.to_string())?;
    let d = door
        .evaluate(lib, &Map::new(), &Map::new(), Some(&host))
        .map_err(|e| format!("door: {e}"))?;
    println!(
        "wall parameters: {:?}",
        wall.parameters()
            .iter()
            .map(|p| &p.name)
            .collect::<Vec<_>>()
    );
    println!("door parameters: {}", door.parameters().len());
    for lod in [Lod::Low, Lod::Medium, Lod::High] {
        let t = Instant::now();
        let scene = build_scene(
            &[&ws[0], &ws[1]],
            &[Placement {
                object: &d,
                wall: 0,
                at: 2.0,
            }],
            lod,
        )
        .map_err(|e| format!("{lod:?}: {e}"))?;
        let opo_ms = t.elapsed().as_secs_f64() * 1000.0;
        std::fs::write(
            out.join(format!("corner-{}.json", lod_name(lod))),
            serde_json::to_string_pretty(&scene).unwrap_or_default(),
        )
        .map_err(|e| e.to_string())?;
        let mut c = to_curva(&scene)?;
        save(
            &mut c.doc,
            &out.join(format!("corner-{}.curva", lod_name(lod))),
        )?;
        let parts: usize = scene.objects.iter().map(|o| o.parts.len()).sum();
        let symbols: usize = scene.objects.iter().map(|o| o.symbols.len()).sum();
        println!(
            "{:6}: OPO {opo_ms:.1} ms, Curva kernel {:.1} ms; door parts {parts}, plan symbols {symbols}; \
             extrusions {}, booleans {}, failed {:?}",
            lod_name(lod),
            c.kernel_ms,
            c.tally.extrusions,
            c.tally.booleans,
            c.tally.failed
        );
    }
    // The door's flips (hinge side, swing side) are declared by the door; are they drawn?
    let flipped = door
        .evaluate(
            lib,
            &map(json!({"flip": {"x": "right", "y": "back"}})),
            &Map::new(),
            Some(&host),
        )
        .map_err(|e| format!("flipped door: {e}"))?;
    let a = serde_json::to_string(&d.model(Lod::Medium).map_err(|e| e.to_string())?)
        .unwrap_or_default();
    let b = serde_json::to_string(&flipped.model(Lod::Medium).map_err(|e| e.to_string())?)
        .unwrap_or_default();
    let sa = serde_json::to_string(&d.plan_symbols(Lod::Medium).map_err(|e| e.to_string())?)
        .unwrap_or_default();
    let sb = serde_json::to_string(
        &flipped
            .plan_symbols(Lod::Medium)
            .map_err(|e| e.to_string())?,
    )
    .unwrap_or_default();
    println!(
        "flip right/back: 3D {} , plan symbols {}, IFC OperationType {:?} vs {:?}",
        if a == b { "UNCHANGED" } else { "changed" },
        if sa == sb { "UNCHANGED" } else { "changed" },
        d.value("flip.x").ok(),
        flipped.value("flip.x").ok()
    );
    // Which high-detail parts cost the kernel most.
    let mut times = Vec::new();
    for part in d.model(Lod::High).map_err(|e| e.to_string())? {
        let t = Instant::now();
        let mut tally = convert::Tally::default();
        let ok = convert::body(&part.body, &mut tally).is_ok();
        times.push((
            t.elapsed().as_secs_f64() * 1000.0,
            part.part.clone().unwrap_or_default(),
            ok,
        ));
    }
    times.sort_by(|x, y| y.0.total_cmp(&x.0));
    println!("slowest high parts: {:?}", &times[..times.len().min(5)]);
    Ok(())
}

/// A single-storey house, 12 × 9 m: four outer walls, five inner walls, eight doors.
fn house(lib: &Library, wall: &Object, door: &Object, out: &Path) -> Result<(), String> {
    let paths = [
        json!([[0, 0], [12, 0]]),
        json!([[12, 0], [12, 9]]),
        json!([[12, 9], [0, 9]]),
        json!([[0, 9], [0, 0]]),
        json!([[5, 0], [5, 9]]),
        json!([[0, 4.5], [5, 4.5]]),
        json!([[5, 5], [12, 5]]),
        json!([[8.5, 5], [8.5, 9]]),
        json!([[8.5, 0], [8.5, 5]]),
    ];
    let t = Instant::now();
    let ws = evaluate_walls(lib, wall, &paths)?;
    let doors_at = [
        (0, 2.5),
        (4, 2.0),
        (4, 6.5),
        (5, 2.5),
        (6, 1.5),
        (7, 2.0),
        (8, 2.0),
        (2, 9.0),
    ];
    let mut evaluated = Vec::new();
    for (w, _) in doors_at {
        let host = ws[w].provides().map_err(|e| e.to_string())?;
        evaluated.push(
            door.evaluate(lib, &Map::new(), &Map::new(), Some(&host))
                .map_err(|e| e.to_string())?,
        );
    }
    let eval_ms = t.elapsed().as_secs_f64() * 1000.0;
    let placements: Vec<_> = doors_at
        .iter()
        .zip(&evaluated)
        .map(|(&(wall, at), object)| Placement { object, wall, at })
        .collect();
    let refs: Vec<&Evaluated<'_>> = ws.iter().collect();
    let t = Instant::now();
    let scene = build_scene(&refs, &placements, Lod::Medium).map_err(|e| e.to_string())?;
    let scene_ms = t.elapsed().as_secs_f64() * 1000.0;
    let mut c = to_curva(&scene)?;
    save(&mut c.doc, &out.join("house.curva"))?;
    println!(
        "house: 9 walls, 8 doors: OPO evaluate {eval_ms:.0} ms, OPO scene {scene_ms:.0} ms, \
         Curva kernel {:.0} ms (extrusions {}, booleans {}, failed {})",
        c.kernel_ms,
        c.tally.extrusions,
        c.tally.booleans,
        c.tally.failed.len()
    );
    for f in c.tally.failed.iter().take(3) {
        println!("  failed: {f}");
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [built, out] = args.as_slice() else {
        return Err("usage: opo-wall-door <built> <out>".into());
    };
    let (built, out) = (PathBuf::from(built), PathBuf::from(out));
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let lib = Library::new(&built);
    let t = Instant::now();
    let wall = lib
        .load(&built.join("library/templates/IfcWall"))
        .map_err(|e| format!("wall: {e}"))?;
    let door = lib
        .load(&built.join("library/objects/door-single-swing"))
        .map_err(|e| format!("door: {e}"))?;
    println!(
        "loaded wall and door in {:.0} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
    corner(&lib, &wall, &door, &out)?;
    house(&lib, &wall, &door, &out)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

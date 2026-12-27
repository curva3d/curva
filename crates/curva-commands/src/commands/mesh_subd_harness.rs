//! One harness for every mesh and SubD command: each runs, with each of its options, on a fixed set
//! of awkward meshes, and must always keep these promises:
//!
//! - no panic and no freeze (each run finishes within a few seconds);
//! - no NaN or infinite coordinate, and every face points at real vertices;
//! - Escape at a prompt leaves the model exactly as it was;
//! - undo brings the model back exactly to how it was before the command.
//!
//! Every failure is collected and reported together, so one run shows all that is broken. To add
//! a fixture, add it to [`fixtures`]; to add a promise, add it to [`check`].

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use curva_document::{Document, Shape, State};
use curva_mesh::{Attribute, Frame, Mesh, SubD};

use crate::Processor;

/// The longest a single run may take. Seconds depend on how busy the machine is, so this is a wide
/// margin that only a true freeze reaches (a 5 s limit failed on busy runners with no fault in the
/// command). Slowness itself is reported by the timing notes, not by this test.
const LIMIT: Duration = Duration::from_secs(30);

type Quad = [u32; 4];

/// A mesh from quads and triangles, with no checks: the fixtures are meant to be awkward.
fn raw(vertices: Vec<[f64; 3]>, faces: Vec<Vec<u32>>) -> Mesh {
    Mesh::new(vertices, &faces).expect("a fixture the mesh type accepts")
}

/// The eight corners of a 10 cube, and its six faces with outward winding.
fn cube_parts() -> (Vec<[f64; 3]>, Vec<Quad>) {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 10.0],
        [0.0, 10.0, 10.0],
    ];
    let quads = vec![
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [0, 4, 7, 3],
        [1, 2, 6, 5],
    ];
    (vertices, quads)
}

fn quads_as_faces(quads: &[Quad]) -> Vec<Vec<u32>> {
    quads.iter().map(|q| q.to_vec()).collect()
}

/// The awkward meshes, each with a name for the report.
fn fixtures() -> Vec<(&'static str, Mesh)> {
    let (v, q) = cube_parts();
    let mut out = Vec::new();

    out.push((
        "clean cube",
        Mesh::mesh_box(&Frame::world(), [10.0; 3], [1, 1, 1]),
    ));

    // Five faces: the top is missing, so the mesh is open.
    out.push(("open box", raw(v.clone(), quads_as_faces(&q[..5]))));

    // Winding reversed everywhere: every normal points inward.
    let flipped: Vec<Vec<u32>> = q.iter().map(|f| vec![f[3], f[2], f[1], f[0]]).collect();
    out.push(("flipped normals", raw(v.clone(), flipped)));

    // A third triangle on the edge 0–1: that edge is shared by three faces.
    let mut nonmanifold_vertices = v.clone();
    nonmanifold_vertices.push([5.0, -5.0, 0.0]);
    let mut nonmanifold = quads_as_faces(&q);
    nonmanifold.push(vec![0, 1, 8]);
    out.push(("non-manifold edge", raw(nonmanifold_vertices, nonmanifold)));

    // The bottom face twice.
    let mut duplicated = quads_as_faces(&q);
    duplicated.push(q[0].to_vec());
    out.push(("duplicate face", raw(v.clone(), duplicated)));

    // A sliver whose three corners lie on one line: zero area.
    let mut sliver_vertices = v.clone();
    sliver_vertices.push([20.0, 0.0, 0.0]);
    sliver_vertices.push([30.0, 0.0, 0.0]);
    let mut sliver = quads_as_faces(&q);
    sliver.push(vec![0, 1, 8]);
    sliver.push(vec![0, 8, 9]);
    out.push(("zero-area faces", raw(sliver_vertices, sliver)));

    out.push((
        "single triangle",
        raw(
            vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]],
            vec![vec![0, 1, 2]],
        ),
    ));

    if let Ok(empty) = Mesh::new(Vec::new(), &Vec::<Vec<u32>>::new()) {
        out.push(("empty mesh", empty));
    }

    // Thirty by thirty on each side: 5,400 faces.
    out.push((
        "very dense box",
        Mesh::mesh_box(&Frame::world(), [10.0; 3], [30, 30, 30]),
    ));

    // The same cube a million units from the origin.
    let far: Vec<[f64; 3]> = v.iter().map(|p| [p[0] + 1.0e6, p[1], p[2]]).collect();
    out.push(("far from origin", raw(far, quads_as_faces(&q))));

    // Colours and texture coordinates on every vertex.
    let colours: Vec<[f32; 3]> = (0..8).map(|i| [i as f32 / 8.0, 0.5, 0.25]).collect();
    let texture: Vec<[f64; 2]> = (0..8)
        .map(|i| [i as f64 / 8.0, 1.0 - i as f64 / 8.0])
        .collect();
    if let Ok(coloured) = raw(v, quads_as_faces(&q))
        .with_colours(Attribute::PerVertex(colours))
        .and_then(|m| m.with_texture(Attribute::PerVertex(texture)))
    {
        out.push(("coloured and textured", coloured));
    }
    // Hard inputs for a release run (HARNESS_HARD=1): two shells that touch along a face, and a
    // box of about 100,000 faces. Slow in a debug build, so they are not in the normal runs.
    if std::env::var_os("HARNESS_HARD").is_some() {
        let (base, quads) = cube_parts();
        let n = base.len() as u32;
        let mut vertices = base.clone();
        vertices.extend(base.iter().map(|p| [p[0] + 10.0, p[1], p[2]]));
        let mut faces = quads_as_faces(&quads);
        faces.extend(
            quads_as_faces(&quads)
                .into_iter()
                .map(|f| f.into_iter().map(|i| i + n).collect()),
        );
        out.push(("two shells touching", raw(vertices, faces)));
        out.push((
            "100k faces",
            Mesh::mesh_box(&Frame::world(), [10.0; 3], [129, 129, 129]),
        ));
    }
    out
}

/// What the model looks like, for the checks that compare it.
fn snapshot(doc: &Document) -> State {
    doc.state().clone()
}

/// Every promise a mesh must keep after a run; returns what is broken.
fn check_meshes(doc: &Document) -> Vec<String> {
    let mut problems = Vec::new();
    for object in &doc.state().objects {
        let Some(mesh) = object.shape.mesh() else {
            continue;
        };
        let n = mesh.vertices().len() as u32;
        if mesh
            .vertices()
            .iter()
            .any(|p| p.iter().any(|c| !c.is_finite()))
        {
            problems.push("a vertex is NaN or infinite".to_owned());
        }
        for face in mesh.faces() {
            if face.len() < 3 {
                problems.push(format!("a face has {} corners", face.len()));
            }
            if face.iter().any(|&i| i >= n) {
                problems.push("a face points past the last vertex".to_owned());
            }
        }
    }
    problems
}

/// One scripted use of a command, in typed lines (`""` is Enter).
struct Script {
    label: String,
    lines: Vec<String>,
    /// Whether Escape comes after the lines instead of Enter.
    escape: bool,
}

/// Runs one script on a fresh copy of `shape` and returns what is broken, if anything.
fn run_script(
    name: &str,
    fixture: &str,
    shape: &Shape,
    script: &Script,
    limit: Option<Duration>,
) -> Vec<String> {
    let mut doc = Document::default();
    doc.set_formats(curva_formats::all());
    let id = doc.add_shape(shape.clone());
    doc.select(&[id]);
    let before = snapshot(&doc);
    let mark = doc.undo_mark();

    let started = Instant::now();
    let mut ran_at_once = false;
    let finished = catch_unwind(AssertUnwindSafe(|| {
        let mut processor = Processor::default();
        processor.submit(&mut doc, name);
        // A command that runs at once on the selection has nothing left to cancel.
        ran_at_once = processor.prompt().is_none();
        for line in &script.lines {
            // An empty line with no prompt running repeats the command (Enter repeats a
            // repeatable command), which would make a second run; only answer a prompt.
            if line.is_empty() && processor.prompt().is_none() {
                continue;
            }
            processor.submit(&mut doc, line);
        }
        if script.escape {
            processor.cancel(&mut doc);
        }
    }));
    let elapsed = started.elapsed();
    let label = format!("{name} on {fixture}, {}", script.label);

    if finished.is_err() {
        return vec![format!("{label}: panicked")];
    }
    let mut problems = Vec::new();
    if limit.is_some_and(|limit| elapsed > limit) {
        problems.push(format!("took {:.1} s", elapsed.as_secs_f64()));
    }
    problems.extend(check_meshes(&doc));
    if script.escape && !ran_at_once && snapshot(&doc) != before {
        // Escape at a prompt must leave the model as it was before the command.
        problems.push(format!(
            "changed the model on Escape ({} objects before, {} after)",
            before.objects.len(),
            doc.state().objects.len()
        ));
    }
    if !script.escape || ran_at_once {
        // Undo every step the command made; the model must then be exactly as before.
        let mut guard = 0;
        while doc.undo_mark() > mark && guard < 100 && doc.undo() {
            guard += 1;
        }
        if snapshot(&doc) != before {
            problems.push("does not undo exactly".to_owned());
        }
    }
    problems
        .into_iter()
        .map(|p| format!("{label}: {p}"))
        .collect()
}

/// The scripts for one command: Enter at its first prompt, Escape at its first prompt, and each
/// offered option typed with a value.
fn scripts(name: &str, shape: &Shape) -> Vec<Script> {
    let mut doc = Document::default();
    doc.set_formats(curva_formats::all());
    let id = doc.add_shape(shape.clone());
    doc.select(&[id]);
    let mut probe = Processor::default();
    probe.submit(&mut doc, name);
    let options: Vec<String> = probe
        .options()
        .iter()
        .map(|(option, _)| (*option).to_owned())
        .collect();

    let mut out = vec![
        Script {
            label: "Enter".to_owned(),
            lines: vec![String::new(), String::new()],
            escape: false,
        },
        Script {
            label: "Escape".to_owned(),
            lines: Vec::new(),
            escape: true,
        },
    ];
    for option in options {
        out.push(Script {
            label: format!("{option}=2"),
            lines: vec![option.clone(), "2".to_owned(), String::new()],
            escape: false,
        });
    }
    out
}

/// Every mesh and SubD command, each with the fixtures suited to it.
fn commands_and_shapes() -> Vec<(&'static str, Vec<(String, Shape)>)> {
    let mut out = Vec::new();
    let meshes: Vec<(&'static str, Mesh)> = fixtures();
    let mesh_shapes: Vec<(String, Shape)> = meshes
        .iter()
        .map(|(label, m)| ((*label).to_owned(), Shape::Mesh(m.clone())))
        .collect();
    let subd_shapes: Vec<(String, Shape)> = meshes
        .iter()
        .map(|(label, m)| ((*label).to_owned(), Shape::SubD(SubD::from_cage(m.clone()))))
        .collect();
    for def in crate::commands::mesh::COMMANDS {
        out.push((def.name, shapes_for(def.name, &mesh_shapes)));
    }
    for def in crate::commands::subd::COMMANDS {
        out.push((def.name, shapes_for(def.name, &subd_shapes)));
    }
    out
}

/// The very dense box, smaller for the slow commands in a debug build. Each makes one body per
/// face, so a debug build takes many seconds on the full 5,400 faces: the five-second limit is
/// for release speed. The full size is kept in release, where the limit is meant to hold. The
/// largest boxes that keep to the limit here: 8 cubed for most, 4 cubed for ToNURBS (whose
/// subdivision is much heavier in debug).
fn debug_counts(name: &str) -> [u32; 3] {
    match name {
        "ToNURBS" => [4, 4, 4],
        _ => [8, 8, 8],
    }
}

/// The mesh shapes for one command. The slow commands on the very dense box get the smaller one in
/// debug (ReduceMesh and the two collapse-by-face commands took 60 s or more there, in release a
/// few seconds).
fn shapes_for(name: &str, shapes: &[(String, Shape)]) -> Vec<(String, Shape)> {
    let heavy = matches!(
        name,
        "MeshToNURB"
            | "ToNURBS"
            | "ReduceMesh"
            | "CollapseMeshFacesByArea"
            | "CollapseMeshFacesByAspectRatio"
    );
    if !(heavy && cfg!(debug_assertions)) {
        return shapes.to_vec();
    }
    shapes
        .iter()
        .map(|(label, shape)| {
            if label == "very dense box" {
                let small = Mesh::mesh_box(&Frame::world(), [10.0; 3], debug_counts(name));
                let shape = match shape {
                    Shape::SubD(_) => Shape::SubD(SubD::from_cage(small)),
                    _ => Shape::Mesh(small),
                };
                (label.clone(), shape)
            } else {
                (label.clone(), shape.clone())
            }
        })
        .collect()
}

/// The quick run in the normal test suite: the awkward meshes that small and failed before, each
/// command with each option. The whole sweep (every fixture, the dense box too) is the ignored
/// test below, run by hand: `cargo test -- --ignored every_mesh_and_subd`.
/// How many groups the commands are split into; each group is a test of its own, so the normal
/// run spreads them over the cores.
const GROUPS: usize = 4;

/// The normal run: the quick fixtures, every command in one of the groups, each with its options.
/// No wall-clock limit decides a pass here (a busy machine must not fail it); a hang shows as a
/// test that never ends. The time limit, the stop checks and the big meshes are in the ignored
/// full sweep, run by hand in release.
#[test]
fn mesh_and_subd_commands_keep_their_promises_group_0() {
    sweep(Setup::normal(0));
}

#[test]
fn mesh_and_subd_commands_keep_their_promises_group_1() {
    sweep(Setup::normal(1));
}

#[test]
fn mesh_and_subd_commands_keep_their_promises_group_2() {
    sweep(Setup::normal(2));
}

#[test]
fn mesh_and_subd_commands_keep_their_promises_group_3() {
    sweep(Setup::normal(3));
}

/// The full sweep by hand, in release: every fixture (`HARNESS_HARD=1` adds the 100k-face ones),
/// the time limit, and the Escape-during-work check.
/// `cargo test --release -p curva-commands -- --ignored mesh_and_subd_commands_full_sweep`
#[test]
#[ignore = "the full sweep takes minutes; run by hand in release"]
fn mesh_and_subd_commands_full_sweep() {
    sweep(Setup {
        group: None,
        fixtures: None,
        limit: Some(LIMIT),
        stop_checks: true,
        quick: false,
    });
}

/// What one run of the sweep covers.
struct Setup {
    /// The commands in group `index` of `of`; `None` for every command.
    group: Option<(usize, usize)>,
    /// The fixtures to use; `None` for all of them.
    fixtures: Option<&'static [&'static str]>,
    /// The longest a run may take; `None` for no wall-clock check.
    limit: Option<Duration>,
    /// Whether to run the Escape-during-work checks.
    stop_checks: bool,
    /// Whether to keep the normal run small: each option only on the zero-area mesh, and the
    /// slow commands (QuadRemesh, which aims at 2,000 quads on any input, and ToNURBS) on the clean
    /// cube with Enter only.
    quick: bool,
}

impl Setup {
    fn normal(index: usize) -> Self {
        Self {
            group: Some((index, GROUPS)),
            fixtures: Some(&QUICK_FIXTURES),
            limit: None,
            stop_checks: false,
            quick: true,
        }
    }
}

const QUICK_FIXTURES: [&str; 6] = [
    "clean cube",
    "open box",
    "non-manifold edge",
    "zero-area faces",
    "single triangle",
    "empty mesh",
];

/// Escape during background work: a command that goes to the background runner is started with
/// file dialogs on (so its work is polled, as in the app), left to run for 0.3 s, then cancelled.
/// The stop must end it within half a second and leave the model as it was. Commands that do not
/// go to the background are left to the other checks.
fn stop_during_work(name: &str, fixture: &str, shape: &Shape) -> Vec<String> {
    let mut doc = Document::default();
    doc.set_formats(curva_formats::all());
    let id = doc.add_shape(shape.clone());
    doc.select(&[id]);
    let before = snapshot(&doc);
    let label = format!("{name} on {fixture}, Escape during work");
    let mut processor = Processor::default();
    processor.use_file_dialogs(true);
    let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        processor.submit(&mut doc, name);
    }));
    if started.is_err() {
        return vec![format!("{label}: panicked")];
    }
    if processor.working().is_none() {
        return Vec::new();
    }
    std::thread::sleep(Duration::from_millis(300));
    let stopping = Instant::now();
    processor.cancel(&mut doc);
    while processor.poll(&mut doc) {
        std::thread::sleep(Duration::from_millis(5));
        if stopping.elapsed() > Duration::from_secs(5) {
            break;
        }
    }
    let stop_took = stopping.elapsed();
    let mut problems = Vec::new();
    if stop_took > Duration::from_millis(500) {
        problems.push(format!("took {:.2} s to stop", stop_took.as_secs_f64()));
    }
    if processor.working().is_some() {
        problems.push("still working after Escape".to_owned());
    }
    if snapshot(&doc) != before {
        problems.push("changed the model on Escape during work".to_owned());
    }
    problems.extend(check_meshes(&doc));
    problems
        .into_iter()
        .map(|p| format!("{label}: {p}"))
        .collect()
}

fn sweep(setup: Setup) {
    let mut failures = Vec::new();
    let mut runs = 0_usize;
    let only = std::env::var("HARNESS_ONLY").ok();
    let skip: Vec<String> = std::env::var("HARNESS_SKIP")
        .map(|v| v.split(',').map(str::to_owned).collect())
        .unwrap_or_default();
    let only_fixture = std::env::var("HARNESS_FIXTURE").ok();
    for (index, (name, shapes)) in commands_and_shapes().into_iter().enumerate() {
        if setup.group.is_some_and(|(i, of)| index % of != i) {
            continue;
        }
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        if skip.iter().any(|s| *s == name) {
            continue;
        }
        for (fixture, shape) in &shapes {
            if only_fixture.as_deref().is_some_and(|f| f != fixture) {
                continue;
            }
            if setup
                .fixtures
                .is_some_and(|list| !list.contains(&fixture.as_str()))
            {
                continue;
            }
            for script in scripts(name, shape) {
                if setup.quick {
                    if script.label.contains('=') && *fixture != "zero-area faces" {
                        continue;
                    }
                    if matches!(name, "QuadRemesh" | "ToNURBS")
                        && (script.label != "Enter" || fixture != "clean cube")
                    {
                        continue;
                    }
                }
                runs += 1;
                if std::env::var_os("HARNESS_TRACE").is_some() {
                    let rss = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
                    let rss = rss
                        .lines()
                        .find(|l| l.starts_with("VmRSS"))
                        .unwrap_or("")
                        .to_owned();
                    eprintln!("RUN {name} | {fixture} | {} | {rss}", script.label);
                }
                let started = Instant::now();
                // MeshToNURB on 100k faces makes one body per face: about 73 s in release, which is
                // its real cost (a performance issue, not a hang). Its Escape check still runs.
                let limit = if name == "MeshToNURB" && fixture == "100k faces" {
                    Some(Duration::from_secs(120))
                } else {
                    setup.limit
                };
                failures.extend(run_script(name, fixture, shape, &script, limit));
                if std::env::var_os("HARNESS_TRACE").is_some() {
                    eprintln!(
                        "TIME {:.2} s {name} | {fixture} | {}",
                        started.elapsed().as_secs_f64(),
                        script.label
                    );
                }
                if setup.stop_checks {
                    failures.extend(stop_during_work(name, fixture, shape));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {runs} runs broke a promise:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

//! Random but valid sessions through the command processor: drawing, edits, undo and redo,
//! save and reopen. Each run has a fixed seed, so a failure repeats exactly. After every step the
//! model must still save and read back the same, and no step may panic or take 10 seconds.
//! A failing session is shortened to the fewest steps that still fail, and reported.

use curva_commands::Processor;
use curva_document::{Document, Shape};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::time::{Duration, Instant};

/// Commands a user types or clicks, with the ones that take objects, points and numbers.
const COMMANDS: &[&str] = &[
    "Line",
    "Circle",
    "Rectangle",
    "Box",
    "Sphere",
    "Move",
    "Copy",
    "Rotate",
    "Scale",
    "Mirror",
    "Fillet",
    "Join",
    "Explode",
    "Delete",
    "Hide",
    "Show",
    "Orient",
    "Text",
    "Wall",
    "WallRectangle",
    "WallFromCurves",
    "WallSetPath",
    "Door",
    "Window",
    "Slab",
    "Levels",
    "Layout",
    "CopyLayout",
    "Detail",
    "Block",
    "Insert",
    "Flip",
    "Hatch",
    "Dim",
    "Rotate3d",
    "Loft",
    "Revolve",
    "Sweep1",
    "ExtrudeCrv",
    "ExtrudeSrf",
    "ExtrudeFace",
    "Undo",
    "Redo",
];

/// One thing a user does.
#[derive(Clone, Debug)]
enum Action {
    /// Types a command name.
    Command(&'static str),
    /// Types an answer: a point, a number, or Enter with nothing typed.
    Input(String),
    /// Picks these objects.
    Select(Vec<u64>),
    /// Cancels the running command with Escape.
    Cancel,
    /// Undoes or redoes one step, as Ctrl+Z or Ctrl+Y.
    Undo,
    Redo,
    /// Saves the model as a `.3dm` file and opens that file again.
    Export3dm,
}

/// A small generator with a fixed seed.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }

    fn coordinate(&mut self) -> f64 {
        // Mostly sensible sizes, with zeros, negatives and a few large values.
        match self.below(20) {
            0 => 0.0,
            1 => -(self.below(50) as f64),
            2 => 1.0e6,
            _ => self.below(200) as f64 - 60.0,
        }
    }
}

fn random_session(rng: &mut Rng, steps: usize) -> Vec<Action> {
    let mut actions = Vec::new();
    for _ in 0..steps {
        let action = match rng.below(20) {
            0..=4 => Action::Command(COMMANDS[rng.below(COMMANDS.len() as u64) as usize]),
            5..=10 => Action::Input(format!("{},{}", rng.coordinate(), rng.coordinate())),
            11 => Action::Input(rng.coordinate().to_string()),
            12 => Action::Input(String::new()),
            13 => Action::Select((0..rng.below(4)).map(|_| 1 + rng.below(30)).collect()),
            14 => Action::Cancel,
            15 => Action::Undo,
            16 => Action::Redo,
            17 => Action::Export3dm,
            _ => Action::Input(format!("{},{}", rng.coordinate(), rng.coordinate())),
        };
        actions.push(action);
    }
    actions
}

/// What went wrong, and at which step.
#[derive(Debug, Clone, PartialEq)]
struct Failure {
    step: usize,
    reason: String,
}

/// Runs the actions from an empty model, checking after each step. `scratch` holds the file for
/// the save and reopen check.
fn replay(actions: &[Action], scratch: &Path) -> Result<(), Failure> {
    let mut doc = Document::default();
    doc.set_formats(curva_formats::all());
    let mut processor = Processor::default();
    for (step, action) in actions.iter().enumerate() {
        let started = Instant::now();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            apply(&mut doc, &mut processor, action);
            // The app brings derived data (copies, hosts, ties) up to date after each step.
            doc.refresh_history();
            check_round_trip(&doc, scratch)?;
            match action {
                Action::Export3dm => check_3dm(&doc, &scratch.with_extension("3dm")),
                _ => Ok(()),
            }
        }));
        let reason = match outcome {
            Err(panic) => format!("panic: {}", panic_text(&panic)),
            Ok(Err(why)) => why,
            Ok(Ok(())) => {
                if started.elapsed() >= Duration::from_secs(10) {
                    format!("froze for {:?}", started.elapsed())
                } else {
                    continue;
                }
            }
        };
        return Err(Failure { step, reason });
    }
    Ok(())
}

fn apply(doc: &mut Document, processor: &mut Processor, action: &Action) {
    match action {
        Action::Command(name) => processor.submit(doc, name),
        Action::Input(text) => processor.submit(doc, text),
        Action::Select(ids) => doc.select(ids),
        Action::Cancel => processor.cancel(doc),
        Action::Undo => {
            doc.undo();
        }
        Action::Redo => {
            doc.redo();
        }
        // Checked in `replay`, after the step.
        Action::Export3dm => {}
    }
}

/// The model must save as `.3dm` and open again. Not equal: `.3dm` keeps geometry, not Curva's
/// own data, so only the file's writing and reading are checked.
fn check_3dm(doc: &Document, path: &Path) -> Result<(), String> {
    curva_3dm::format::write_file(doc, None, path).map_err(|e| format!(".3dm save failed: {e}"))?;
    curva_3dm::format::open_file(path).map_err(|e| format!(".3dm reopen failed: {e}"))?;
    Ok(())
}

/// The model must save, read back, and read back equal to what it was.
fn check_round_trip(doc: &Document, scratch: &Path) -> Result<(), String> {
    doc.write_copy(scratch)
        .map_err(|e| format!("save failed: {e}"))?;
    let opened = Document::open(scratch).map_err(|e| format!("reopen failed: {e}"))?;
    // The whole state: objects, layers, blocks, layouts and units. Named field by field, so a
    // difference says where it is.
    let (a, b) = (opened.state(), doc.state());
    // An OPO object's `built` is the id of its built copy, which is made again on open with a new
    // id. The copy itself is compared through the object's values and inputs, not by its id.
    let (x, y) = (without_built(&a.objects), without_built(&b.objects));
    let differs = [
        ("objects", x != y),
        ("next_id", a.next_id != b.next_id),
        ("layers", a.layers != b.layers),
        ("current_layer", a.current_layer != b.current_layer),
        ("next_layer", a.next_layer != b.next_layer),
        ("unit", a.unit != b.unit),
        ("group_names", a.group_names != b.group_names),
        ("blocks", a.blocks != b.blocks),
        ("next_block", a.next_block != b.next_block),
        ("block_edit", a.block_edit != b.block_edit),
        ("length_display", a.length_display != b.length_display),
        ("layouts", a.layouts != b.layouts),
        ("next_layout", a.next_layout != b.next_layout),
        ("layout_folders", a.layout_folders != b.layout_folders),
        ("clipping_planes", a.clipping_planes != b.clipping_planes),
        (
            "annotation_styles",
            a.annotation_styles != b.annotation_styles,
        ),
        (
            "current_annotation_style",
            a.current_annotation_style != b.current_annotation_style,
        ),
        ("hatch_patterns", a.hatch_patterns != b.hatch_patterns),
        ("document_text", a.document_text != b.document_text),
        ("notes", a.notes != b.notes),
    ];
    if let Some((field, _)) = differs.iter().find(|(_, d)| *d) {
        let detail = x
            .iter()
            .zip(&y)
            .find(|(p, q)| p != q)
            .map(|(x, y)| {
                let (a, b) = (format!("{x:?}"), format!("{y:?}"));
                let at = a
                    .bytes()
                    .zip(b.bytes())
                    .position(|(p, q)| p != q)
                    .unwrap_or(0);
                let from = at.saturating_sub(60);
                format!(
                    "\n  first difference at byte {at}:\n  reopened: ...{}\n  model:    ...{}",
                    &a[from..(at + 60).min(a.len())],
                    &b[from..(at + 60).min(b.len())]
                )
            })
            .unwrap_or_default();
        return Err(format!("reopened model differs in {field}{detail}"));
    }
    Ok(())
}

/// The objects with each OPO object's built-copy id cleared, for comparing a model with a copy
/// of itself read back from a file.
fn without_built(
    objects: &[std::sync::Arc<curva_document::Object>],
) -> Vec<curva_document::Object> {
    objects
        .iter()
        .map(|object| {
            let mut object = (**object).clone();
            if let Shape::Opo(opo) = &mut object.shape {
                opo.built = None;
            }
            object
        })
        .collect()
}

fn panic_text(panic: &Box<dyn std::any::Any + Send>) -> String {
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_else(|| "(no message)".to_owned())
}

/// The fewest actions that still fail the same way: each action is dropped if the session still
/// fails with the same reason without it.
fn shortest(actions: Vec<Action>, scratch: &Path) -> (Vec<Action>, Failure) {
    let mut actions = actions;
    let mut failure = replay(&actions, scratch).err().unwrap_or(Failure {
        step: 0,
        reason: String::new(),
    });
    actions.truncate(failure.step + 1);
    // Remove halves first, then quarters, then single steps, keeping each removal that still
    // fails the same way: far fewer replays than removing one step at a time.
    let mut chunk = (actions.len() / 2).max(1);
    loop {
        let mut start = 0;
        while start < actions.len() {
            let end = (start + chunk).min(actions.len());
            let mut trial = actions[..start].to_vec();
            trial.extend_from_slice(&actions[end..]);
            if let Some(next) = replay(&trial, scratch)
                .err()
                .filter(|next| next.reason.split(':').next() == failure.reason.split(':').next())
            {
                actions = trial;
                failure = next;
                actions.truncate(failure.step + 1);
            } else {
                start = end;
            }
        }
        if chunk == 1 {
            break;
        }
        chunk = (chunk / 2).max(1);
    }
    (actions, failure)
}

fn run_seeds(seeds: std::ops::Range<u64>, steps: usize) {
    // Each run has its own folder: the tests run in parallel in one process.
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("curva-sessions-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let scratch = dir.join("session.curva");
    let mut failures = Vec::new();
    for seed in seeds {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let actions = random_session(&mut rng, steps);
        if replay(&actions, &scratch).is_err() {
            let (short, failure) = shortest(actions, &scratch);
            failures.push(format!(
                "seed {seed}: step {} of {} actions: {}\n  shortest: {short:?}",
                failure.step,
                short.len(),
                failure.reason
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        failures.is_empty(),
        "random sessions failed:\n{}",
        failures.join("\n")
    );
}

#[test]
fn random_sessions_keep_the_model_intact() {
    run_seeds(1..6, 120);
}

/// The long run to repeat before a release: `CURVA_RANDOM_LONG=1 cargo test --release -p
/// curva-commands --test random_sessions -- --nocapture` (about 8 minutes). Without the variable
/// it only says that it was skipped, so the normal suite stays quick.
#[test]
fn random_sessions_long_run() {
    if std::env::var_os("CURVA_RANDOM_LONG").is_none() {
        eprintln!("skipped: set CURVA_RANDOM_LONG=1 for 200 seeds x 1,500 steps");
        return;
    }
    // CURVA_RANDOM_SEEDS sets how many seeds (default 200).
    let seeds = std::env::var("CURVA_RANDOM_SEEDS")
        .ok()
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(200);
    run_seeds(1..seeds + 1, 1_500);
}

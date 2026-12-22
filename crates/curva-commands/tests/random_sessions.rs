//! Random but valid sessions through the command processor: drawing, edits, undo and redo,
//! save and reopen. Each run has a fixed seed, so a failure repeats exactly. After every step the
//! model must still save and read back the same, and no step may panic or take 10 seconds.
//! A failing session is shortened to the fewest steps that still fail, and reported.

use curva_commands::Processor;
use curva_document::Document;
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
            check_round_trip(&doc, scratch)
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
    }
}

/// The model must save, read back, and read back equal to what it was.
fn check_round_trip(doc: &Document, scratch: &Path) -> Result<(), String> {
    doc.write_copy(scratch)
        .map_err(|e| format!("save failed: {e}"))?;
    let opened = Document::open(scratch).map_err(|e| format!("reopen failed: {e}"))?;
    if opened.state().objects != doc.state().objects {
        return Err("reopened model differs from the model".to_owned());
    }
    Ok(())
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
    let mut i = actions.len();
    while i > 0 {
        i -= 1;
        let mut trial = actions.clone();
        trial.remove(i);
        if let Err(next) = replay(&trial, scratch) {
            if next.reason.split(':').next() == failure.reason.split(':').next() {
                actions = trial;
                failure = next;
                i = i.min(actions.len());
            }
        }
    }
    (actions, failure)
}

fn run_seeds(seeds: std::ops::Range<u64>, steps: usize) {
    let dir = std::env::temp_dir().join(format!("curva-sessions-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let scratch = dir.join("session.curva");
    let mut failures = Vec::new();
    for seed in seeds {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let actions = random_session(&mut rng, steps);
        eprintln!("seed {seed}: {steps} steps");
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

/// The long run to repeat before a release: `cargo test -- --ignored`.
#[test]
#[ignore]
fn random_sessions_long_run() {
    run_seeds(1..201, 1_500);
}

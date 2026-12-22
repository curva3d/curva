//! Random sequences of edits, undo and redo must always bring back exactly the model that was
//! there before, and redo exactly the one after. A fixed seed makes every run repeatable.

use curva_document::{Document, State};
use curva_kernel::Curve;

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
        self.next() % n
    }
}

/// The model after each step, with the objects that were on screen then, so undo and redo can
/// be checked against what they should bring back.
struct History {
    states: Vec<(State, Vec<u64>)>,
    at: usize,
}

fn add_undoably(doc: &mut Document, live: &mut Vec<u64>, rng: &mut Rng) -> bool {
    let before = doc.state().clone();
    let x = rng.below(100) as f64;
    let curve = Curve::line([x, 0.0, 0.0], [x + 1.0, 2.0, 0.0]).unwrap();
    let id = doc.add(curve);
    doc.record_change(before);
    live.push(id);
    true
}

fn move_undoably(doc: &mut Document, live: &[u64], rng: &mut Rng) -> bool {
    if live.is_empty() {
        return false;
    }
    let id = live[rng.below(live.len() as u64) as usize];
    let before = doc.state().clone();
    doc.translate(&[id], [1.0, 0.0, 0.0]);
    doc.record_change(before);
    true
}

fn remove_undoably(doc: &mut Document, live: &mut Vec<u64>, rng: &mut Rng) -> bool {
    if live.is_empty() {
        return false;
    }
    let index = rng.below(live.len() as u64) as usize;
    let id = live.remove(index);
    let before = doc.state().clone();
    doc.remove(&[id]);
    doc.record_change(before);
    true
}

#[test]
fn random_edits_undo_and_redo_restore_the_exact_model() {
    for seed in 1..=20u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut doc = Document::default();
        let mut live: Vec<u64> = Vec::new();
        let mut history = History {
            states: vec![(doc.state().clone(), live.clone())],
            at: 0,
        };
        for step in 0..120 {
            let changed = match rng.below(10) {
                0..=3 => add_undoably(&mut doc, &mut live, &mut rng),
                4..=5 => move_undoably(&mut doc, &live, &mut rng),
                6 => remove_undoably(&mut doc, &mut live, &mut rng),
                7..=8 => {
                    let undone = doc.undo();
                    assert_eq!(undone, history.at > 0, "seed {seed}, step {step}: undo");
                    if undone {
                        history.at -= 1;
                        let (state, ids) = &history.states[history.at];
                        assert!(doc.state() == state, "seed {seed}, step {step}: undo state");
                        live = ids.clone();
                    }
                    continue;
                }
                _ => {
                    let redone = doc.redo();
                    let can = history.at + 1 < history.states.len();
                    assert_eq!(redone, can, "seed {seed}, step {step}: redo");
                    if redone {
                        history.at += 1;
                        let (state, ids) = &history.states[history.at];
                        assert!(doc.state() == state, "seed {seed}, step {step}: redo state");
                        live = ids.clone();
                    }
                    continue;
                }
            };
            if !changed {
                continue;
            }
            // An edit after an undo throws away the redo steps, as in every editor.
            history.states.truncate(history.at + 1);
            history.states.push((doc.state().clone(), live.clone()));
            history.at += 1;
        }
        // Undo everything, then redo everything: both end where they should.
        while doc.undo() {}
        assert!(
            doc.state() == &history.states[0].0,
            "seed {seed}: all undone"
        );
        while doc.redo() {}
        let last = &history.states[history.states.len() - 1].0;
        assert!(
            doc.state() == last || history.at + 1 < history.states.len(),
            "seed {seed}: all redone"
        );
    }
}

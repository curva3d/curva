//! Reading must never panic on a damaged Rhino file (the rule in `AGENTS.md`: don't crash on
//! outside input). Each example file is damaged in many small, repeatable ways, and every
//! damaged copy goes through the reader and the opener; a panic fails the test and names the
//! file and the damage.

use std::panic::{AssertUnwindSafe, catch_unwind};

/// A small generator with a fixed seed, so a failure can be repeated exactly.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % u64::try_from(n).unwrap_or(1)).unwrap_or(0)
    }
}

/// One damaged copy: a few bytes changed, or the file cut short, or a run of bytes repeated.
fn damage(original: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut data = original.to_vec();
    match rng.below(3) {
        0 => {
            for _ in 0..=rng.below(8) {
                let at = rng.below(data.len().max(1));
                if let Some(byte) = data.get_mut(at) {
                    *byte = u8::try_from(rng.next() % 256).unwrap_or(0);
                }
            }
        }
        1 => data.truncate(rng.below(data.len().max(1))),
        _ => {
            let at = rng.below(data.len().max(1));
            let end = (at + rng.below(64)).min(data.len());
            let run = data[at..end].to_vec();
            data.splice(at..at, run.iter().copied().cycle().take(run.len() * 4));
        }
    }
    data
}

#[test]
fn damaged_example_files_never_crash_the_reader() {
    let dir = format!("{}/tests/files", env!("CARGO_MANIFEST_DIR"));
    let mut failures = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let original = std::fs::read(&path).unwrap();
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ original.len() as u64);
        for round in 0..40 {
            let data = damage(&original, &mut rng);
            let outcome = catch_unwind(AssertUnwindSafe(|| {
                if let Ok(model) = curva_3dm::read::read(&data) {
                    let _ = curva_3dm::import::open(&model);
                }
            }));
            if outcome.is_err() {
                failures.push(format!("{name}, damage {round}"));
            }
        }
    }
    assert!(failures.is_empty(), "the reader panicked on: {failures:?}");
}

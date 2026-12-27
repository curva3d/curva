//! Every option a command declares must be read by that command's own code. An option whose name
//! is declared in `options: vec![...]` but never used again in its file can be offered on the
//! command line and then do nothing. This is a source check, like the size check: it reads each
//! command file, leaves out its test module, and fails for any declared name that appears nowhere
//! else in the file. The names are constants (`FLIP`, `HEIGHT`), so a word match is enough.

use std::fs;
use std::path::{Path, PathBuf};

/// Declared names that are not read by name in their file, with why that is correct. A name in
/// this list is allowed to do nothing by name, because the command reads the answer another way.
const EXCEPTIONS: &[(&str, &str, &str)] = &[(
    "analyze/dir.rs",
    "FLIP",
    "Dir reads any option answer as Flip (`Answer::Option(_)` flips every curve), so the word \
     itself is not matched; the option is the only one the prompt offers.",
)];

fn command_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the commands folder can be read") {
        let path = entry.expect("a folder entry can be read").path();
        if path.is_dir() {
            command_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The source above the test module, where a file has one.
fn code(source: &str) -> &str {
    source.split("#[cfg(test)]").next().unwrap_or(source)
}

/// The option names declared in every `options: vec![...]` of `source`, across lines.
fn declared(source: &str) -> Vec<String> {
    const START: &str = "options: vec![";
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(at) = rest.find(START) {
        let after = &rest[at + START.len()..];
        let Some(end) = after.find(']') else { break };
        for word in after[..end].split(',').map(str::trim) {
            if !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            {
                names.push(word.to_owned());
            }
        }
        rest = &after[end..];
    }
    names
}

/// Whether `name` appears as a whole word in `line`.
fn has_word(line: &str, name: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    line.match_indices(name).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + name.len()..].chars().next();
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    })
}

/// Whether `name` is read somewhere in `source`, outside its declarations and imports.
fn is_read(source: &str, name: &str) -> bool {
    source.lines().any(|line| {
        let declaring = line.contains("options: vec![")
            || line.contains(&format!("const {name}"))
            || line.trim_start().starts_with("use ");
        !declaring && has_word(line, name)
    })
}

#[test]
fn every_declared_option_is_read_by_its_command() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
    let mut files = Vec::new();
    command_files(&root, &mut files);
    files.sort();

    let mut declared_total = 0;
    let mut unread = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).expect("a command file can be read");
        let text = code(&source);
        let names = declared(text);
        declared_total += names.len();
        let shown = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        for name in names {
            let excepted = EXCEPTIONS
                .iter()
                .any(|(path, word, _)| *path == shown && *word == name);
            if !excepted && !is_read(text, &name) {
                unread.push(format!("{shown}: option {name} is declared but never read"));
            }
        }
    }

    // A check that finds no options at all proves nothing, so the count itself is checked.
    assert!(
        declared_total > 20,
        "only {declared_total} options were found; the scan has lost its way"
    );
    assert!(
        unread.is_empty(),
        "options that do nothing, or add them to EXCEPTIONS with a reason:\n{}",
        unread.join("\n")
    );
}

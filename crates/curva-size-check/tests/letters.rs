//! No text of Curva's is garbled: a file saved as if its UTF-8 were Windows' old Western letters
//! turns every ellipsis, degree sign and dash into two or three wrong letters, which then show in
//! menus and messages. Windows PowerShell 5 does this when it reads a file and writes it back.

use std::path::{Path, PathBuf};

/// The files whose words people read: sources, message lists and documents.
fn texts(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if !matches!(name.as_str(), "vendor" | "target") {
                texts(&path, out);
            }
        } else if path
            .extension()
            .is_some_and(|e| e == "rs" || e == "txt" || e == "md")
        {
            out.push(path);
        }
    }
}

/// Whether `line` holds a letter that starts a garbled one, followed by a sign no word has there.
fn garbled(line: &str) -> bool {
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        let starts = matches!(letter, '\u{c2}' | '\u{c3}' | '\u{e2}');
        let sign = |next: &char| {
            matches!(
                next,
                '\u{80}'..='\u{bf}' | '\u{20ac}' | '\u{2020}' | '\u{2c6}'
            ) || matches!(
                next,
                '\u{2014}' | '\u{201a}' | '\u{201e}' | '\u{2026}' | '\u{2030}'
            )
        };
        if starts && letters.peek().is_some_and(sign) {
            return true;
        }
    }
    false
}

#[test]
fn garbled_letters_are_told_from_accents() {
    for bad in [
        "Print\u{e2}\u{20ac}\u{a6}",
        "30\u{c2}\u{b0}",
        "2 \u{c3}\u{2014} 3",
    ] {
        assert!(garbled(bad), "{bad}");
    }
    for good in [
        "Print\u{2026}",
        "30\u{b0}",
        "2 \u{d7} 3",
        "c\u{e2}mara",
        "\u{c2}ngulo",
    ] {
        assert!(!garbled(good), "{good}");
    }
}

#[test]
fn no_file_has_garbled_letters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for folder in ["crates", "docs", "status"] {
        texts(&root.join(folder), &mut files);
    }
    assert!(files.len() > 500, "only {} files found", files.len());
    let mut bad = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (at, line) in text.lines().enumerate().filter(|(_, line)| garbled(line)) {
            bad.push(format!("{}:{}: {}", file.display(), at + 1, line.trim()));
        }
    }
    assert!(
        bad.is_empty(),
        "saved with the wrong letters (use UTF-8 to read and to write):\n{}",
        bad.join("\n")
    );
}

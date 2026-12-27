//! A sweep over every fixture file in the repository: each one is opened, written to each other
//! format, and read back, and what came out is reported (object counts by kind, and the errors).
//! Run it by hand with `cargo test -p curva-formats --test fixture_sweep -- --ignored --nocapture`
//! (about three minutes). It fails on a panic, or on a file that was written and cannot be read
//! back, and prints the report: any change in the objects by kind is listed for reading, since
//! some formats keep less (see the per-format loss messages).

use curva_document::{Document, Shape};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const EXTENSIONS: [&str; 9] = [
    "3dm", "curva", "dxf", "dwg", "stp", "obj", "stl", "ifc", "ply",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn fixtures(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if !matches!(name, "target" | ".git" | "node_modules") {
                fixtures(&path, out);
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
        {
            out.push(path);
        }
    }
}

fn kinds(doc: &Document) -> BTreeMap<&'static str, usize> {
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    for o in &doc.state().objects {
        let kind = match &o.shape {
            Shape::Curve(_) => "curve",
            Shape::Body(_) => "body",
            Shape::Instance(_) => "instance",
            Shape::Annotation(a) => match a {
                curva_document::annotation::Annotation::Text(_) => "text",
                curva_document::annotation::Annotation::Dimension(_) => "dimension",
                curva_document::annotation::Annotation::Hatch(_) => "hatch",
                curva_document::annotation::Annotation::Leader(_) => "leader",
                _ => "annotation",
            },
            Shape::Mesh(_) => "mesh",
            Shape::SubD(_) => "subd",
            Shape::Opo(_) => "opo",
        };
        *counts.entry(kind).or_insert(0) += 1;
    }
    counts
}

fn open(path: &Path) -> Result<Document, String> {
    let formats = curva_formats::all();
    let format = formats.of(path).ok_or("no format")?;
    let opener = format.open.ok_or("the format does not open files")?;
    let (mut doc, _) = opener(path, "in", &curva_formats::new_document())?;
    doc.set_formats(curva_formats::all());
    Ok(doc)
}

fn write(doc: &mut Document, path: &Path) -> Result<(), String> {
    let formats = curva_formats::all();
    let format = formats.of(path).ok_or("no format")?;
    let written = if let Some(save) = format.save {
        save(doc, path, "out")
    } else {
        (format.export.ok_or("the format does not write files")?)(doc, None, path, "out")
    };
    written.map(|_| ())
}

#[test]
#[ignore = "about three minutes; run by hand, see the module note"]
fn every_fixture_opens_and_writes_to_every_format_and_back() {
    let mut files = Vec::new();
    fixtures(&repo_root(), &mut files);
    files.sort();
    let scratch = std::env::temp_dir().join(format!("curva-sweep-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let mut report = String::new();
    let mut failures = Vec::new();
    for file in &files {
        let rel = file.strip_prefix(repo_root()).unwrap_or(file).display();
        let source = match std::panic::catch_unwind(|| open(file)) {
            Ok(Ok(doc)) => doc,
            Ok(Err(error)) => {
                report.push_str(&format!("OPEN ERR {rel}: {error}\n"));
                continue;
            }
            Err(_) => {
                report.push_str(&format!("OPEN PANIC {rel}\n"));
                failures.push(format!("open panicked: {rel}"));
                continue;
            }
        };
        let before = kinds(&source);
        report.push_str(&format!("{rel}: {before:?}\n"));
        for ext in EXTENSIONS {
            let target = scratch.join(format!(
                "{}.{ext}",
                file.file_stem().unwrap().to_string_lossy()
            ));
            let mut doc = match std::panic::catch_unwind(|| open(file)) {
                Ok(Ok(doc)) => doc,
                _ => continue,
            };
            let written =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| write(&mut doc, &target)));
            match written {
                Ok(Ok(())) => {}
                Ok(Err(error)) => {
                    report.push_str(&format!("  -> {ext} WRITE ERR: {error}\n"));
                    continue;
                }
                Err(_) => {
                    report.push_str(&format!("  -> {ext} WRITE PANIC\n"));
                    failures.push(format!("write panicked: {rel} to {ext}"));
                    continue;
                }
            }
            match std::panic::catch_unwind(|| open(&target)) {
                Ok(Ok(back)) => {
                    let after = kinds(&back);
                    if after != before {
                        report.push_str(&format!("  -> {ext} KINDS {after:?}\n"));
                    } else {
                        report.push_str(&format!("  -> {ext} ok\n"));
                    }
                }
                // IFC and STEP are write-only here; the reader says so, and that is not a failure.
                Ok(Err(error)) if error == "the format does not open files" => {}
                Ok(Err(error)) => {
                    report.push_str(&format!("  -> {ext} READ BACK ERR: {error}\n"));
                    failures.push(format!(
                        "{rel} written to {ext} cannot be read back: {error}"
                    ));
                }
                Err(_) => {
                    report.push_str(&format!("  -> {ext} READ BACK PANIC\n"));
                    failures.push(format!("reading back {rel} from {ext} panicked"));
                }
            }
        }
    }
    std::fs::write(scratch.join("report.txt"), &report).unwrap();
    println!("{report}");
    println!("report: {}", scratch.join("report.txt").display());
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn annotation_detail_for_the_dimension_and_text_counts() {
    let files = [
        "crates/curva-3dm/tests/files/v7_rhino_logo_annotations.3dm",
        "crates/curva-3dm/tests/files/v5_annotation.3dm",
    ];
    for rel in files {
        let file = repo_root().join(rel);
        let source = open(&file).unwrap();
        println!("== {rel}");
        for o in &source.state().objects {
            match &o.shape {
                Shape::Annotation(curva_document::annotation::Annotation::Dimension(d)) => {
                    println!(
                        "source dimension {:?} style {} x {:?} y {:?} first {:?} second {:?}",
                        d.kind, d.style, d.x, d.y, d.first, d.second
                    )
                }
                Shape::Annotation(curva_document::annotation::Annotation::Text(t)) => {
                    println!("source text {:?}", t.content)
                }
                _ => {}
            }
        }
        let scratch = std::env::temp_dir().join(format!("curva-detail-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).unwrap();
        let target = scratch.join("detail.dxf");
        let mut doc = open(&file).unwrap();
        write(&mut doc, &target).unwrap();
        let back = open(&target).unwrap();
        for o in &back.state().objects {
            match &o.shape {
                Shape::Annotation(curva_document::annotation::Annotation::Text(t)) => {
                    println!("back text {:?}", t.content)
                }
                Shape::Curve(_) => {}
                other => {
                    let _ = other;
                }
            }
        }
        println!(
            "back curves: {}",
            back.state()
                .objects
                .iter()
                .filter(|o| matches!(o.shape, Shape::Curve(_)))
                .count()
        );
        println!(
            "source curves: {}",
            source
                .state()
                .objects
                .iter()
                .filter(|o| matches!(o.shape, Shape::Curve(_)))
                .count()
        );
    }
}

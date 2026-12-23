//! What Curva is started with: the words after its name that ask for a picture or a benchmark.

use crate::*;

/// The word after `flag` on the command line, if both are there.
pub(crate) fn flag_value<'a>(arguments: &'a [String], flag: &str) -> Option<&'a String> {
    arguments
        .iter()
        .position(|argument| argument == flag)
        .and_then(|index| arguments.get(index + 1))
}

/// `--picture <path>`: runs `--run`'s command lines and saves a picture to `path`, in `--style`
/// if given, of `--scene` if given, from `--view` if given.
pub(crate) fn picture_from_arguments(arguments: &[String], path: &str) -> Result<(), String> {
    let value = |flag: &str| flag_value(arguments, flag);
    let script = value("--run").map_or("", String::as_str);
    let style = match value("--style") {
        Some(name) => Some(
            curva_viewport::PictureStyle::named(name)
                .ok_or_else(|| format!("unknown style: {name}"))?,
        ),
        None => None,
    };
    let scene = value("--scene").and_then(|name| BenchmarkScene::named(name));
    // A standard view by name, any case: top, front, right or perspective.
    let view = value("--view").and_then(|name| {
        [
            StandardView::Top,
            StandardView::Front,
            StandardView::Right,
            StandardView::Perspective,
        ]
        .into_iter()
        .find(|view| view.key().eq_ignore_ascii_case(name))
    });
    picture(path, script, style, scene, view)
}

/// `--orbit-benchmark`: the scene to orbit, if asked for.
pub(crate) fn benchmark_from_arguments(arguments: &[String]) -> Option<BenchmarkScene> {
    let value = |flag: &str| flag_value(arguments, flag);
    arguments
        .iter()
        .any(|argument| argument == "--orbit-benchmark")
        .then(|| {
            let count = |flag: &str| value(flag).and_then(|n| n.parse().ok());
            // A named scene (`--scene medium`, `large` or `far`), with `--curves` and `--solids`
            // changing its counts if given.
            let scene = value("--scene")
                .and_then(|name| BenchmarkScene::named(name))
                .unwrap_or_default();
            BenchmarkScene {
                curves: count("--curves").unwrap_or(scene.curves),
                solids: count("--solids").unwrap_or(scene.solids),
                splines: count("--splines").unwrap_or(scene.splines),
                trees: count("--trees").unwrap_or(scene.trees),
                meshes: count("--meshes").unwrap_or(scene.meshes),
                select: arguments.iter().any(|argument| argument == "--select"),
                wireframe: arguments.iter().any(|argument| argument == "--wireframe"),
                occlusion: arguments.iter().any(|argument| argument == "--occlusion"),
                shadows: arguments.iter().any(|argument| argument == "--shadows"),
                ..scene
            }
        })
}

/// Whether a command-line argument is a file that Curva opens on its own (its format has an
/// opener), so that a double-click on it starts Curva with the model.
pub(crate) fn opens_at_start(argument: &str) -> bool {
    curva_formats::all()
        .of(std::path::Path::new(argument))
        .is_some_and(|format| format.open.is_some())
}

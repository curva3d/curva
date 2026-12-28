//! `--check house`: a small house drawn by its commands, and the main window with it in both
//! themes.

use super::*;
use curva_document::opo::OpoObject;

pub(super) fn house() -> Vec<Step> {
    let mut steps = vec![Step::Start, Step::Settle];
    let run = |steps: &mut Vec<Step>, lines: &[&'static str]| {
        steps.extend(lines.iter().map(|line| Step::Command(line)));
        steps.push(Step::Wait(3));
    };
    // The terrace, the floor, the walls round it and one between the rooms.
    run(
        &mut steps,
        &["slab", "-600,-3000", "9600,-3000", "9600,0", "-600,0"],
    );
    run(&mut steps, &["", ""]);
    run(
        &mut steps,
        &["wall", "0,0", "9000,0", "9000,6000", "0,6000", "0,0", ""],
    );
    run(&mut steps, &["wall", "5600,0", "5600,6000", ""]);
    for line in ["1300,0", "7300,0", "9000,3000", "1500,6000"] {
        run(&mut steps, &["window", line]);
    }
    run(&mut steps, &["door", "3900,0"]);
    // A flat roof that reaches out over the terrace.
    run(
        &mut steps,
        &[
            "slab",
            "-600,-1500,3290",
            "9600,-1500,3290",
            "9600,6600,3290",
            "-600,6600,3290",
        ],
    );
    run(&mut steps, &["", ""]);
    steps.extend([
        Step::Wait(SETTLE),
        Step::Check("H1 the house is whole", |c, _, _| {
            let kinds: Vec<String> = parts(c).map(|opo| opo.opo_type.clone()).collect();
            let count = |word: &str| kinds.iter().filter(|kind| kind.contains(word)).count();
            let found = [count("Wall"), count("window"), count("door"), count("Slab")];
            verdict(
                found[1..] == [4, 1, 2] && found[0] >= 2,
                format!("{kinds:?}"),
            )
        }),
        Step::Do("look at the house", |c, _, _| {
            c.doc.select(&[]);
            c.frame_all([-600.0, -3000.0, -300.0], [9600.0, 6600.0, 3300.0]);
            Ok("framed".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Wait(SETTLE),
        Step::Picture("house-dark.png"),
        Step::Do("the light theme", |c, _, _| {
            c.settings.theme = theme::ThemeChoice::Light;
            Ok("light".to_owned())
        }),
        Step::Wait(SETTLE),
        Step::Picture("house-light.png"),
    ]);
    steps
}

/// The walls, slabs, windows and doors.
fn parts(c: &Curva) -> impl Iterator<Item = &OpoObject> {
    let objects = c.doc.state().objects.iter();
    objects.filter_map(|object| c.doc.opo_object(object.id))
}

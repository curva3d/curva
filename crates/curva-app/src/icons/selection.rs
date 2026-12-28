//! Icons: selection.

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn selection_1(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "selall"
        | "selnone"
        | "selcrv"
        | "selsrf"
        | "selclosedpolysrf"
        | "selpt"
        | "selname"
        | "sellayer"
        | "seldup"
        | "sellast"
        | "selprev"
        | "invert"
        | "selwall"
        | "selslab"
        | "selbeam"
        | "selcolumn"
        | "seldoor"
        | "selstair"
        | "selwindowobject"
        | "onelayeroff"
        | "onelayeron"
        | "onelayerlock"
        | "setlayertoobject"
        | "selconnectedwalls"
        | "selcontaineddoors"
        | "selcontainedwindows" => {
            pen.pointer();
            selection_1_mark(pen, key);
        }
        "clash" => clash(pen),
        "clashnext" => {
            clash(pen);
            pen.arrow((4.0, 21.0), (19.0, 21.0));
        }
        "clashprevious" => {
            clash(pen);
            pen.arrow((19.0, 21.0), (4.0, 21.0));
        }
        _ => return false,
    }
    true
}

/// Draws the mark beside the pointer in the icons `selection_1` draws.
fn selection_1_mark(pen: &Pen<'_>, key: &str) {
    if matches!(
        key,
        "selwall"
            | "selslab"
            | "selbeam"
            | "selcolumn"
            | "seldoor"
            | "selstair"
            | "selwindowobject"
            | "onelayeroff"
            | "onelayeron"
            | "onelayerlock"
            | "setlayertoobject"
            | "selconnectedwalls"
            | "selcontaineddoors"
            | "selcontainedwindows"
    ) {
        return architecture_mark(pen, key);
    }
    match key {
        "selall" => pen.filled(
            &[(11.0, 11.0), (20.0, 11.0), (20.0, 20.0), (11.0, 20.0)],
            pen.ink,
        ),
        "selnone" => pen.dashed(
            &[
                (11.0, 11.0),
                (20.0, 11.0),
                (20.0, 20.0),
                (11.0, 20.0),
                (11.0, 11.0),
            ],
            1.0,
        ),
        "selcrv" => pen.cubic_in(
            (11.0, 20.0),
            (13.0, 11.0),
            (17.0, 20.0),
            (20.0, 11.0),
            pen.stroke(),
        ),
        "selsrf" => pen.path_in(
            &[(11.0, 19.0), (13.0, 12.0), (20.0, 12.0), (18.0, 19.0)],
            true,
            pen.stroke(),
        ),
        "selclosedpolysrf" => pen.cube(11.5, 11.0, 6.0),
        "selpt" => pen.dot(16.0, 16.0),
        "selname" | "sellayer" | "seldup" | "sellast" | "selprev" => selection_1_named(pen, key),
        _ => {
            pen.rect(11.0, 11.0, 9.0, 9.0);
            pen.filled(&[(11.0, 11.0), (20.0, 11.0), (11.0, 20.0)], pen.ink);
        }
    }
}

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn selection_2(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "selfilter" | "selfiltertoggle" => {
            let funnel = [
                (3.0, 4.0),
                (19.0, 4.0),
                (13.0, 11.0),
                (13.0, 18.0),
                (9.0, 16.0),
                (9.0, 11.0),
            ];
            pen.path(&funnel, true);
            if key == "selfiltertoggle" {
                pen.line_in((3.0, 19.0), (19.0, 3.0), pen.stroke());
            }
        }
        "selline" | "selpolyline" | "selcircle" | "selarc" | "selclosedcrv" | "selopencrv" => {
            pen.pointer();
            let accent = pen.stroke();
            match key {
                "selline" => pen.line_in((11.0, 20.0), (20.0, 11.0), accent),
                "selpolyline" => pen.path_in(
                    &[(11.0, 20.0), (13.0, 13.0), (17.0, 18.0), (20.0, 11.0)],
                    false,
                    accent,
                ),
                "selcircle" => pen.path_in(
                    &pen.arc_points((11.0, 11.0, 9.0, 9.0), 0.0, 360.0),
                    true,
                    accent,
                ),
                "selarc" => pen.path_in(
                    &pen.arc_points((11.0, 11.0, 9.0, 9.0), 0.0, 180.0),
                    false,
                    accent,
                ),
                "selclosedcrv" => pen.path_in(
                    &[(11.0, 18.0), (13.0, 11.0), (20.0, 13.0), (18.0, 20.0)],
                    true,
                    accent,
                ),
                _ => pen.cubic_in(
                    (11.0, 20.0),
                    (12.0, 11.0),
                    (19.0, 21.0),
                    (20.0, 11.0),
                    accent,
                ),
            }
        }
        "selcolor" => {
            pen.pointer();
            pen.filled(
                &[(13.0, 13.0), (19.0, 13.0), (19.0, 19.0), (13.0, 19.0)],
                pen.stroke().color,
            );
        }
        "selectsamewalls" => {
            pen.pointer();
            for y in [8.0, 13.0, 18.0] {
                pen.line_in((4.0, y), (18.0, y), pen.stroke());
            }
        }
        _ => return false,
    }
    true
}

/// Polysurfaces and surfaces by what Rhino 8 sorts them by (#851): an open box, a trimmed face
/// over its whole surface, an untrimmed one with its lines, and a small object or a short curve.
pub(super) fn selection_4(pen: &Pen<'_>, key: &str) -> bool {
    if !matches!(
        key,
        "selopenpolysrf" | "seltrimmedsrf" | "seluntrimmedsrf" | "selsmall" | "selshortcrv"
    ) {
        return false;
    }
    pen.pointer();
    let accent = pen.stroke();
    let sheet = [(11.0, 19.0), (13.0, 12.0), (20.0, 12.0), (18.0, 19.0)];
    match key {
        "selopenpolysrf" => {
            pen.rect(11.5, 13.4, 6.0, 6.0);
            pen.path(
                &[(17.5, 19.4), (19.9, 17.0), (19.9, 11.0), (17.5, 13.4)],
                false,
            );
            pen.line((11.5, 13.4), (13.9, 11.0));
            pen.dashed_in(&[(13.9, 11.0), (19.9, 11.0)], accent);
        }
        "seltrimmedsrf" => {
            pen.dashed(&sheet, 1.0);
            pen.path_in(
                &pen.arc_points((13.0, 13.0, 5.5, 5.0), 0.0, 360.0),
                true,
                accent,
            );
        }
        "seluntrimmedsrf" => {
            pen.path_in(&sheet, true, accent);
            pen.line((14.5, 19.0), (16.5, 12.0));
            pen.line((12.0, 15.5), (19.0, 15.5));
        }
        "selsmall" => {
            pen.dashed(
                &[
                    (11.0, 11.0),
                    (20.0, 11.0),
                    (20.0, 20.0),
                    (11.0, 20.0),
                    (11.0, 11.0),
                ],
                1.0,
            );
            pen.filled(
                &[(14.5, 14.5), (16.5, 14.5), (16.5, 16.5), (14.5, 16.5)],
                pen.ink,
            );
        }
        _ => {
            pen.line_in((13.0, 18.0), (18.0, 13.0), accent);
            pen.line((11.6, 16.6), (14.4, 19.4));
            pen.line((16.6, 11.6), (19.4, 14.4));
        }
    }
    true
}

/// Annotation, clipping planes and block instances, each a kind of its own in Rhino 8 (#851).
pub(super) fn selection_5(pen: &Pen<'_>, key: &str) -> bool {
    if !matches!(
        key,
        "seldim"
            | "seltext"
            | "selleader"
            | "selhatch"
            | "seldot"
            | "selclippingplane"
            | "selblockinstance"
            | "selguides"
    ) {
        return false;
    }
    pen.pointer();
    let accent = pen.stroke();
    match key {
        "seldim" => {
            pen.line((12.0, 19.0), (12.0, 13.0));
            pen.line((20.0, 19.0), (20.0, 13.0));
            pen.line_in((12.0, 15.0), (20.0, 15.0), accent);
            pen.arrow_head((12.0, 15.0), (20.0, 15.0), accent);
            pen.arrow_head((20.0, 15.0), (12.0, 15.0), accent);
        }
        "seltext" => {
            pen.line_in((12.0, 12.0), (20.0, 12.0), accent);
            pen.line_in((16.0, 12.0), (16.0, 20.0), accent);
        }
        "selguides" => {
            pen.dashed_in(&[(11.0, 16.0), (20.0, 16.0)], accent);
            pen.line_in((11.0, 12.0), (20.0, 12.0), accent);
        }
        "selleader" => {
            pen.line((17.0, 12.0), (20.0, 12.0));
            pen.line_in((17.0, 12.0), (12.0, 19.0), accent);
            pen.arrow_head((12.0, 19.0), (17.0, 12.0), accent);
        }
        "selhatch" => {
            pen.rect(11.0, 11.0, 9.0, 9.0);
            for (a, b) in [
                ((11.0, 15.5), (15.5, 11.0)),
                ((11.0, 20.0), (20.0, 11.0)),
                ((15.5, 20.0), (20.0, 15.5)),
            ] {
                pen.line_in(a, b, accent);
            }
        }
        "seldot" => pen.filled(
            &[(12.0, 13.0), (20.0, 13.0), (20.0, 18.0), (12.0, 18.0)],
            pen.ink,
        ),
        "selclippingplane" => {
            pen.path(
                &[(11.0, 20.0), (13.0, 15.0), (20.0, 15.0), (18.0, 20.0)],
                true,
            );
            pen.line_in((15.5, 17.5), (15.5, 11.0), accent);
            pen.arrow_head((15.5, 11.0), (15.5, 17.5), accent);
        }
        _ => {
            pen.rect(12.0, 11.0, 8.0, 8.0);
            pen.dot(12.0, 19.0);
        }
    }
    true
}

/// Flat curves and surfaces, and curves crossing themselves (#851): a curve lying on a sheet, a
/// sheet with its normal square to it, and a loop with its crossing ringed.
pub(super) fn selection_6(pen: &Pen<'_>, key: &str) -> bool {
    if !matches!(
        key,
        "selplanarcrv" | "selplanarsrf" | "selselfintersectingcrv"
    ) {
        return false;
    }
    pen.pointer();
    let accent = pen.stroke();
    let sheet = [(11.0, 20.0), (13.0, 15.0), (20.0, 15.0), (18.0, 20.0)];
    match key {
        "selplanarcrv" => {
            pen.dashed(&[sheet[0], sheet[1], sheet[2], sheet[3], sheet[0]], 1.0);
            pen.cubic_in(
                (12.5, 19.0),
                (14.0, 14.5),
                (16.0, 20.5),
                (18.5, 16.0),
                accent,
            );
        }
        "selplanarsrf" => {
            pen.path_in(&sheet, true, accent);
            pen.line((15.5, 17.5), (15.5, 11.0));
            pen.path(&[(15.5, 15.8), (17.0, 15.8), (17.0, 17.5)], false);
        }
        _ => {
            pen.cubic_in(
                (11.0, 19.5),
                (16.0, 16.0),
                (20.0, 10.0),
                (15.5, 10.0),
                accent,
            );
            pen.cubic_in(
                (15.5, 10.0),
                (11.0, 10.0),
                (15.0, 16.0),
                (20.0, 19.5),
                accent,
            );
            pen.ring(15.5, 15.3);
        }
    }
    true
}

/// Surfaces by their faces: two faces joined, a closed one, an open one (#679); a mesh by its
/// triangles (#851).
pub(super) fn selection_3(pen: &Pen<'_>, key: &str) -> bool {
    if !matches!(
        key,
        "selpolysrf"
            | "selclosedsrf"
            | "selopensrf"
            | "selmesh"
            | "selopenmesh"
            | "selclosedmesh"
            | "selsubd"
    ) {
        return false;
    }
    pen.pointer();
    let accent = pen.stroke();
    match key {
        "selpolysrf" => {
            pen.path_in(
                &[(11.0, 19.0), (12.5, 12.0), (16.5, 12.0), (15.0, 19.0)],
                true,
                accent,
            );
            pen.path_in(
                &[(16.5, 12.0), (20.0, 14.0), (19.0, 20.0), (15.0, 19.0)],
                true,
                accent,
            );
        }
        "selmesh" => {
            pen.path_in(&[(11.0, 19.0), (11.0, 12.0), (16.0, 12.0)], true, accent);
            pen.path_in(&[(11.0, 19.0), (16.0, 12.0), (19.0, 19.0)], true, accent);
            pen.path_in(&[(16.0, 12.0), (20.0, 14.0), (19.0, 19.0)], true, accent);
        }
        "selopenmesh" => {
            pen.path_in(&[(11.0, 19.0), (11.0, 12.0), (16.0, 12.0)], true, accent);
            pen.path_in(&[(16.0, 12.0), (20.0, 14.0), (19.0, 19.0)], false, accent);
        }
        "selclosedmesh" => pen.cube(11.5, 11.0, 6.0),
        "selsubd" => {
            pen.cubic_in((11.0, 16.0), (11.0, 9.0), (20.0, 9.0), (20.0, 16.0), accent);
            pen.cubic_in(
                (20.0, 16.0),
                (20.0, 23.0),
                (11.0, 23.0),
                (11.0, 16.0),
                accent,
            );
        }
        "selclosedsrf" => pen.path_in(
            &pen.arc_points((11.0, 11.0, 9.0, 9.0), 0.0, 360.0),
            true,
            accent,
        ),
        _ => pen.path_in(
            &[(11.0, 19.0), (13.0, 12.0), (20.0, 12.0), (18.0, 19.0)],
            false,
            accent,
        ),
    }
    true
}

/// Selections by what objects share: every copy, a linetype, history, an id, a group; and the
/// curves chained to one (#851).
pub(super) fn selection_7(pen: &Pen<'_>, key: &str) -> bool {
    if !matches!(
        key,
        "seldupall" | "sellinetype" | "selobjectswithhistory" | "selid" | "selgroup" | "selchain"
    ) {
        return false;
    }
    pen.pointer();
    let accent = pen.stroke();
    match key {
        "selchain" => {
            // A line, an arc and a line, each going straight on from the one before.
            pen.line_in((10.5, 20.0), (13.0, 15.0), accent);
            pen.quad_in((13.0, 15.0), (15.5, 10.0), (18.0, 15.0), accent);
            pen.line_in((18.0, 15.0), (20.5, 20.0), accent);
            pen.dot(13.0, 15.0);
            pen.dot(18.0, 15.0);
        }
        "seldupall" => {
            pen.path_in(
                &[(11.0, 11.0), (17.0, 11.0), (17.0, 17.0), (11.0, 17.0)],
                true,
                accent,
            );
            pen.path_in(
                &[(13.5, 13.5), (19.5, 13.5), (19.5, 19.5), (13.5, 19.5)],
                true,
                accent,
            );
        }
        "sellinetype" => {
            pen.dashed_in(&[(11.0, 12.5), (20.0, 12.5)], accent);
            pen.line((11.0, 16.0), (20.0, 16.0));
            pen.dashed_in(&[(11.0, 19.5), (20.0, 19.5)], accent);
        }
        "selobjectswithhistory" => {
            pen.line((11.0, 20.0), (14.0, 14.0));
            pen.arrow((14.5, 17.5), (17.0, 15.0));
            pen.path_in(
                &[(15.0, 13.0), (17.0, 10.5), (20.5, 10.5), (18.5, 13.0)],
                true,
                accent,
            );
        }
        "selgroup" => {
            pen.rect(12.0, 12.0, 3.5, 3.5);
            pen.ellipse((16.0, 15.5, 3.5, 3.5));
            pen.path_in(
                &[(10.5, 10.5), (20.5, 10.5), (20.5, 20.5), (10.5, 20.5)],
                true,
                accent,
            );
        }
        _ => {
            for x in [14.0, 17.5] {
                pen.line_in((x, 11.0), (x - 1.0, 20.0), accent);
            }
            for y in [14.0, 17.5] {
                pen.line_in((11.5, y), (20.0, y), accent);
            }
        }
    }
    true
}

/// Selections by a box: a window drawn solid, a crossing box dashed, as Rhino draws them, the
/// whole view, and a closed curve as the boundary (#851).
pub(super) fn selection_8(pen: &Pen<'_>, key: &str) -> bool {
    if !matches!(
        key,
        "selwindow" | "selcrossing" | "selvisible" | "selboundary"
    ) {
        return false;
    }
    pen.pointer();
    let accent = pen.stroke();
    let corners = [
        (10.5, 10.5),
        (20.5, 10.5),
        (20.5, 20.5),
        (10.5, 20.5),
        (10.5, 10.5),
    ];
    match key {
        "selwindow" => {
            pen.path_in(&corners[..4], true, accent);
            pen.line((13.0, 17.0), (18.0, 13.5));
        }
        "selcrossing" => {
            pen.dashed_in(&corners, accent);
            pen.line((8.0, 18.5), (16.0, 14.0));
        }
        "selboundary" => {
            // A closed curve, with what lies inside it.
            pen.cubic_in((10.0, 14.0), (10.0, 8.5), (17.0, 7.0), (20.5, 10.5), accent);
            pen.cubic_in(
                (20.5, 10.5),
                (24.0, 14.0),
                (21.0, 21.0),
                (15.5, 20.5),
                accent,
            );
            pen.cubic_in(
                (15.5, 20.5),
                (11.0, 20.0),
                (10.0, 18.0),
                (10.0, 14.0),
                accent,
            );
            pen.line((13.5, 16.5), (18.0, 13.0));
        }
        _ => {
            // The view's frame, with what shows in it.
            pen.path_in(
                &[
                    (2.0, 15.0),
                    (2.0, 20.5),
                    (20.5, 20.5),
                    (20.5, 2.0),
                    (12.5, 2.0),
                ],
                false,
                accent,
            );
            pen.line((12.0, 17.5), (18.0, 12.0));
            pen.dot(15.0, 8.0);
        }
    }
    true
}

/// Two overlapping squares with their shared part filled: a clash, centred on (11, 11).
fn clash(pen: &Pen<'_>) {
    pen.path(&[(4.0, 4.0), (14.0, 4.0), (14.0, 14.0), (4.0, 14.0)], true);
    pen.path(&[(8.0, 8.0), (18.0, 8.0), (18.0, 18.0), (8.0, 18.0)], true);
    pen.filled(
        &[(8.0, 8.0), (14.0, 8.0), (14.0, 14.0), (8.0, 14.0)],
        pen.ink,
    );
}

/// Draws the icons of the architecture selections and the one-layer and layer commands.
fn architecture_mark(pen: &Pen<'_>, key: &str) {
    match key {
        "selwall" => pen.filled(
            &[(11.0, 11.0), (20.0, 11.0), (20.0, 14.0), (11.0, 14.0)],
            pen.ink,
        ),
        "selconnectedwalls" => pen.filled(
            &[
                (11.0, 11.0),
                (20.0, 11.0),
                (20.0, 14.0),
                (14.0, 14.0),
                (14.0, 20.0),
                (11.0, 20.0),
            ],
            pen.ink,
        ),
        "selslab" => pen.filled(
            &[(11.0, 15.0), (20.0, 15.0), (20.0, 20.0), (11.0, 20.0)],
            pen.ink,
        ),
        "selbeam" => pen.filled(
            &[(14.0, 11.0), (17.0, 11.0), (17.0, 20.0), (14.0, 20.0)],
            pen.ink,
        ),
        "selcolumn" => pen.filled(
            &[(12.0, 12.0), (19.0, 12.0), (19.0, 19.0), (12.0, 19.0)],
            pen.ink,
        ),
        "seldoor" | "selcontaineddoors" => pen.dashed(
            &[
                (11.0, 11.0),
                (20.0, 11.0),
                (20.0, 20.0),
                (11.0, 20.0),
                (11.0, 11.0),
            ],
            1.0,
        ),
        "selstair" => pen.path(
            &[
                (11.0, 20.0),
                (11.0, 17.0),
                (14.0, 17.0),
                (14.0, 14.0),
                (17.0, 14.0),
                (17.0, 11.0),
                (20.0, 11.0),
            ],
            false,
        ),
        "selwindowobject" | "selcontainedwindows" => pen.dashed(
            &[
                (11.0, 14.0),
                (20.0, 14.0),
                (20.0, 17.0),
                (11.0, 17.0),
                (11.0, 14.0),
            ],
            1.0,
        ),
        "onelayeroff" => pen.line((11.0, 11.0), (20.0, 20.0)),
        "onelayeron" => pen.dot(15.5, 15.5),
        "onelayerlock" => pen.filled(
            &[(12.0, 15.0), (19.0, 15.0), (19.0, 20.0), (12.0, 20.0)],
            pen.ink,
        ),
        "setlayertoobject" => pen.arrow((11.0, 15.5), (20.0, 15.5)),
        _ => {}
    }
}

/// Draws the icons of the selections that name, layer, duplicate or recall.
fn selection_1_named(pen: &Pen<'_>, key: &str) {
    match key {
        "selname" => {
            pen.path_in(
                &[
                    (11.0, 13.0),
                    (17.0, 13.0),
                    (20.0, 16.0),
                    (17.0, 19.0),
                    (11.0, 19.0),
                ],
                true,
                pen.stroke(),
            );
        }
        "sellayer" => {
            for y in [12.0, 15.0, 18.0] {
                pen.path_in(
                    &[(11.0, y), (15.5, y + 2.0), (20.0, y)],
                    false,
                    pen.stroke(),
                );
            }
        }
        "seldup" => {
            pen.rect(11.0, 11.0, 6.0, 6.0);
            pen.path_in(
                &[(13.0, 13.0), (19.0, 13.0), (19.0, 19.0), (13.0, 19.0)],
                true,
                pen.stroke(),
            );
        }
        "sellast" => {
            pen.arc((11.0, 11.0, 9.0, 9.0), 90.0, 300.0);
            pen.line_in((15.5, 15.5), (15.5, 12.5), pen.stroke());
        }
        "selprev" => {
            pen.arc_in((11.0, 11.0, 9.0, 9.0), 0.0, 220.0, pen.stroke());
            pen.arrow_head((11.6, 17.6), (11.2, 14.5), pen.stroke());
        }
        _ => {}
    }
}

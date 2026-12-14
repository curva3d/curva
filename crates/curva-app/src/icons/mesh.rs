//! Icons: mesh and SubD commands (the mesh stream's own file).

use super::*;

/// Draws the icon `key` (a command name in lower case) if it is one of these; returns whether it was.
pub(super) fn mesh_1(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "mesh" => {
            // A sphere's outline, faceted: a ring of flat sides with lines across to the middle.
            let points: Vec<(f32, f32)> = (0..8)
                .map(|k| {
                    let a = std::f32::consts::TAU * k as f32 / 8.0;
                    (11.0 + 8.0 * a.cos(), 11.0 + 8.0 * a.sin())
                })
                .collect();
            for k in 0..8 {
                pen.line(points[k], points[(k + 1) % 8]);
            }
            for k in [0, 2, 4, 6] {
                pen.line(points[k], (11.0, 11.0));
            }
            pen.dot(11.0, 11.0);
        }
        "meshplane" => grid(pen, (3.0, 5.0), (19.0, 17.0), 4),
        "meshbox" => {
            // A box's front face as a grid, its top and side drawn back.
            grid(pen, (3.0, 8.0), (14.0, 19.0), 3);
            pen.line((3.0, 8.0), (8.0, 3.0));
            pen.line((14.0, 8.0), (19.0, 3.0));
            pen.line((8.0, 3.0), (19.0, 3.0));
            pen.line((14.0, 19.0), (19.0, 14.0));
            pen.line((19.0, 3.0), (19.0, 14.0));
        }
        "meshsphere" | "meshtorus" => {
            if key == "meshsphere" {
                pen.ellipse((3.0, 3.0, 16.0, 16.0));
                pen.ellipse((7.0, 3.0, 8.0, 16.0));
                pen.ellipse((3.0, 8.0, 16.0, 6.0));
            } else {
                pen.ellipse((2.0, 5.0, 18.0, 12.0));
                pen.ellipse((7.0, 9.0, 8.0, 4.0));
                pen.line((2.0, 11.0), (7.0, 11.0));
                pen.line((15.0, 11.0), (20.0, 11.0));
                pen.line((11.0, 5.0), (11.0, 9.0));
                pen.line((11.0, 13.0), (11.0, 17.0));
            }
        }
        "meshellipsoid" => {
            pen.ellipse((2.0, 5.0, 18.0, 12.0));
            pen.ellipse((7.0, 5.0, 8.0, 12.0));
            pen.line((2.0, 11.0), (20.0, 11.0));
        }
        "meshtruncatedcone" => {
            pen.ellipse((3.0, 15.0, 16.0, 5.0));
            pen.ellipse((7.0, 3.0, 8.0, 3.0));
            for (top, bottom) in [(7.0, 3.0), (11.0, 11.0), (15.0, 19.0)] {
                pen.line((top, 4.5), (bottom, 17.5));
            }
        }
        "meshcylinder" | "meshcone" => {
            pen.ellipse((4.0, 15.0, 14.0, 5.0));
            let top = if key == "meshcylinder" {
                pen.ellipse((4.0, 2.0, 14.0, 5.0));
                [(4.0, 4.5), (11.0, 2.0), (18.0, 4.5), (11.0, 7.0)]
            } else {
                [(11.0, 3.0); 4]
            };
            for (k, bottom) in [(4.0, 17.5), (11.0, 15.0), (18.0, 17.5), (11.0, 20.0)]
                .into_iter()
                .enumerate()
            {
                pen.line(top[k], bottom);
            }
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` if it is one of the mesh checks and repairs; returns whether it was.
pub(super) fn mesh_2(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "check" => {
            grid(pen, (2.0, 2.0), (14.0, 14.0), 3);
            pen.path_in(
                &[(10.0, 15.0), (13.5, 19.0), (20.0, 10.0)],
                false,
                pen.accent(),
            );
        }
        "meshrepair" | "culldegeneratemeshfaces" => {
            grid(pen, (2.0, 2.0), (14.0, 14.0), 3);
            pen.line_in((12.0, 20.0), (20.0, 12.0), pen.accent());
            if key == "meshrepair" {
                pen.line_in((14.0, 12.0), (20.0, 18.0), pen.accent());
            }
        }
        "unifymeshnormals" | "rebuildmeshnormals" => {
            pen.line((2.0, 16.0), (20.0, 16.0));
            for x in [5.0, 11.0, 17.0] {
                pen.line_in((x, 16.0), (x, 6.0), pen.accent());
                pen.line((x - 2.0, 8.0), (x, 6.0));
                pen.line((x + 2.0, 8.0), (x, 6.0));
            }
            if key == "rebuildmeshnormals" {
                pen.dot(11.0, 19.0);
            }
        }
        "fillmeshhole" => {
            // One hole filled, its two triangles drawn.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 3);
            pen.path_in(
                &[(8.0, 8.0), (14.0, 8.0), (14.0, 14.0), (8.0, 14.0)],
                true,
                pen.accent(),
            );
            pen.line_in((8.0, 14.0), (14.0, 8.0), pen.accent());
        }
        "fillmeshholes" => {
            grid(pen, (2.0, 2.0), (20.0, 20.0), 3);
            pen.path_in(
                &[(8.0, 8.0), (14.0, 8.0), (14.0, 14.0), (8.0, 14.0)],
                true,
                pen.accent(),
            );
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` if it is one of the commands that change a mesh's faces; returns whether
/// it was.
pub(super) fn mesh_3(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "reducemesh" => {
            grid(pen, (2.0, 6.0), (10.0, 14.0), 4);
            pen.path_in(&[(11.0, 10.0), (13.0, 10.0)], false, pen.accent());
            grid(pen, (14.0, 6.0), (20.0, 14.0), 1);
        }
        "triangulatemesh" | "quadrangulatemesh" => {
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            if key == "triangulatemesh" {
                pen.line_in((2.0, 11.0), (11.0, 2.0), pen.accent());
                pen.line_in((11.0, 11.0), (20.0, 2.0), pen.accent());
                pen.line_in((2.0, 20.0), (11.0, 11.0), pen.accent());
                pen.line_in((11.0, 20.0), (20.0, 11.0), pen.accent());
            } else {
                pen.path_in(
                    &[(2.0, 2.0), (20.0, 2.0), (20.0, 20.0), (2.0, 20.0)],
                    true,
                    pen.accent(),
                );
            }
        }
        "extractmeshfaces" | "extractmeshfacesbyarea" | "extractduplicatemeshfaces" => {
            grid(pen, (2.0, 2.0), (14.0, 14.0), 3);
            pen.path_in(
                &[(14.0, 14.0), (20.0, 14.0), (20.0, 20.0), (14.0, 20.0)],
                true,
                pen.accent(),
            );
        }
        "extractconnectedmeshfaces" => {
            // Three faces joined edge to edge, taken off the grid together.
            grid(pen, (2.0, 2.0), (14.0, 14.0), 3);
            pen.path_in(
                &[
                    (14.0, 8.0),
                    (20.0, 8.0),
                    (20.0, 20.0),
                    (8.0, 20.0),
                    (8.0, 14.0),
                    (14.0, 14.0),
                ],
                true,
                pen.accent(),
            );
            pen.line_in((14.0, 14.0), (20.0, 14.0), pen.accent());
            pen.line_in((14.0, 14.0), (14.0, 20.0), pen.accent());
        }
        "extractmeshedges" => {
            grid(pen, (2.0, 2.0), (14.0, 14.0), 3);
            pen.path_in(
                &[(14.0, 14.0), (20.0, 8.0), (20.0, 20.0)],
                false,
                pen.accent(),
            );
        }
        "meshtonurb" => {
            grid(pen, (2.0, 2.0), (10.0, 20.0), 2);
            pen.path_in(
                &[(12.0, 20.0), (14.0, 12.0), (17.0, 6.0), (20.0, 2.0)],
                false,
                pen.accent(),
            );
        }
        "crease" | "removecrease" | "fill" | "unweldedge" | "weldedge" | "stitch" | "bridge"
        | "insertedge" | "mergefaces" | "insertpoint" | "offsetsubd" | "bevel" | "subdloft"
        | "multipipe" => {
            subd_edit(pen, key);
        }
        key if key.starts_with("meshboolean") => mesh_boolean(pen, key),
        key if key.starts_with("subd") || key == "tosubd" || key == "tonurbs" => {
            return subd_primitive(pen, key);
        }
        "quadremesh" => {
            pen.arc((2.0, 2.0, 18.0, 18.0), 0.0, 360.0);
            grid(pen, (5.0, 5.0), (17.0, 17.0), 3);
            pen.path_in(
                &[(9.0, 9.0), (13.0, 9.0), (13.0, 13.0), (9.0, 13.0)],
                true,
                pen.accent(),
            );
        }
        _ => {
            return offset_or_apply(pen, key)
                || patch_tools(pen, key)
                || ngon_tools(pen, key)
                || edge_tools(pen, key)
                || weld_tools(pen, key)
                || cut_tools(pen, key);
        }
    }
    true
}

/// Draws the icon `key` if it is OffsetMesh's, ApplyMesh's, SplitDisjointMesh's, RebuildMesh's,
/// MeshPolyline's, MeshFromLines', PlanarMesh's or MeshIntersect's; returns whether it was.
fn offset_or_apply(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "applymesh" => {
            // A flat mesh below and the curved surface it wraps onto.
            grid(pen, (2.0, 12.0), (20.0, 20.0), 2);
            pen.path_in(
                &[
                    (2.0, 8.0),
                    (6.5, 3.5),
                    (11.0, 2.0),
                    (15.5, 3.5),
                    (20.0, 8.0),
                ],
                false,
                pen.accent(),
            );
        }
        "splitdisjointmesh" => {
            // Two pieces of mesh with a gap between them.
            grid(pen, (2.0, 2.0), (9.0, 20.0), 2);
            pen.path_in(
                &[(13.0, 2.0), (20.0, 2.0), (20.0, 20.0), (13.0, 20.0)],
                true,
                pen.accent(),
            );
        }
        "meshfromlines" => mesh_from_lines(pen),
        "meshpolyline" => {
            // A closed polyline and the triangles that fill it.
            let corners = [(2.0, 20.0), (4.0, 4.0), (16.0, 2.0), (20.0, 16.0)];
            pen.line(corners[0], corners[2]);
            pen.path_in(&corners, true, pen.accent());
        }
        "planarmesh" => {
            // A flat outline with a grid of quads filling it, the outline marked.
            grid(pen, (3.0, 4.0), (19.0, 18.0), 3);
            pen.path_in(
                &[(3.0, 4.0), (19.0, 4.0), (19.0, 18.0), (3.0, 18.0)],
                true,
                pen.accent(),
            );
        }
        "rebuildmesh" => {
            // A mesh and the arrow that makes it again.
            grid(pen, (5.0, 5.0), (17.0, 17.0), 2);
            pen.arc((2.0, 2.0, 18.0, 18.0), 0.0, 270.0);
            pen.line_in((20.0, 11.0), (17.0, 8.0), pen.accent());
        }
        "offsetmesh" => {
            // A mesh of triangles and a copy moved off it.
            grid(pen, (2.0, 8.0), (14.0, 20.0), 2);
            pen.line((2.0, 14.0), (8.0, 8.0));
            pen.line((2.0, 20.0), (14.0, 8.0));
            pen.line((8.0, 20.0), (14.0, 14.0));
            pen.path_in(
                &[(8.0, 2.0), (20.0, 2.0), (20.0, 14.0)],
                false,
                pen.accent(),
            );
        }
        "meshintersect" => {
            // A flat mesh seen from above and a standing one through it, the polyline where they
            // cross with a point at each edge.
            pen.path(&[(2.0, 14.0), (14.0, 14.0), (20.0, 8.0), (8.0, 8.0)], true);
            pen.line((8.0, 14.0), (14.0, 8.0));
            pen.path(&[(5.0, 3.0), (17.0, 3.0), (17.0, 19.0), (5.0, 19.0)], true);
            pen.line((11.0, 3.0), (11.0, 19.0));
            pen.line_in((5.0, 11.0), (17.0, 11.0), pen.accent());
            for x in [5.0, 11.0, 17.0] {
                pen.dot(x, 11.0);
            }
        }
        _ => return false,
    }
    true
}

/// MeshFromLines' icon: lines closing a loop, and the face they make.
fn mesh_from_lines(pen: &Pen<'_>) {
    let corners = [(2.0, 4.0), (18.0, 4.0), (18.0, 18.0), (2.0, 18.0)];
    pen.path_in(&corners, true, pen.accent());
    pen.line((2.0, 4.0), (18.0, 18.0));
}

/// Draws the icon `key` if it is MeshPatch's; returns whether it was.
fn patch_tools(pen: &Pen<'_>, key: &str) -> bool {
    if key != "meshpatch" {
        return false;
    }
    // A closed outline with its triangles drawn as a fan from one corner.
    let corners = [
        (3.0, 8.0),
        (10.0, 2.0),
        (18.0, 6.0),
        (18.0, 16.0),
        (8.0, 19.0),
    ];
    pen.line(corners[0], corners[2]);
    pen.line(corners[0], corners[3]);
    pen.path_in(&corners, true, pen.accent());
    true
}

/// Draws the icon `key` if it is AddNgonsToMesh's or DeleteMeshNgons's; returns whether it was.
fn ngon_tools(pen: &Pen<'_>, key: &str) -> bool {
    if key == "addngonstomesh" {
        // Two triangles of a quad, their shared edge dashed: the outline is one n-gon.
        let corners = [(2.0, 3.0), (20.0, 3.0), (20.0, 19.0), (2.0, 19.0)];
        pen.path_in(&corners, true, pen.accent());
        pen.dashed(&[(2.0, 3.0), (20.0, 19.0)], 1.0);
        return true;
    }
    if key != "deletemeshngons" {
        return false;
    }
    // A pentagon n-gon with its fan of triangles inside, its outline dashed: the outline goes.
    let corners = [
        (11.0, 3.0),
        (18.6, 8.5),
        (15.7, 17.5),
        (6.3, 17.5),
        (3.4, 8.5),
    ];
    for corner in corners {
        pen.line((11.0, 11.0), corner);
    }
    pen.dashed(
        &[
            corners[0], corners[1], corners[2], corners[3], corners[4], corners[0],
        ],
        1.0,
    );
    true
}

/// Draws the icon `key` if it is DupMeshEdge's, DupMeshHoleBoundary's, SwapMeshEdge's,
/// CollapseMeshEdge's, SplitMeshEdge's, MatchMeshEdge's or CollapseMeshVertex's; returns whether it was.
fn edge_tools(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "dupmeshedge" => {
            // A mesh and its bottom edge copied as a line below it.
            grid(pen, (2.0, 2.0), (20.0, 14.0), 2);
            pen.line_in((2.0, 19.0), (20.0, 19.0), pen.accent());
        }
        "dupmeshholeboundary" => {
            // A mesh with a hole, the hole's edge drawn round.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 3);
            pen.path_in(
                &[(8.0, 8.0), (14.0, 8.0), (14.0, 14.0), (8.0, 14.0)],
                true,
                pen.accent(),
            );
        }
        "swapmeshedge" => {
            // Two triangles: the edge between them, dashed, gives way to the other diagonal.
            let corners = [(2.0, 18.0), (5.0, 3.0), (20.0, 4.0), (17.0, 19.0)];
            pen.path(&corners, true);
            pen.dashed(&[corners[0], corners[2]], 1.0);
            pen.line_in(corners[1], corners[3], pen.accent());
        }
        "collapsemeshedge" => {
            // A mesh's faces meeting at the point an edge shrank to, the arrow along that edge.
            let corners = [(2.0, 3.0), (20.0, 3.0), (20.0, 19.0), (2.0, 19.0)];
            pen.path(&corners, true);
            for corner in corners {
                pen.line((7.0, 11.0), corner);
            }
            pen.line_in((18.0, 11.0), (9.5, 11.0), pen.accent());
            pen.arrow_head((9.5, 11.0), (18.0, 11.0), pen.accent());
            pen.dot(7.0, 11.0);
        }
        "splitmeshedge" => {
            // Two quads whose shared edge has two points on it, the faces beside it fanned to them
            // as Rhino splits them.
            let points = [(11.0, 8.5), (11.0, 13.5)];
            pen.path(&[(2.0, 3.0), (20.0, 3.0), (20.0, 19.0), (2.0, 19.0)], true);
            for side in [2.0, 20.0] {
                pen.line((side, 3.0), points[0]);
                pen.line((side, 19.0), points[0]);
                pen.line((side, 19.0), points[1]);
            }
            pen.line_in((11.0, 3.0), (11.0, 19.0), pen.accent());
            for (x, y) in points {
                pen.dot(x, y);
            }
        }
        "collapsemeshvertex" => {
            // A mesh's middle point going into a neighbour, the arrow along the edge between them.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.line_in((11.0, 11.0), (4.5, 11.0), pen.accent());
            pen.arrow_head((4.5, 11.0), (11.0, 11.0), pen.accent());
            pen.dot(11.0, 11.0);
        }
        "collapsemeshface" => {
            // A mesh's faces meeting at the point a face shrank to: the face dashed, the arrow
            // from its far corner to that point.
            let corners = [(2.0, 3.0), (20.0, 3.0), (20.0, 19.0), (2.0, 19.0)];
            pen.path(&corners, true);
            for corner in corners {
                pen.line((8.0, 14.0), corner);
            }
            let face = [
                (8.0, 14.0),
                (8.0, 7.0),
                (15.0, 7.0),
                (15.0, 14.0),
                (8.0, 14.0),
            ];
            pen.dashed(&face, 1.0);
            pen.line_in((15.0, 7.0), (10.0, 12.0), pen.accent());
            pen.arrow_head((10.0, 12.0), (15.0, 7.0), pen.accent());
            pen.dot(8.0, 14.0);
        }
        _ => return false,
    }
    true
}

/// The SubD primitives: their smooth outline, with dots for the cage's corner points.
fn subd_primitive(pen: &Pen<'_>, key: &str) -> bool {
    let cage: &[(f32, f32)] = match key {
        "subdbox" => {
            pen.ellipse((3.0, 6.0, 13.0, 13.0));
            pen.arc((6.0, 3.0, 13.0, 13.0), -90.0, 180.0);
            &[
                (3.0, 6.0),
                (16.0, 6.0),
                (16.0, 19.0),
                (3.0, 19.0),
                (19.0, 3.0),
            ]
        }
        "subdplane" => {
            pen.ellipse((3.0, 5.0, 16.0, 12.0));
            &[(3.0, 5.0), (19.0, 5.0), (19.0, 17.0), (3.0, 17.0)]
        }
        "subdsphere" => {
            pen.ellipse((3.0, 3.0, 16.0, 16.0));
            &[(3.0, 3.0), (19.0, 3.0), (19.0, 19.0), (3.0, 19.0)]
        }
        "subdellipsoid" => {
            pen.ellipse((2.0, 6.0, 18.0, 10.0));
            &[(2.0, 6.0), (20.0, 6.0), (20.0, 16.0), (2.0, 16.0)]
        }
        "subdtruncatedcone" => {
            pen.ellipse((3.0, 15.0, 16.0, 5.0));
            pen.ellipse((7.0, 3.0, 8.0, 3.0));
            pen.line((7.0, 4.5), (3.0, 17.5));
            pen.line((15.0, 4.5), (19.0, 17.5));
            &[(6.0, 2.0), (16.0, 2.0), (3.0, 20.0), (19.0, 20.0)]
        }
        "subdcylinder" | "subdcone" => {
            pen.ellipse((4.0, 15.0, 14.0, 5.0));
            if key == "subdcylinder" {
                pen.ellipse((4.0, 2.0, 14.0, 5.0));
                pen.line((4.0, 4.5), (4.0, 17.5));
                pen.line((18.0, 4.5), (18.0, 17.5));
            } else {
                pen.line((11.0, 3.0), (4.0, 17.5));
                pen.line((11.0, 3.0), (18.0, 17.5));
            }
            &[(3.0, 2.0), (19.0, 2.0), (3.0, 20.0), (19.0, 20.0)]
        }
        "subdtorus" => {
            pen.ellipse((2.0, 5.0, 18.0, 12.0));
            pen.ellipse((7.0, 9.0, 8.0, 4.0));
            &[(2.0, 5.0), (20.0, 5.0), (20.0, 17.0), (2.0, 17.0)]
        }
        "subddisplaytoggle" => {
            grid(pen, (2.0, 6.0), (10.0, 14.0), 1);
            pen.path_in(&[(11.0, 10.0), (13.0, 10.0)], false, pen.accent());
            pen.ellipse((14.0, 6.0, 7.0, 8.0));
            &[]
        }
        "tonurbs" => {
            pen.ellipse((2.0, 6.0, 7.0, 8.0));
            pen.path_in(&[(10.0, 10.0), (12.0, 10.0)], false, pen.accent());
            pen.path_in(
                &[(13.0, 14.0), (15.0, 7.0), (18.0, 6.0), (21.0, 13.0)],
                false,
                pen.accent(),
            );
            &[(2.0, 6.0), (9.0, 6.0), (9.0, 14.0), (2.0, 14.0)]
        }
        "tosubd" => {
            grid(pen, (2.0, 6.0), (10.0, 14.0), 2);
            pen.path_in(&[(11.0, 10.0), (13.0, 10.0)], false, pen.accent());
            pen.ellipse((14.0, 6.0, 7.0, 8.0));
            &[(14.0, 6.0), (21.0, 6.0), (21.0, 14.0), (14.0, 14.0)]
        }
        _ => return false,
    };
    for &(x, y) in cage {
        pen.dot(x, y);
    }
    true
}

/// Two overlapping meshed squares, with what the boolean keeps outlined.
fn mesh_boolean(pen: &Pen<'_>, key: &str) {
    grid(pen, (2.0, 2.0), (14.0, 14.0), 2);
    grid(pen, (8.0, 8.0), (20.0, 20.0), 2);
    let overlap = [(8.0, 8.0), (14.0, 8.0), (14.0, 14.0), (8.0, 14.0)];
    let first = [
        (2.0, 2.0),
        (14.0, 2.0),
        (14.0, 8.0),
        (8.0, 8.0),
        (8.0, 14.0),
        (2.0, 14.0),
    ];
    match key {
        "meshbooleanunion" => pen.path_in(
            &[
                (2.0, 2.0),
                (14.0, 2.0),
                (14.0, 8.0),
                (20.0, 8.0),
                (20.0, 20.0),
                (8.0, 20.0),
                (8.0, 14.0),
                (2.0, 14.0),
            ],
            true,
            pen.accent(),
        ),
        "meshbooleandifference" => pen.path_in(&first, true, pen.accent()),
        "meshbooleanintersection" => pen.path_in(&overlap, true, pen.accent()),
        _ => {
            pen.path_in(&first, true, pen.accent());
            pen.path_in(&overlap, true, pen.accent());
        }
    }
}

/// A rectangle from `a` to `b` split into `n` × `n` faces.
fn grid(pen: &Pen<'_>, a: (f32, f32), b: (f32, f32), n: u32) {
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let x = a.0 + (b.0 - a.0) * t;
        let y = a.1 + (b.1 - a.1) * t;
        pen.line((x, a.1), (x, b.1));
        pen.line((a.0, y), (b.0, y));
    }
}

/// The SubD editing commands: a cage of four faces, with what each does drawn in the accent
/// colour.
fn subd_edit(pen: &Pen<'_>, key: &str) {
    if subd_edit_later(pen, key) {
        return;
    }
    match key {
        "stitch" => {
            // Two points of a cage pulled into one.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(2.0, 20.0), (11.0, 14.0), (20.0, 20.0)],
                false,
                pen.accent(),
            );
        }
        "crease" => {
            // A cage with one edge made sharp.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(11.0, 2.0), (11.0, 20.0)], false, pen.accent());
        }
        "fill" => {
            // A cage with its hole closed by new faces.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(6.0, 6.0), (16.0, 6.0), (16.0, 16.0), (6.0, 16.0)],
                true,
                pen.accent(),
            );
        }
        "unweldedge" => {
            // A cage cut open along its middle edge.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(10.0, 2.0), (10.0, 20.0)], false, pen.accent());
            pen.path_in(&[(12.0, 2.0), (12.0, 20.0)], false, pen.accent());
        }
        "weldedge" => {
            // Two cage halves joined along their middle edge.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(11.0, 2.0), (11.0, 20.0)], false, pen.accent());
            pen.path_in(&[(8.0, 11.0), (14.0, 11.0)], false, pen.accent());
        }
        "removecrease" => {
            // A cage whose middle edge is smoothed into a curve.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(11.0, 2.0), (14.0, 8.0), (14.0, 14.0), (11.0, 20.0)],
                false,
                pen.accent(),
            );
        }
        _ => {}
    }
}

/// The later SubD editing commands' icons, drawn as `subd_edit` draws the first; whether `key` is one.
fn subd_edit_later(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "multipipe" => {
            // A pipe's cage round a bent line.
            pen.path_in(&[(3.0, 19.0), (3.0, 7.0), (19.0, 7.0)], false, pen.accent());
            grid(pen, (1.0, 5.0), (21.0, 9.0), 2);
            grid(pen, (1.0, 9.0), (5.0, 21.0), 2);
        }
        "subdloft" => {
            // Two curves joined by a cage between them.
            grid(pen, (2.0, 5.0), (20.0, 17.0), 2);
            pen.path_in(&[(2.0, 5.0), (20.0, 5.0)], false, pen.accent());
            pen.path_in(&[(2.0, 17.0), (20.0, 17.0)], false, pen.accent());
        }
        "bevel" => {
            // A cage edge split into a narrow strip.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(9.5, 2.0), (9.5, 20.0)], false, pen.accent());
            pen.path_in(&[(12.5, 2.0), (12.5, 20.0)], false, pen.accent());
        }
        "offsetsubd" => {
            // A cage and a copy moved off it.
            grid(pen, (2.0, 8.0), (14.0, 20.0), 2);
            pen.path_in(
                &[(8.0, 2.0), (20.0, 2.0), (20.0, 14.0)],
                false,
                pen.accent(),
            );
        }
        "insertpoint" => {
            // A cage with two new points on its edges, joined across a face.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(6.5, 2.0), (6.5, 11.0)], false, pen.accent());
            pen.dot(6.5, 2.0);
            pen.dot(6.5, 11.0);
        }
        "mergefaces" => {
            // Two cage faces drawn as one.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(
                &[(2.0, 11.0), (20.0, 11.0), (20.0, 20.0), (2.0, 20.0)],
                true,
                pen.accent(),
            );
        }
        "insertedge" => {
            // A cage with a new run of edges beside its middle one.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(14.0, 2.0), (14.0, 20.0)], false, pen.accent());
        }
        "bridge" => {
            // Two cage strips joined by a row of faces.
            grid(pen, (2.0, 2.0), (20.0, 7.0), 2);
            grid(pen, (2.0, 15.0), (20.0, 20.0), 2);
            pen.path_in(&[(2.0, 7.0), (2.0, 15.0)], false, pen.accent());
            pen.path_in(&[(20.0, 7.0), (20.0, 15.0)], false, pen.accent());
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` if it is Unweld's, UnweldVertex's, Weld's, WeldVertices' or
/// MatchMeshEdge's; returns whether it was.
fn weld_tools(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "matchmeshedge" => {
            // Two quads with a gap between them: the gap is bridged, its two edges joined.
            let left = [(2.0, 3.0), (10.0, 3.0), (10.0, 19.0), (2.0, 19.0)];
            let right = [(14.0, 3.0), (22.0, 3.0), (22.0, 19.0), (14.0, 19.0)];
            pen.path(&left, true);
            pen.path(&right, true);
            pen.line_in((10.0, 3.0), (14.0, 3.0), pen.accent());
            pen.line_in((10.0, 19.0), (14.0, 19.0), pen.accent());
        }
        "unweldvertex" => {
            // Four faces round a point come apart there: each corner at the middle a point of
            // its own.
            for (x, y) in [(2.0, 2.0), (12.0, 2.0), (2.0, 12.0), (12.0, 12.0)] {
                pen.path(
                    &[(x, y), (x + 8.0, y), (x + 8.0, y + 8.0), (x, y + 8.0)],
                    true,
                );
            }
            pen.path_in(
                &[(10.0, 5.0), (10.0, 10.0), (5.0, 10.0)],
                false,
                pen.accent(),
            );
            pen.path_in(
                &[(12.0, 5.0), (12.0, 10.0), (17.0, 10.0)],
                false,
                pen.accent(),
            );
            pen.path_in(
                &[(10.0, 17.0), (10.0, 12.0), (5.0, 12.0)],
                false,
                pen.accent(),
            );
            pen.path_in(
                &[(12.0, 17.0), (12.0, 12.0), (17.0, 12.0)],
                false,
                pen.accent(),
            );
            for (x, y) in [(10.0, 10.0), (12.0, 10.0), (10.0, 12.0), (12.0, 12.0)] {
                pen.dot(x, y);
            }
        }
        "unweld" => {
            // A mesh folded along its middle, the fold come apart: each side on its own points.
            pen.path(&[(2.0, 6.0), (10.0, 3.0), (10.0, 17.0), (2.0, 20.0)], true);
            pen.path(
                &[(12.0, 3.0), (20.0, 6.0), (20.0, 20.0), (12.0, 17.0)],
                true,
            );
            pen.line((2.0, 13.0), (10.0, 10.0));
            pen.line((12.0, 10.0), (20.0, 13.0));
            pen.line_in((10.0, 3.0), (10.0, 17.0), pen.accent());
            pen.line_in((12.0, 3.0), (12.0, 17.0), pen.accent());
        }
        "weld" => {
            // The same folded mesh with its fold joined: one row of points down the middle.
            pen.path(&[(2.0, 6.0), (11.0, 3.0), (11.0, 17.0), (2.0, 20.0)], true);
            pen.path(
                &[(11.0, 3.0), (20.0, 6.0), (20.0, 20.0), (11.0, 17.0)],
                true,
            );
            pen.line((2.0, 13.0), (11.0, 10.0));
            pen.line((11.0, 10.0), (20.0, 13.0));
            pen.line_in((11.0, 3.0), (11.0, 17.0), pen.accent());
        }
        "weldvertices" => {
            // Four faces joined at their middle point, and along the edges leaving it.
            grid(pen, (2.0, 2.0), (20.0, 20.0), 2);
            pen.path_in(&[(11.0, 2.0), (11.0, 20.0)], false, pen.accent());
            pen.path_in(&[(2.0, 11.0), (20.0, 11.0)], false, pen.accent());
            pen.dot(11.0, 11.0);
        }
        _ => return false,
    }
    true
}

/// Draws the icon `key` if it is MeshSplit's, SplitMeshWithCurve's or MeshSelfIntersect's;
/// returns whether it was.
fn cut_tools(pen: &Pen<'_>, key: &str) -> bool {
    match key {
        "meshselfintersect" => {
            // One mesh with a flap of its own standing through a flat face, the cut in accent with a
            // point at each end.
            pen.path(&[(2.0, 14.0), (14.0, 14.0), (20.0, 8.0), (8.0, 8.0)], true);
            pen.path(&[(6.0, 3.0), (18.0, 3.0), (12.0, 19.0)], true);
            pen.line_in((7.0, 11.0), (14.0, 11.0), pen.accent());
            pen.dot(7.0, 11.0);
            pen.dot(14.0, 11.0);
        }
        "meshsplit" => {
            // A flat mesh seen from above, cut in two and its halves drawn apart, the cut edges
            // marked.
            pen.path(&[(5.0, 9.0), (17.0, 9.0), (21.0, 3.0), (9.0, 3.0)], true);
            pen.line((11.0, 9.0), (15.0, 3.0));
            pen.path(
                &[(1.0, 19.0), (13.0, 19.0), (17.0, 13.0), (5.0, 13.0)],
                true,
            );
            pen.line((7.0, 19.0), (11.0, 13.0));
            pen.line_in((5.0, 9.0), (17.0, 9.0), pen.accent());
            pen.line_in((5.0, 13.0), (17.0, 13.0), pen.accent());
        }
        "splitmeshwithcurve" => {
            // A flat grid of quads with a curve drawn across it, the curve marked.
            grid(pen, (2.0, 4.0), (20.0, 18.0), 2);
            pen.path_in(
                &[(0.0, 13.0), (7.0, 9.0), (14.0, 15.0), (22.0, 10.0)],
                false,
                pen.accent(),
            );
        }
        _ => return false,
    }
    true
}

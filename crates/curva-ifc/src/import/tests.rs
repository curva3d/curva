use super::*;
use crate::read::read;

/// A 2000 by 230 wall of height 2700 in millimetres at the origin of a storey named `Level 1`, with a
/// colour and a property set. Its body is the exact extrusion of the rectangle.
const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n\
#2=IFCCARTESIANPOINT((0.,0.,0.));\n\
#3=IFCAXIS2PLACEMENT3D(#2,$,$);\n\
#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);\n\
#5=IFCDIRECTION((0.,0.,1.));\n\
#6=IFCEXTRUDEDAREASOLID(#4,#3,#5,2700.);\n\
#7=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#6));\n\
#8=IFCPRODUCTDEFINITIONSHAPE($,$,(#7));\n\
#9=IFCLOCALPLACEMENT($,#3);\n\
#10=IFCWALL('2wall',$,'Wall A',$,$,#9,#8,$);\n\
#11=IFCBUILDINGSTOREY('s',$,'Level 1',$,$,$,$,$,.ELEMENT.,0.);\n\
#12=IFCRELCONTAINEDINSPATIALSTRUCTURE('r',$,$,$,#11,(#10));\n\
#13=IFCCOLOURRGB($,1.,0.,0.);\n\
#14=IFCSURFACESTYLERENDERING(#13,$,$,$,$,$,$,$,.FLAT.);\n\
#15=IFCSURFACESTYLE('st',.BOTH.,(#14));\n\
#16=IFCPRESENTATIONSTYLEASSIGNMENT((#15));\n\
#17=IFCSTYLEDITEM(#6,(#16),$);\n\
#18=IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('60'),$);\n\
#19=IFCPROPERTYSET('g',$,'Pset_WallCommon',$,(#18));\n\
#20=IFCRELDEFINESBYPROPERTIES('p',$,$,$,(#10),#19);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

#[test]
fn a_wall_comes_in_as_an_exact_solid_with_its_storey_colour_and_properties() {
    let file = read(FILE).expect("a file");
    let found = products(&file).expect("products");
    assert_eq!(found.imported.len(), 1);
    let wall = &found.imported[0];
    assert_eq!(wall.class, "IFCWALL");
    assert_eq!(wall.name, "Wall A");
    assert_eq!(wall.global_id, "2wall");
    assert_eq!(wall.storey.as_deref(), Some("Level 1"));
    assert_eq!(wall.colour, Some([1.0, 0.0, 0.0]));
    assert_eq!(
        wall.properties,
        vec![("Pset_WallCommon.FireRating".to_owned(), "60".to_owned())]
    );
    assert_eq!(wall.prisms.len(), 1);
    assert!(wall.faces.is_empty());
    assert_eq!(found.without_storey, 0);
}

#[test]
fn a_rectangle_extrusion_has_the_volume_of_its_box_in_cubic_millimetres() {
    let file = read(FILE).expect("a file");
    let found = products(&file).expect("products");
    let volume = found.imported[0].prisms[0].volume();
    assert!((volume - 2000.0 * 230.0 * 2700.0).abs() < 1e-3, "{volume}");
}

#[test]
fn a_wall_read_from_a_file_encloses_its_full_volume_with_faces_out() {
    // The path from the file to the product: 2000 long, 230 thick, 2700 high, in millimetres. The
    // prism's volume is positive, so its faces point out; the body-level check is in curva-architecture.
    let file = read(FILE).expect("a file");
    let found = products(&file).expect("products");
    let volume = found.imported[0].prisms[0].volume();
    assert!(volume > 0.0, "faces point in: {volume}");
    assert!((volume - 2000.0 * 230.0 * 2700.0).abs() < 1e-3, "{volume}");
}

#[test]
fn a_hollow_rectangle_leaves_its_hole_out_of_the_volume() {
    // Outer 2000 by 230, a wall of 30 all round: the hole is 1940 by 170.
    let text = FILE.replace(
        "#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);",
        "#4=IFCRECTANGLEHOLLOWPROFILEDEF(.AREA.,$,$,2000.,230.,30.,$,$,$);",
    );
    let file = read(&text).expect("a file");
    let found = products(&file).expect("products");
    let prism = &found.imported[0].prisms[0];
    assert_eq!(prism.holes.len(), 1);
    let expected = (2000.0 * 230.0 - 1940.0 * 170.0) * 2700.0;
    assert!(
        (prism.volume() - expected).abs() < 1e-3,
        "{}",
        prism.volume()
    );
}

#[test]
fn a_beam_with_rounded_corners_is_drawn_square_and_the_report_counts_it() {
    let text = FILE.replace(
        "#4=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,2000.,230.);",
        "#4=IFCISHAPEPROFILEDEF(.AREA.,$,$,200.,300.,10.,15.,12.);",
    );
    let file = read(&text).expect("a file");
    let found = products(&file).expect("products");
    let prism = &found.imported[0].prisms[0];
    assert_eq!(
        prism.simplified.as_deref(),
        Some("rounded corners drawn square")
    );
    assert!(
        (prism.volume() - 8700.0 * 2700.0).abs() < 1e-3,
        "{}",
        prism.volume()
    );
    assert_eq!(
        found.simplified.get(&(
            "IFCWALL".to_owned(),
            "rounded corners drawn square".to_owned()
        )),
        Some(&1)
    );
}

#[test]
fn a_mapped_item_is_placed_by_its_target_transform() {
    // A column whose body is the wall's rectangle, shared through a map and moved 5000 along x.
    let text = FILE.replace(
        "ENDSEC;\nEND-ISO-10303-21;\n",
        "#21=IFCCARTESIANPOINT((0.,0.,0.));\n\
#22=IFCAXIS2PLACEMENT3D(#21,$,$);\n\
#23=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#6));\n\
#24=IFCREPRESENTATIONMAP(#22,#23);\n\
#25=IFCCARTESIANPOINT((5000.,0.,0.));\n\
#26=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#25,$,$);\n\
#27=IFCMAPPEDITEM(#24,#26);\n\
#28=IFCSHAPEREPRESENTATION($,'Body','Body',(#27));\n\
#29=IFCPRODUCTDEFINITIONSHAPE($,$,(#28));\n\
#30=IFCCOLUMN('mc',$,$,$,$,#9,#29,$);\n\
ENDSEC;\nEND-ISO-10303-21;\n",
    );
    let file = read(&text).expect("a file");
    let found = products(&file).expect("products");
    let column = found
        .imported
        .iter()
        .find(|i| i.class == "IFCCOLUMN")
        .expect("a column");
    assert_eq!(column.prisms.len(), 1);
    let Outline::Polygon(outline) = &column.prisms[0].outer else {
        panic!("a polygon outline");
    };
    assert_eq!(outline[0], [4000.0, -115.0, 0.0]);
}

/// The file with `extra` entities added, read and imported.
fn read_with(extra: &str) -> Products {
    let text = FILE.replace(
        "ENDSEC;\nEND-ISO-10303-21;\n",
        &format!("{extra}ENDSEC;\nEND-ISO-10303-21;\n"),
    );
    products(&read(&text).expect("a file")).expect("products")
}

/// The area of a planar loop, by its Newell normal.
fn loop_area(points: &[Point]) -> f64 {
    let n = points.len();
    let mut s = [0.0; 3];
    for i in 0..n {
        let c = cross(points[i], points[(i + 1) % n]);
        s = [s[0] + c[0], s[1] + c[1], s[2] + c[2]];
    }
    0.5 * (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt()
}

/// The total area of an imported product's faces, holes taken out, in square millimetres.
fn faces_area(found: &Imported) -> f64 {
    found
        .faces
        .iter()
        .map(|f| loop_area(&f.outer) - f.holes.iter().map(|h| loop_area(h)).sum::<f64>())
        .sum()
}

/// A 1000 mm cube's six faces as entities, with its closed shell at #90.
fn cube_entities() -> String {
    let corners = [
        [0.0, 0.0, 0.0],
        [1000.0, 0.0, 0.0],
        [1000.0, 1000.0, 0.0],
        [0.0, 1000.0, 0.0],
        [0.0, 0.0, 1000.0],
        [1000.0, 0.0, 1000.0],
        [1000.0, 1000.0, 1000.0],
        [0.0, 1000.0, 1000.0],
    ];
    let faces = [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
        [1, 2, 6, 5],
    ];
    let mut extra = String::new();
    for (i, c) in corners.iter().enumerate() {
        extra += &format!(
            "#{}=IFCCARTESIANPOINT(({:.1},{:.1},{:.1}));\n",
            50 + i,
            c[0],
            c[1],
            c[2]
        );
    }
    for (f, face) in faces.iter().enumerate() {
        let refs: Vec<String> = face.iter().map(|k| format!("#{}", 50 + k)).collect();
        extra += &format!("#{}=IFCPOLYLOOP(({}));\n", 60 + f, refs.join(","));
        extra += &format!("#{}=IFCFACEBOUND(#{},.T.);\n", 70 + f, 60 + f);
        extra += &format!("#{}=IFCFACE((#{}));\n", 80 + f, 70 + f);
    }
    let shells: Vec<String> = (0..6).map(|f| format!("#{}", 80 + f)).collect();
    extra += &format!("#90=IFCCLOSEDSHELL(({}));\n", shells.join(","));
    extra
}

#[test]
fn a_polygonal_face_set_is_read_as_its_faces() {
    let extra = "#50=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(1000.,0.,0.),(1000.,1000.,0.),(0.,1000.,0.)));\n\
#51=IFCINDEXEDPOLYGONALFACE((1,2,3,4));\n\
#52=IFCPOLYGONALFACESET(.F.,#50,(#51),$);\n\
#53=IFCSHAPEREPRESENTATION($,'Body','Body',(#52));\n\
#54=IFCPRODUCTDEFINITIONSHAPE($,$,(#53));\n\
#55=IFCCOLUMN('pf',$,$,$,$,#9,#54,$);\n";
    let found = read_with(extra);
    let column = found
        .imported
        .iter()
        .find(|i| i.global_id == "pf")
        .expect("a column");
    assert_eq!(column.faces.len(), 1);
    assert!(
        (faces_area(column) - 1.0e6).abs() < 1.0,
        "{}",
        faces_area(column)
    );
}

#[test]
fn a_faceted_brep_is_read_as_its_six_faces() {
    let extra = format!(
        "{}#91=IFCFACETEDBREP(#90);\n#92=IFCSHAPEREPRESENTATION($,'Body','Body',(#91));\n\
#93=IFCPRODUCTDEFINITIONSHAPE($,$,(#92));\n#94=IFCCOLUMN('bx',$,$,$,$,#9,#93,$);\n",
        cube_entities()
    );
    let found = read_with(&extra);
    let column = found
        .imported
        .iter()
        .find(|i| i.global_id == "bx")
        .expect("a column");
    assert_eq!(column.faces.len(), 6);
    assert!(
        (faces_area(column) - 6.0e6).abs() < 1.0,
        "{}",
        faces_area(column)
    );
}

#[test]
fn a_surface_model_is_read_from_its_shell() {
    let extra = format!(
        "{}#91=IFCSHELLBASEDSURFACEMODEL((#90));\n#92=IFCSHAPEREPRESENTATION($,'Body','Body',(#91));\n\
#93=IFCPRODUCTDEFINITIONSHAPE($,$,(#92));\n#94=IFCCOLUMN('sm',$,$,$,$,#9,#93,$);\n",
        cube_entities()
    );
    let found = read_with(&extra);
    let column = found
        .imported
        .iter()
        .find(|i| i.global_id == "sm")
        .expect("a column");
    assert!(
        (faces_area(column) - 6.0e6).abs() < 1.0,
        "{}",
        faces_area(column)
    );
}

#[test]
fn a_concave_face_and_a_face_with_a_hole_are_read_whole() {
    // An L-shaped face (3 000 000 mm²) and a 2000 by 4000 face with a 1000 by 1000 hole (3 000 000 mm²).
    let extra = "#50=IFCCARTESIANPOINTLIST3D(((0.,0.,0.),(2000.,0.,0.),(2000.,1000.,0.),(1000.,1000.,0.),(1000.,2000.,0.),(0.,2000.,0.),(3000.,0.,0.),(5000.,0.,0.),(5000.,2000.,0.),(3000.,2000.,0.),(3500.,500.,0.),(4500.,500.,0.),(4500.,1500.,0.),(3500.,1500.,0.)));\n\
#51=IFCINDEXEDPOLYGONALFACE((1,2,3,4,5,6));\n\
#56=IFCINDEXEDPOLYGONALFACEWITHVOIDS((7,8,9,10),((11,12,13,14)));\n\
#52=IFCPOLYGONALFACESET(.F.,#50,(#51,#56),$);\n\
#53=IFCSHAPEREPRESENTATION($,'Body','Body',(#52));\n\
#54=IFCPRODUCTDEFINITIONSHAPE($,$,(#53));\n\
#55=IFCCOLUMN('lf',$,$,$,$,#9,#54,$);\n";
    let found = read_with(extra);
    let column = found
        .imported
        .iter()
        .find(|i| i.global_id == "lf")
        .expect("a column");
    assert_eq!(column.faces.len(), 2);
    assert_eq!(column.faces[1].holes.len(), 1);
    assert!(
        (faces_area(column) - 6.0e6).abs() < 1.0,
        "{}",
        faces_area(column)
    );
}

/// The clip of a wall cut by a plane at z = 1350 with the given operator and agreement flag.
fn wall_clipped_by(operator: &str, agreement: &str) -> Clip {
    let extra = format!(
        "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n#65=IFCPLANE(#64);\n\
#66=IFCHALFSPACESOLID(#65,{agreement});\n#67=IFCBOOLEANCLIPPINGRESULT({operator},#6,#66);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#67));\n#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n"
    );
    let found = read_with(&extra);
    let wall = found
        .imported
        .iter()
        .find(|i| i.global_id == "cw")
        .expect("a wall");
    assert_eq!(wall.prisms.len(), 1);
    wall.prisms[0].clips[0].clone()
}

#[test]
fn the_four_clip_combinations_give_the_right_side_and_operator() {
    // Agreement TRUE: the material is on the side the normal points away from, so the half-space
    // (the region clipped) is the side the normal points away from. FALSE is the side it points into.
    let cases = [
        (".DIFFERENCE.", ".T.", -1.0, true),
        (".DIFFERENCE.", ".F.", 1.0, true),
        (".INTERSECTION.", ".T.", -1.0, false),
        (".INTERSECTION.", ".F.", 1.0, false),
    ];
    for (operator, agreement, z, remove) in cases {
        let clip = wall_clipped_by(operator, agreement);
        assert!(
            (clip.normal[2] - z).abs() < 1e-9,
            "{operator} {agreement}: {:?}",
            clip.normal
        );
        assert!((clip.origin[2] - 1350.0).abs() < 1e-6, "{:?}", clip.origin);
        assert_eq!(clip.remove, remove, "{operator} {agreement}");
        assert!(clip.boundary.is_none());
    }
}

#[test]
fn two_clips_on_one_wall_chain_into_one_solid() {
    // A gable-style wall: cut at z = 1350, then again at x = 500 (agreement FALSE, difference).
    let extra = "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n#65=IFCPLANE(#64);\n\
#66=IFCHALFSPACESOLID(#65,.F.);\n#67=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#66);\n\
#72=IFCCARTESIANPOINT((500.,0.,0.));\n#74=IFCDIRECTION((1.,0.,0.));\n\
#75=IFCAXIS2PLACEMENT3D(#72,#74,#62);\n#76=IFCPLANE(#75);\n#77=IFCHALFSPACESOLID(#76,.F.);\n\
#78=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#67,#77);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#78));\n#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n";
    let found = read_with(extra);
    let wall = found
        .imported
        .iter()
        .find(|i| i.global_id == "cw")
        .expect("a wall");
    assert_eq!(wall.prisms.len(), 1);
    assert_eq!(wall.prisms[0].clips.len(), 2);
    assert!((wall.prisms[0].clips[1].origin[0] - 500.0).abs() < 1e-6);
}

#[test]
fn a_bounded_half_space_carries_its_boundary_in_millimetres() {
    let extra = "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n#65=IFCPLANE(#64);\n\
#80=IFCCARTESIANPOINT((-1000.,-1000.));\n#81=IFCCARTESIANPOINT((1000.,-1000.));\n\
#82=IFCCARTESIANPOINT((1000.,1000.));\n#83=IFCCARTESIANPOINT((-1000.,1000.));\n\
#84=IFCPOLYLINE((#80,#81,#82,#83,#80));\n\
#85=IFCPOLYGONALBOUNDEDHALFSPACE(#65,.F.,#64,#84);\n\
#67=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#85);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#67));\n#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n";
    let found = read_with(extra);
    let wall = found
        .imported
        .iter()
        .find(|i| i.global_id == "cw")
        .expect("a wall");
    let clip = &wall.prisms[0].clips[0];
    let boundary = clip.boundary.as_ref().expect("a boundary");
    assert_eq!(boundary.len(), 5);
    assert!((boundary[1][0] - 1000.0).abs() < 1e-6, "{:?}", boundary[1]);
    assert!((clip.normal[2] - 1.0).abs() < 1e-9, "{:?}", clip.normal);
}

#[test]
fn a_wall_cut_by_a_half_space_carries_the_clip_in_millimetres() {
    // The wall's extrusion (#6) minus a half-space at z = 1350 with the plane's normal +z and
    // agreement TRUE. The material is on the side the normal points to, so the removed half-space
    // is the side it points away from (below 1350): the clip's normal is -z, as the four-case test
    // expects for the same operator and agreement.
    let extra = "#61=IFCCARTESIANPOINT((0.,0.,1350.));\n\
#62=IFCDIRECTION((0.,0.,1.));\n\
#63=IFCDIRECTION((1.,0.,0.));\n\
#64=IFCAXIS2PLACEMENT3D(#61,#62,#63);\n\
#65=IFCPLANE(#64);\n\
#66=IFCHALFSPACESOLID(#65,.T.);\n\
#67=IFCBOOLEANCLIPPINGRESULT(.DIFFERENCE.,#6,#66);\n\
#68=IFCSHAPEREPRESENTATION($,'Body','Body',(#67));\n\
#69=IFCPRODUCTDEFINITIONSHAPE($,$,(#68));\n\
#70=IFCWALL('cw',$,$,$,$,#9,#69,$);\n";
    let found = read_with(extra);
    let wall = found
        .imported
        .iter()
        .find(|i| i.global_id == "cw")
        .expect("a wall");
    assert_eq!(wall.prisms.len(), 1);
    let clip = &wall.prisms[0].clips;
    assert_eq!(clip.len(), 1);
    assert!(
        (clip[0].origin[2] - 1350.0).abs() < 1e-6,
        "{:?}",
        clip[0].origin
    );
    assert!(
        (clip[0].normal[2] + 1.0).abs() < 1e-9,
        "{:?}",
        clip[0].normal
    );
    assert!(clip[0].remove);
}

#[test]
fn a_file_without_a_length_unit_is_refused() {
    let text = FILE.replace("#1=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);", "");
    let file = read(&text).expect("a file");
    assert!(products(&file).is_err());
}

#[test]
fn an_extrusion_in_a_tilted_placement_keeps_its_tilt() {
    // The wall's placement has its Z axis tilted towards +Y (a sloped slab); the solid extrudes
    // along its own Z, so its direction in the file's frame must be tilted, not vertical.
    let text = FILE.replace(
        "#3=IFCAXIS2PLACEMENT3D(#2,$,$);",
        "#21=IFCDIRECTION((0.,0.6,0.8));\n#22=IFCDIRECTION((1.,0.,0.));\n#3=IFCAXIS2PLACEMENT3D(#2,#21,#22);\n#23=IFCAXIS2PLACEMENT3D(#2,$,$);",
    )
    .replace("#9=IFCLOCALPLACEMENT($,#3);", "#9=IFCLOCALPLACEMENT($,#23);");
    let file = read(&text).expect("a file");
    let found = products(&file).expect("products");
    let d = found.imported[0].prisms[0].direction;
    assert!(
        (d[1] - 0.6).abs() < 1e-9 && (d[2] - 0.8).abs() < 1e-9,
        "the direction {d:?} is not the tilted Z of the placement"
    );
}

#[test]
fn a_filler_is_hosted_in_the_wall_whose_opening_it_fills() {
    // Wall 10 voids opening 20, which door 30 fills; wall 11 voids 21, filled by window 31.
    let voids: BTreeMap<u32, Vec<u32>> = [(10, vec![20]), (11, vec![21])].into_iter().collect();
    let fills: BTreeMap<u32, u32> = [(20, 30), (21, 31)].into_iter().collect();
    let hosts = super::hosts_of_fillers(&voids, &fills);
    assert_eq!(hosts.get(&30), Some(&10));
    assert_eq!(hosts.get(&31), Some(&11));
    assert_eq!(hosts.get(&32), None, "an unfilled door has no host");
}

use super::*;

fn rectangle(z: f64) -> Vec<P> {
    vec![
        [0.0, 0.0, z],
        [4000.0, 0.0, z],
        [4000.0, 200.0, z],
        [0.0, 200.0, z],
    ]
}

fn prism(outer: Vec<P>, direction: P) -> Prism {
    Prism {
        outer: Outline::Polygon(outer),
        holes: Vec::new(),
        direction,
        depth: 3000.0,
        simplified: None,
        cuts: Vec::new(),
        clips: Vec::new(),
    }
}

fn layer(material: &str, mm: f64) -> curva_ifc::import::MaterialLayer {
    curva_ifc::import::MaterialLayer {
        material: material.to_owned(),
        name: String::new(),
        thickness: mm,
    }
}

fn names(stack: &Stack) -> Vec<String> {
    stack.layers.iter().map(|l| l.0.clone()).collect()
}

#[test]
fn a_straight_vertical_rectangle_is_a_wall_on_its_centre_line() {
    let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
    assert_eq!(plan.start, [0.0, 100.0, 0.0]);
    assert_eq!(plan.end, [4000.0, 100.0, 0.0]);
    assert_eq!(plan.thickness, 200.0);
    assert_eq!(plan.height, 3000.0);
}

#[test]
fn a_wall_standing_on_a_lower_base_takes_its_base_from_the_extrusion_direction() {
    let plan = wall_of(&prism(rectangle(3000.0), [0.0, 0.0, -1.0])).expect("a wall");
    assert_eq!(plan.base, 0.0);
}

#[test]
fn a_sloped_extrusion_stays_a_solid() {
    assert!(wall_of(&prism(rectangle(0.0), [0.0, 0.5, 1.0])).is_none());
}

#[test]
fn a_square_pier_and_a_wall_with_a_clip_stay_solids() {
    let square = vec![
        [0.0, 0.0, 0.0],
        [200.0, 0.0, 0.0],
        [200.0, 200.0, 0.0],
        [0.0, 200.0, 0.0],
    ];
    assert!(wall_of(&prism(square, [0.0, 0.0, 1.0])).is_none());
    let mut clipped = prism(rectangle(0.0), [0.0, 0.0, 1.0]);
    clipped.clips.push(curva_ifc::import::Clip {
        origin: [0.0, 0.0, 1350.0],
        normal: [0.0, 0.0, 1.0],
        remove: true,
        boundary: None,
    });
    assert!(wall_of(&clipped).is_none());
}

#[test]
fn an_opening_centred_in_a_wall_is_hosted_at_its_distance_along_it() {
    let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
    assert_eq!(
        host_of(std::slice::from_ref(&plan), [1450.0, 100.0, 0.0]),
        Some((0, 1450.0))
    );
    assert_eq!(host_of(&[plan], [5000.0, 100.0, 0.0]), None);
}

#[test]
fn a_wall_object_carries_its_height_and_its_layers() {
    let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
    let stack = stack_of(plan.thickness, None, front_of(&plan));
    let object = wall_object(&plan, &stack);
    assert_eq!(object.opo_type, WALL_TYPE);
    assert_eq!(object.values["layers"][0]["material"], json!("neutral"));
    assert_eq!(object.values["layers"][0]["thickness"], json!(0.2));
    assert_eq!(object.values["unconnected_height"], json!(3.0));
}

#[test]
fn a_three_layer_wall_comes_back_with_its_layers_on_the_right_side() {
    let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
    let file_layers = LayerStack {
        layers: vec![
            layer("Plaster", 50.0),
            layer("Concrete block", 100.0),
            layer("Render", 50.0),
        ],
        direction: [0.0, 1.0, 0.0],
        offset: 0.0,
    };
    // The file runs its layers toward +y, the left of this wall (its front): the order is kept.
    let toward_front = stack_of(plan.thickness, Some(&file_layers), front_of(&plan));
    assert_eq!(
        names(&toward_front),
        ["plaster", "concrete_block", "render"]
    );
    // Run away from the front: the order is reversed, so the file's last layer is at the front.
    let away = LayerStack {
        direction: [0.0, -1.0, 0.0],
        ..file_layers
    };
    let reversed = stack_of(plan.thickness, Some(&away), front_of(&plan));
    assert_eq!(names(&reversed), ["render", "concrete_block", "plaster"]);
}

#[test]
fn a_layer_set_that_does_not_add_up_is_one_neutral_layer_with_a_note() {
    let short = LayerStack {
        layers: vec![layer("Plaster", 50.0)],
        direction: [0.0, 1.0, 0.0],
        offset: 0.0,
    };
    let stack = stack_of(200.0, Some(&short), [0.0, 1.0, 0.0]);
    assert_eq!(names(&stack), [NEUTRAL]);
    assert!(stack.note.is_some());
}

/// A 2100 mm high, 900 mm wide door at x = 1000 on the wall of `rectangle` (its centre at x = 1450).
fn door_at(id: u32, x: f64) -> Imported {
    Imported {
        id,
        class: "IFCDOOR".to_owned(),
        name: String::new(),
        global_id: String::new(),
        storey: None,
        colour: None,
        properties: Vec::new(),
        prisms: Vec::new(),
        faces: Vec::new(),
        origin: [x, 0.0, 0.0],
        x_axis: [1.0, 0.0, 0.0],
        opening: Some(curva_ifc::import::Opening {
            width: Some(900.0),
            height: Some(2100.0),
            operation: None,
        }),
        layers: None,
        predefined: None,
        host: None,
    }
}

/// An opening box along the wall: 900 by 2100 mm, through a 200 mm wall, filled by `filler`.
fn cut_through(filler: Option<u32>, across: f64) -> Cut {
    Cut {
        corner: [1000.0, 0.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 0.0, 1.0],
        size: [900.0, 2100.0, across],
        opening: 1,
        filler,
    }
}

#[test]
fn a_filled_opening_through_the_wall_leaves_the_wall_to_its_door() {
    let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
    let items = vec![door_at(7, 1000.0)];
    assert_eq!(
        openings_ok(&plan, &[cut_through(Some(7), 200.0)], &items),
        Ok(())
    );
}

#[test]
fn an_unfilled_or_niche_opening_keeps_the_wall_a_solid() {
    let plan = wall_of(&prism(rectangle(0.0), [0.0, 0.0, 1.0])).expect("a wall");
    let items = vec![door_at(7, 1000.0)];
    assert!(openings_ok(&plan, &[cut_through(None, 200.0)], &items).is_err());
    assert!(openings_ok(&plan, &[cut_through(Some(7), 100.0)], &items).is_err());
}

#[test]
fn a_slab_with_an_opening_through_it_loses_the_opening_from_its_area() {
    let outer = vec![
        [0.0, 0.0, 0.0],
        [4000.0, 0.0, 0.0],
        [4000.0, 2000.0, 0.0],
        [0.0, 2000.0, 0.0],
    ];
    let slab = Prism {
        outer: Outline::Polygon(outer),
        holes: Vec::new(),
        direction: [0.0, 0.0, 1.0],
        depth: 200.0,
        simplified: None,
        cuts: vec![Cut {
            corner: [500.0, 500.0, 0.0],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            size: [1000.0, 1000.0, 200.0],
            opening: 2,
            filler: None,
        }],
        clips: Vec::new(),
    };
    let plan = slab_of(&slab).expect("a slab");
    assert!((plan.area() - (8e6 - 1e6)).abs() < 1.0, "{}", plan.area());
}

#[test]
fn an_l_slab_with_a_square_hole_has_the_area_of_its_outline_less_the_hole() {
    let outer = vec![
        [0.0, 0.0, 0.0],
        [4000.0, 0.0, 0.0],
        [4000.0, 2000.0, 0.0],
        [2000.0, 2000.0, 0.0],
        [2000.0, 4000.0, 0.0],
        [0.0, 4000.0, 0.0],
    ];
    let square = vec![
        [500.0, 500.0, 0.0],
        [1500.0, 500.0, 0.0],
        [1500.0, 1500.0, 0.0],
        [500.0, 1500.0, 0.0],
    ];
    let slab = Prism {
        outer: Outline::Polygon(outer),
        holes: vec![Outline::Polygon(square)],
        direction: [0.0, 0.0, 1.0],
        depth: 200.0,
        simplified: None,
        cuts: Vec::new(),
        clips: Vec::new(),
    };
    let plan = slab_of(&slab).expect("a slab");
    assert_eq!(plan.thickness, 200.0);
    assert!((plan.area() - 11e6).abs() < 1.0, "{}", plan.area());
}

/// A wall plan along x from `x0` to `x1` at `y`, 200 mm thick and 2700 high.
fn wall_along(x0: f64, x1: f64, y: f64) -> WallPlan {
    WallPlan {
        start: [x0, y, 0.0],
        end: [x1, y, 0.0],
        base: 0.0,
        height: 2700.0,
        thickness: 200.0,
    }
}

#[test]
fn a_door_goes_to_the_wall_the_file_names_even_when_another_wall_is_nearer() {
    // Two overlapping walls at a junction. The door's centre is 40 mm from wall B's centre line and
    // 60 mm from A's, so the nearest wall is B; the file says the door is in A, and A must get it.
    let walls = [wall_along(0.0, 2000.0, 0.0), wall_along(0.0, 2000.0, 100.0)];
    let ids = [10_u64, 11];
    let wall_items = [1_u32, 2];
    let mut doc = Document::default();
    doc.set_unit(curva_document::Unit::Millimetres, false);
    let mut door = door_at(7, 1000.0);
    door.origin = [1000.0, 60.0, 0.0];
    door.host = Some(1);
    let mut simplified = BTreeMap::new();
    let made = hosted_opening(
        &mut doc,
        &door,
        &walls,
        &ids,
        &wall_items,
        &mut simplified,
        1.0,
    )
    .expect("the door is hosted");
    let host = doc.opo_object(made).and_then(|o| o.host).expect("a host");
    assert_eq!(host.wall, 10, "the wall the file names, not the nearest");
    assert!((host.distance - 1450.0).abs() < 1e-9, "{}", host.distance);
}

#[test]
fn a_slab_whose_opening_could_not_be_cut_stays_a_solid_and_is_not_made_a_slab() {
    use curva_ifc::import::{Outline, Prism};
    let flat = Prism {
        outer: Outline::Polygon(vec![
            [0.0, 0.0, 0.0],
            [1000.0, 0.0, 0.0],
            [1000.0, 1000.0, 0.0],
            [0.0, 1000.0, 0.0],
        ]),
        holes: Vec::new(),
        direction: [0.0, 0.0, 1.0],
        depth: 200.0,
        simplified: None,
        clips: Vec::new(),
        cuts: Vec::new(),
    };
    assert!(slab_of(&flat).is_some(), "an exact slab is made");
    let mut refused = flat.clone();
    refused.simplified = Some("an opening that could not be cut".to_owned());
    assert!(
        slab_of(&refused).is_none(),
        "a simplified slab is left a solid"
    );
}

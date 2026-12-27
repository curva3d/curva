//! `Slab` (spec `docs/specs/slabs.md`): click the corners of the outline and press Enter, or choose
//! `Curves` and pick closed polylines, where one inside another is a hole. After each outline's
//! Enter the command asks for the next one, until an Enter with no corners ends it. The preview is the real
//! slab. Options: `Offset`, up or down from the height drawn on, and `Reference`, the face that
//! sits there.

use super::wall::OFFSET;
use crate::Message;
use crate::commands::arguments::{objects, point};
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef, Value};
use curva_architecture::slab_spaces::{FOLLOWS_SPACE, space_outline};
use curva_architecture::slab_walls::{
    Edge, FOLLOWS, courtyard_walls, courtyards_value, holes_for_record, record_value, walls_outline,
};
use curva_architecture::slabs::{self, BOUNDARY, SLAB_TYPE};
use curva_architecture::walls::WALL_TYPE;
use curva_document::Shape;
use curva_document::follows_walls::{COURTYARDS_KEY, Courtyard, FollowsWalls, loop_holds};
use curva_document::levels::OnLevel;
use curva_document::opo::OpoObject;
use curva_document::spaces::OUTLINE_KEY;
use curva_kernel::{Curve, Point};

const REFERENCE: &str = "Reference";
const CURVES: &str = "Curves";
const FROM_WALLS: &str = "FromWalls";
const FROM_SPACES: &str = "FromSpaces";
const PLACE: &str = "Place";
const CEILING_HEIGHT: &str = "Height";
const PLACES: [&str; 2] = ["Floor", "Ceiling"];
const SPACES: &str = "prompt.slab.spaces";
const EDGE: &str = "Edge";
const WALLS: &str = "prompt.slab.walls";
const START: &str = "prompt.slab.start";
const NEXT: &str = "prompt.slab.next";
const COURTYARD: &str = "Courtyard";
const COURTYARD_POINT: &str = "prompt.slab.courtyard";

/// The `Reference` option's names, with OPO's own for each.
const FACES: [(&str, &str); 3] = [
    ("Top", "top"),
    ("CoreTop", "core_top"),
    ("Bottom", "bottom"),
];

/// The recipe.
#[derive(Default)]
pub struct Slab;

/// A slab's outline and the holes in it.
pub(crate) struct Floor {
    pub(crate) outline: Vec<Point>,
    pub(crate) holes: Vec<Vec<Point>>,
}

impl Recipe for Slab {
    const NAME: &'static str = "slab";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(REFERENCE, "Top"),
        OptionDef::mode(CURVES),
        OptionDef::mode(FROM_WALLS),
        OptionDef::toggle(COURTYARD, false),
        OptionDef::name(EDGE, "OuterFace"),
        OptionDef::mode(FROM_SPACES),
        OptionDef::name(PLACE, "Floor"),
        OptionDef::signed_distance(CEILING_HEIGHT, 2500.0),
        OptionDef::undo(),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        if option == EDGE {
            return Some(EDGES.iter().map(|name| (*name).to_owned()).collect());
        }
        if option == PLACE {
            return Some(PLACES.iter().map(|name| (*name).to_owned()).collect());
        }
        (option == REFERENCE).then(|| FACES.iter().map(|(name, _)| (*name).to_owned()).collect())
    }

    fn steps(&self, cx: &Context<'_>) -> Vec<StepDef> {
        if cx.mode == Some(FROM_SPACES) {
            // Spaces picked, or an Enter with none picked for every space.
            return vec![StepDef::objects(SPACES).optional().offering(&[
                PLACE,
                OFFSET,
                CEILING_HEIGHT,
            ])];
        }
        if cx.mode == Some(FROM_WALLS) {
            // Walls picked, or an Enter with none picked for every wall on the current level. With the
            // Courtyard option on, one more point, inside a courtyard the walls leave open.
            let mut steps = vec![
                StepDef::objects(WALLS)
                    .walls()
                    .optional()
                    .offering(&[EDGE, COURTYARD]),
            ];
            if cx.toggle(COURTYARD) {
                steps.push(StepDef::point(COURTYARD_POINT).optional());
            }
            return steps;
        }
        if cx.mode == Some(CURVES) {
            return vec![
                StepDef::objects("prompt.slab.curves")
                    .curves()
                    .offering(&[OFFSET, REFERENCE]),
            ];
        }
        let values = cx.values;
        // One step for each answer so far: a corner, or the Enter that closed an outline.
        let mut steps: Vec<StepDef> = (0..values.len())
            .map(|i| {
                let starts = i == 0 || values[i - 1] == Value::Empty;
                StepDef::point(if starts { START } else { NEXT })
            })
            .collect();
        // An Enter with nothing drawn since the last outline's Enter ends the command.
        let ended = matches!(values.last(), Some(Value::Empty))
            && (values.len() == 1 || values[values.len() - 2] == Value::Empty);
        if ended {
            return steps;
        }
        let run = corners_since_enter(values);
        let pending = match values.last() {
            None => StepDef::point(START),
            // After an outline's Enter, a corner starts the next one, and an Enter ends the command.
            Some(Value::Empty) => StepDef::point(START).optional(),
            Some(_) => {
                let mut step = StepDef::point(NEXT);
                if let Some(last) = run.last() {
                    step = step.from(*last);
                }
                if run.len() >= 3 {
                    step = step.optional();
                }
                step
            }
        };
        let offered: &[&'static str] = if values.is_empty() {
            &[OFFSET, REFERENCE, CURVES]
        } else {
            &[OFFSET, REFERENCE, "Undo"]
        };
        steps.push(pending.offering(offered));
        steps
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let mut side: Option<Curve> = None;
        // The space each floor was made from, when made from spaces.
        let mut space_ids: Vec<u64> = Vec::new();
        let courtyard = if cx.mode == Some(FROM_WALLS) {
            courtyard_of(cx)?
        } else {
            None
        };
        let courtyard_record = courtyard.as_ref().map(|(at, own)| Courtyard {
            point: *at,
            walls: own.clone(),
        });
        let floors = if cx.mode == Some(CURVES) {
            picked(cx, "error.slab.closed")?
        } else if cx.mode == Some(FROM_WALLS) {
            from_walls(cx, courtyard.as_ref())?
        } else if cx.mode == Some(FROM_SPACES) {
            let (floors, ids) = from_spaces(cx)?;
            space_ids = ids;
            floors
        } else {
            let open = matches!(cx.values.last(), Some(value) if *value != Value::Empty);
            let outlines = outlines(cx.values);
            let count = outlines.len();
            let mut floors = Vec::new();
            for (i, outline) in outlines.into_iter().enumerate() {
                if outline.len() >= 3 {
                    floors.push(Floor {
                        outline,
                        holes: Vec::new(),
                    });
                } else if cx.previewing && open && i + 1 == count {
                    // Too few corners for a slab: the preview shows the side drawn so far.
                    side = Curve::polyline(outline, false).ok();
                }
            }
            floors
        };
        let mut add: Vec<Shape> = side.map(Shape::Curve).into_iter().collect();
        if floors.is_empty() {
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        // Slabs are drawn on the current level, at its height.
        let level = cx.doc.state().levels.current();
        let mut floors = floors;
        if let Some(level) = level {
            let points = floors.iter_mut().flat_map(|floor| {
                floor
                    .outline
                    .iter_mut()
                    .chain(floor.holes.iter_mut().flatten())
            });
            points.for_each(|p| p[2] = level.elevation);
        }
        let unit = cx.doc.state().unit.millimetres();
        let values = if cx.mode == Some(FROM_SPACES) {
            place_values(cx, unit)
        } else {
            settings(cx, unit)
        };
        // A slab made from walls keeps the record of the walls it follows.
        let follows = (cx.mode == Some(FROM_WALLS)).then(|| FollowsWalls {
            walls: outer_walls(cx, courtyard.as_ref()),
            measure: edge_of(cx).measure(),
            offset: 0.0,
        });
        for (index, floor) in floors.iter().enumerate() {
            let solids = slabs::solids(&floor.outline, &floor.holes, &values, unit)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            if cx.previewing {
                add.extend(solids.into_iter().map(Shape::Body));
                continue;
            }
            let mut slab = OpoObject::new(SLAB_TYPE).with_input(BOUNDARY, floor.outline.clone());
            for (n, hole) in floor.holes.iter().enumerate() {
                slab = slab.with_input(&slabs::hole(n), hole.clone());
            }
            slab.values.clone_from(&values);
            if let Some(label) = space_ids.get(index) {
                slab.values.insert(
                    FOLLOWS_SPACE.to_owned(),
                    curva_architecture::slab_spaces::space_value(*label),
                );
            }
            if let Some(record) = &courtyard_record {
                slab.values.insert(
                    COURTYARDS_KEY.to_owned(),
                    courtyards_value(std::slice::from_ref(record)),
                );
            }
            if let Some(record) = &follows {
                slab.values.insert(FOLLOWS.to_owned(), record_value(record));
            }
            slab.level = level.map(|level| OnLevel {
                id: level.id,
                reaches_above: false,
            });
            add.push(Shape::Opo(slab));
        }
        Ok(Made {
            add,
            message: (!cx.previewing).then(|| Message::new("done.slab")),
            ..Made::default()
        })
    }
}

/// The `Edge` option's names: the outer face, the centre line and the inner face.
const EDGES: [&str; 3] = ["OuterFace", "Center", "Inner"];

/// The walls a FromWalls slab is made from: those picked, or else every wall on the current level,
/// or on no level when there is none.
fn walls_picked(cx: &Context<'_>) -> Vec<u64> {
    let picked = objects(cx, 0);
    if !picked.is_empty() {
        return picked.to_vec();
    }
    if let Some(level) = cx.doc.state().levels.current() {
        return cx.doc.state().levels.walls_on_level(level.id);
    }
    cx.doc
        .state()
        .objects
        .iter()
        .filter(|o| matches!(&o.shape, Shape::Opo(x) if x.opo_type == WALL_TYPE))
        .map(|o| o.id)
        .collect()
}

/// The floors of the spaces picked, or of every space when none is picked, each its own boundary,
/// with the label of the space each came from.
fn from_spaces(cx: &Context<'_>) -> Result<(Vec<Floor>, Vec<u64>), Message> {
    let is_space = |id: u64| {
        cx.doc
            .state()
            .objects
            .iter()
            .any(|o| o.id == id && o.user_text.contains_key(OUTLINE_KEY))
    };
    let picked = objects(cx, 0);
    let labels: Vec<u64> = if picked.is_empty() {
        cx.doc
            .state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(OUTLINE_KEY))
            .map(|o| o.id)
            .collect()
    } else {
        picked.iter().copied().filter(|&id| is_space(id)).collect()
    };
    let mut floors = Vec::new();
    let mut ids = Vec::new();
    for label in labels {
        let Some(outline) = space_outline(cx.doc, label).filter(|o| o.len() >= 3) else {
            continue;
        };
        // The space's holes (courtyards, shafts, cores) are the slab's holes, so the slab leaves them out.
        floors.push(Floor {
            outline,
            holes: curva_architecture::slab_spaces::space_holes(cx.doc, label),
        });
        ids.push(label);
    }
    Ok((floors, ids))
}

/// The values of a slab placed by the Place option: a floor's top at the level, raised by the Offset;
/// a ceiling's underside at the Height above the level.
fn place_values(cx: &Context<'_>, unit: f64) -> slabs::Values {
    if cx.name(PLACE) == "Ceiling" {
        slabs::values("bottom", cx.number(CEILING_HEIGHT) * unit)
    } else {
        slabs::values("top", cx.number(OFFSET) * unit)
    }
}

/// The edge the `Edge` option names; the outer face when it names none.
fn edge_of(cx: &Context<'_>) -> Edge {
    match cx.name(EDGE).as_str() {
        "Center" => Edge::Center,
        "Inner" => Edge::Inner,
        _ => Edge::OuterFace,
    }
}

/// The floors of the walls picked, or of every wall on the current level when none is picked, each
/// outline at the edge the `Edge` option names.
fn from_walls(
    cx: &Context<'_>,
    courtyard: Option<&(Point, Vec<u64>)>,
) -> Result<Vec<Floor>, Message> {
    let walls = outer_walls(cx, courtyard);
    let loops = walls_outline(cx.doc, &walls, edge_of(cx))
        .map_err(|e| Message::with("error.geometry", vec![e]))?;
    // A courtyard's hole goes to the outline that holds it, and to no other.
    let hole = match courtyard {
        Some((at, own)) => holes_for_record(
            cx.doc,
            &[Courtyard {
                point: *at,
                walls: own.clone(),
            }],
        )
        .map_err(|e| Message::with("error.geometry", vec![e]))?,
        None => Vec::new(),
    };
    Ok(loops
        .into_iter()
        .map(|outline| {
            let holes = hole
                .iter()
                .filter(|h| h.first().is_some_and(|p| loop_holds(&outline, *p)))
                .cloned()
                .collect();
            Floor { outline, holes }
        })
        .collect())
}

/// The courtyard the Courtyard option asks for: the point picked after the walls, and the walls of the smallest
/// loop that holds it. `None` when the option is off or no point was picked.
fn courtyard_of(cx: &Context<'_>) -> Result<Option<(Point, Vec<u64>)>, Message> {
    if !cx.toggle(COURTYARD) {
        return Ok(None);
    }
    let Some(at) = point(cx, 1) else {
        return Ok(None);
    };
    let walls = courtyard_walls(cx.doc, &walls_picked(cx), at)
        .map_err(|e| Message::with("error.geometry", vec![e]))?;
    if walls.is_empty() {
        return Err(Message::new("error.slab.courtyard"));
    }
    Ok(Some((at, walls)))
}

/// The walls the outline is made from: those picked, without a courtyard's own walls.
fn outer_walls(cx: &Context<'_>, courtyard: Option<&(Point, Vec<u64>)>) -> Vec<u64> {
    let walls = walls_picked(cx);
    match courtyard {
        Some((_, own)) => walls.into_iter().filter(|w| !own.contains(w)).collect(),
        None => walls,
    }
}

/// The settings the options ask for: only what differs from the type's own.
fn settings(cx: &Context<'_>, unit: f64) -> slabs::Values {
    let typed = cx.name(REFERENCE);
    let face = FACES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&typed));
    slabs::new_values(
        face.map_or("top", |(_, face)| face),
        cx.number(OFFSET) * unit,
    )
}

/// The slabs of the picked curves: each outline that lies in no other, with those inside it as its
/// holes. Fails when a picked curve is not a closed flat polyline.
pub(crate) fn picked(cx: &Context<'_>, closed: &'static str) -> Result<Vec<Floor>, Message> {
    let mut rings = Vec::new();
    for &id in objects(cx, 0) {
        let curve = cx
            .doc
            .state()
            .objects
            .iter()
            .find(|o| o.id == id)
            .and_then(|o| o.shape.curve());
        let ring = curve.and_then(ring);
        rings.push(ring.ok_or_else(|| Message::new(closed))?);
    }
    // A ring lies in another when its first corner does; picked outlines do not cross.
    let inside: Vec<Vec<usize>> = (0..rings.len())
        .map(|i| {
            (0..rings.len())
                .filter(|&j| j != i && contains(&rings[j], rings[i][0]))
                .collect()
        })
        .collect();
    let floors = (0..rings.len())
        // Rings at an even depth are outlines; those one deeper are their holes.
        .filter(|&i| inside[i].len().is_multiple_of(2))
        .map(|i| Floor {
            outline: rings[i].clone(),
            holes: (0..rings.len())
                .filter(|&h| inside[h].len() == inside[i].len() + 1 && inside[h].contains(&i))
                .map(|h| rings[h].clone())
                .collect(),
        })
        .collect();
    Ok(floors)
}

/// The outlines drawn so far: the corners between one Enter and the next, the open one last. An
/// Enter with no corners closes nothing.
fn outlines(values: &[Value]) -> Vec<Vec<Point>> {
    let mut outlines = Vec::new();
    let mut run = Vec::new();
    for value in values {
        if *value == Value::Empty {
            if !run.is_empty() {
                outlines.push(std::mem::take(&mut run));
            }
        } else if let Some(p) = value.point() {
            run.push(p);
        }
    }
    if !run.is_empty() {
        outlines.push(run);
    }
    outlines
}

/// The corners since the last Enter, which closed the outline before them.
fn corners_since_enter(values: &[Value]) -> Vec<Point> {
    let start = values
        .iter()
        .rposition(|v| *v == Value::Empty)
        .map_or(0, |i| i + 1);
    values[start..].iter().filter_map(Value::point).collect()
}

/// The corners of a closed flat polyline, the last not repeating the first.
pub(crate) fn ring(curve: &Curve) -> Option<Vec<Point>> {
    let Curve::Polyline { points, closed } = curve else {
        return None;
    };
    let mut points = points.clone();
    let repeated =
        points.len() > 1 && curva_kernel::gap(points[0], points[points.len() - 1]) < 1e-9;
    if repeated {
        points.pop();
    }
    let z = points.first()?[2];
    let flat = points.iter().all(|p| (p[2] - z).abs() < 1e-9);
    ((*closed || repeated) && flat && points.len() >= 3).then_some(points)
}

/// Whether `p` is inside the outline `ring`, in plan.
pub(crate) fn contains(ring: &[Point], p: Point) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1])
        {
            inside = !inside;
        }
    }
    inside
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::OpoObject;

    fn slabs(doc: &Document) -> Vec<OpoObject> {
        doc.state()
            .objects
            .iter()
            .filter_map(|o| doc.opo_object(o.id))
            .cloned()
            .collect()
    }

    #[test]
    fn corners_and_enter_make_a_slab() {
        let mut doc = Document::default();
        // The first Enter closes the outline; the command then waits for the next, until Enter.
        let processor = run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", ""],
        );
        assert!(processor.is_running());
        let processor = run(
            &mut doc,
            &["slab", "0,0", "6000,0", "6000,4000", "0,4000", "", ""],
        );
        assert!(!processor.is_running());
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1);
        assert_eq!(slabs[0].opo_type, "IfcSlab");
        assert_eq!(slabs[0].inputs["boundary"].len(), 4);
        // A new slab is made with the newer object, and no other setting is changed.
        assert_eq!(slabs[0].values.len(), 1, "{:?}", slabs[0].values);
        assert_eq!(slabs[0].values["object_version"], "IfcSlab-newer");
        assert!(slabs[0].built.is_some());
    }

    #[test]
    fn the_reference_and_offset_are_kept_with_the_slab() {
        let mut doc = Document::default();
        run(
            &mut doc,
            &[
                "slab",
                "reference",
                "bottom",
                "offset",
                "-200",
                "0,0",
                "6000,0",
                "6000,4000",
                "",
                "",
            ],
        );
        let slabs = slabs(&doc);
        assert_eq!(slabs[0].values["reference"], "bottom");
        assert_eq!(slabs[0].values["elevation_offset"], -0.2);
    }

    #[test]
    fn each_enter_asks_for_the_next_slab_until_an_enter_with_no_corners_ends_it() {
        let mut doc = Document::default();
        let processor = run(
            &mut doc,
            &[
                "slab",
                "0,0",
                "6000,0",
                "6000,4000",
                "0,4000",
                "",
                "10000,0",
                "12000,0",
                "12000,2000",
                "10000,2000",
                "",
                "",
            ],
        );
        assert!(!processor.is_running());
        assert_eq!(slabs(&doc).len(), 2, "one slab for each outline");
    }

    #[test]
    fn a_curve_inside_another_is_its_hole() {
        let mut doc = Document::default();
        run(&mut doc, &["rectangle", "0,0", "6000,4000"]);
        run(&mut doc, &["rectangle", "1000,1000", "2000,2000"]);
        let ids: Vec<u64> = doc.state().objects.iter().map(|o| o.id).collect();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "slab");
        processor.submit(&mut doc, "curves");
        doc.select(&ids);
        processor.submit(&mut doc, "");
        let slabs = slabs(&doc);
        assert_eq!(slabs.len(), 1, "one slab with a hole");
        assert_eq!(slabs[0].inputs["hole 0"].len(), 4);
        assert!(slabs[0].built.is_some());
    }

    #[test]
    fn a_slab_is_drawn_on_the_current_level_and_moves_with_it() {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground floor", 0.0).expect("a level");
        let first = doc.add_level("First floor", 3000.0).expect("a level");
        doc.set_current_level(first);
        run(&mut doc, &["slab", "0,0", "6000,0", "6000,4000", "", ""]);
        let slab = slabs(&doc).remove(0);
        assert_eq!(slab.level.map(|l| l.id), Some(first));
        assert_eq!(slab.inputs["boundary"][0][2], 3000.0);
        doc.set_level_elevation(first, 3500.0);
        assert_eq!(slabs(&doc)[0].inputs["boundary"][2][2], 3500.0);
        let id = doc.state().objects.last().expect("the slab").id;
        assert!(doc.put_on_level(id, Some(ground)));
        assert_eq!(slabs(&doc)[0].inputs["boundary"][1][2], 0.0);
        assert!(!slabs(&doc)[0].values.contains_key("elevation_offset"));
    }

    #[test]
    fn the_preview_shows_the_slab_before_it_is_made() {
        let mut doc = Document::default();
        let mut processor = crate::Processor::default();
        for typed in ["slab", "0,0", "6000,0"] {
            processor.submit(&mut doc, typed);
        }
        let shown = processor.preview(&doc, Some([6000.0, 4000.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert!(
            doc.state().objects.is_empty(),
            "the preview changed the model"
        );
    }
}

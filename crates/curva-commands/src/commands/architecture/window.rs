//! `Window` (spec `docs/specs/windows.md`): move over a wall and the window follows the pointer
//! along it, already cut in; a click places it. A typed number places it that far from the nearer
//! end of the wall under the pointer. It faces the side of the wall the pointer is on, `Flip` the
//! other side. Options: `Width`, `Height` and `Sill` (above the wall's base), `Panels` side by
//! side, `Opens` (how they open) and `Hinge`.
//!
//! The window belongs to its wall, as a door does.

use super::openings::{
    ALIGNMENT, HORIZONTAL, OFFSET, VERTICAL, frame_offset, place, shared_choices, sill_mm,
};
use crate::Message;
use crate::recipe::{Context, Made, OptionDef, Recipe, StepDef};
use curva_architecture::builder::door_preview;
use curva_architecture::doors::DoorSize;
use curva_architecture::library_inputs;
use curva_architecture::library_versions;
use curva_architecture::windows::{Kind, Opens, WINDOW_TYPE, Window as Shaped};
use curva_document::Shape;
use curva_document::opo::{Host, OpoObject};

const WIDTH: &str = "Width";
const HEIGHT: &str = "Height";
const SILL: &str = "Sill";
const PANELS: &str = "Panels";
const OPENS: &str = "Opens";
const HINGE: &str = "Hinge";
const FLIP: &str = "Flip";
/// The shape of the opening (the library's `outline_mode`).
const SHAPE: &str = "Shape";

/// The window type's own width, height and sill, in millimetres, and its number of panels.
const TYPE_SIZE: [f64; 3] = [1200.0, 1350.0, 900.0];
const TYPE_PANELS: u32 = 2;

/// The recipe.
#[derive(Default)]
pub struct Window;

impl Recipe for Window {
    const NAME: &'static str = "window";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::distance(WIDTH, TYPE_SIZE[0], false),
        OptionDef::distance(HEIGHT, TYPE_SIZE[1], false),
        OptionDef::distance(SILL, TYPE_SIZE[2], true),
        OptionDef::whole(PANELS, TYPE_PANELS, 1, 3),
        OptionDef::name(OPENS, "Side"),
        OptionDef::name(HINGE, "Left"),
        OptionDef::toggle(FLIP, false),
        OptionDef::name(SHAPE, "Rectangle"),
        OptionDef::name(ALIGNMENT, "Center"),
        OptionDef::signed_distance(OFFSET, 0.0),
        OptionDef::name(HORIZONTAL, "Center"),
        OptionDef::name(VERTICAL, "Bottom"),
    ];

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        let names: &[&str] = match option {
            // The names VisualARQ uses for a window's leaves. TiltTurn is not one of them.
            OPENS => &["Fixed", "Side", "Sliding", "Awning", "Hopper"],
            HINGE => &["Left", "Right"],
            SHAPE => return library_inputs::choice_labels("outline_mode"),
            _ => return shared_choices(option),
        };
        Some(names.iter().map(|&name| name.to_owned()).collect())
    }

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        let offered = &[
            WIDTH, HEIGHT, SILL, PANELS, OPENS, HINGE, FLIP, ALIGNMENT, OFFSET, HORIZONTAL,
            VERTICAL, SHAPE,
        ];
        vec![StepDef::point_or_number("prompt.window.place").offering(offered)]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        let width = cx.number(WIDTH) * cx.doc.state().unit.millimetres();
        let Some((pick, distance)) = place(cx, width) else {
            return if cx.previewing || cx.values.is_empty() {
                Ok(Made::default())
            } else {
                Err(Message::new("error.door.no_wall"))
            };
        };
        let size = size(cx, pick.wall);
        let host = Host {
            hinge_flipped: cx.name(HINGE).eq_ignore_ascii_case("Right"),
            // Not flipped, a window faces the left of its wall's path.
            swing_flipped: (!pick.left) != cx.toggle(FLIP),
            ..Host::new(pick.wall, distance)
        };
        if cx.previewing {
            let add = door_preview(cx.doc, host.wall, host, size)
                .map_err(|e| Message::with("error.geometry", vec![e.to_string()]))?;
            return Ok(Made {
                add,
                ..Made::default()
            });
        }
        let mut window = OpoObject::new(WINDOW_TYPE).hosted(host);
        window.values = size.values();
        Ok(Made {
            add: vec![Shape::Opo(window)],
            message: Some(Message::new("done.window")),
            ..Made::default()
        })
    }
}

/// The size and make the options ask for, in millimetres: what differs from the type's, and always
/// how it opens, as the type's two panels differ from each other. `wall` is the wall it goes in,
/// whose thickness `Alignment` needs.
fn size(cx: &Context<'_>, wall: u64) -> DoorSize {
    let unit = cx.doc.state().unit.millimetres();
    let own = |mm: f64, of_type: f64| ((mm - of_type).abs() > 1e-6).then_some(mm);
    let panels = cx.number(PANELS).round() as u32;
    let opens = match cx.name(OPENS).to_ascii_lowercase().as_str() {
        "fixed" => Opens::Fixed,
        "tiltturn" => Opens::TiltTurn,
        "sliding" => Opens::Sliding,
        "awning" => Opens::Awning,
        "hopper" => Opens::Hopper,
        _ => Opens::Side,
    };
    let height = cx.number(HEIGHT) * unit;
    DoorSize {
        width: own(cx.number(WIDTH) * unit, TYPE_SIZE[0]),
        height: own(height, TYPE_SIZE[1]),
        kind: Kind::Window(Shaped {
            sill: own(sill_mm(cx, height), TYPE_SIZE[2]),
            panels: (panels != TYPE_PANELS)
                .then(|| u8::try_from(panels).ok())
                .flatten(),
            opens: Some(opens),
            offset: frame_offset(cx, wall),
        }),
        // A new window is the newest version, with the shape the option makes.
        choices: library_inputs::picked_values(
            WINDOW_TYPE,
            &[(
                "outline_mode",
                library_inputs::value_of_label(&cx.name(SHAPE)),
            )],
        ),
        version: Some(library_versions::CURRENT.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_document::Document;
    use curva_document::opo::Host;

    /// A document with one wall along x, 5000 long.
    fn with_wall() -> Document {
        let mut doc = Document::default();
        run(&mut doc, &["wall", "0,0", "5000,0", ""]);
        doc
    }

    fn last(doc: &Document) -> curva_document::opo::OpoObject {
        let id = doc.state().objects.last().expect("an object").id;
        doc.opo_object(id).expect("an OPO object").clone()
    }

    fn host(doc: &Document) -> Host {
        last(doc).host.expect("in a wall")
    }

    #[test]
    fn a_click_by_a_wall_puts_a_window_in_it() {
        let mut doc = with_wall();
        let processor = run(&mut doc, &["window", "2000,300"]);
        assert!(!processor.is_running());
        let window = last(&doc);
        assert_eq!(window.opo_type, "window-casement");
        assert_eq!(window.values["panel_1_operation"], "side_left");
        assert_eq!(window.values["panel_2_operation"], "side_right");
        assert!(!window.values.contains_key("width"), "the type's own");
        assert!(window.built.is_some());
        let host = host(&doc);
        assert_eq!(host.distance, 2000.0);
        assert!(!host.swing_flipped && !host.hinge_flipped);
    }

    #[test]
    fn the_options_are_kept_with_the_window_and_keep_it_in_the_wall() {
        let mut doc = with_wall();
        run(
            &mut doc,
            &[
                "window", "width", "1800", "sill", "1000", "panels", "3", "opens", "fixed", "flip",
                "yes", "4900,300",
            ],
        );
        let window = last(&doc);
        assert_eq!(window.values["width"], 1.8);
        assert_eq!(window.values["sill_height"], 1.0);
        assert_eq!(window.values["panels"], 3);
        assert_eq!(window.values["panel_3_operation"], "fixed");
        assert!(window.built.is_some());
        let host = host(&doc);
        // Half its width and a little from the end.
        assert_eq!(host.distance, 4050.0);
        assert!(host.swing_flipped);
    }

    #[test]
    fn a_moved_window_slides_along_its_wall_and_keeps_its_sill() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "2000,300"]);
        let id = doc.state().objects.last().expect("the window").id;
        doc.select(&[id]);
        run(&mut doc, &["move", "0,0", "500,700"]);
        let window = last(&doc);
        assert_eq!(host(&doc).distance, 2500.0, "only along the wall");
        assert!(!window.values.contains_key("sill_height"));
        assert!(window.built.is_some());
    }

    #[test]
    fn away_from_walls_nothing_is_placed() {
        let mut doc = with_wall();
        run(&mut doc, &["window", "2000,3000"]);
        assert_eq!(doc.state().objects.len(), 1);
    }

    #[test]
    fn the_preview_shows_the_window_cut_into_the_wall() {
        let mut doc = with_wall();
        let mut processor = crate::Processor::default();
        processor.submit(&mut doc, "window");
        let shown = processor.preview(&doc, Some([2000.0, 300.0, 0.0]), "");
        assert!(!shown.is_empty());
        assert_eq!(
            doc.state().objects.len(),
            1,
            "the preview changed the model"
        );
    }
}

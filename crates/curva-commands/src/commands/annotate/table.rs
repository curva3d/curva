//! `Table`: a schedule of one kind of object: one row per object, its values as the columns, a
//! total of the measures, and grid lines, placed where picked. The title keeps what it lists, and
//! the document draws the grid again when a value or an object changes (`curva_document::schedule`;
//! spec `visualarq-documentation.md` §2: `Table`).

use crate::Message;
use crate::commands::annotate::text::usual_height;
use crate::commands::arguments::point;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_architecture::{doors, members, slabs, walls, windows};
use curva_document::Shape;
use curva_document::annotation::{Annotation, Text, TextAlign};
use curva_document::schedule::{SPACE_KIND, Spec};

const KIND: &str = "Kind";
const FIELDS: &str = "Fields";
const GROUP: &str = "Group";
const LEVEL: &str = "Level";

/// The kinds a table can list: its name, and what it lists (`Space`, or an OPO type).
const KINDS: [(&str, &str); 7] = [
    ("Spaces", SPACE_KIND),
    ("Doors", doors::DOOR_TYPE),
    ("Windows", windows::WINDOW_TYPE),
    ("Walls", walls::WALL_TYPE),
    ("Columns", members::COLUMN_TYPE),
    ("Beams", members::BEAM_TYPE),
    ("Slabs", slabs::SLAB_TYPE),
];

/// The recipe.
#[derive(Default)]
pub struct Table;

impl Recipe for Table {
    const NAME: &'static str = "table";
    /// `Kind`: what to list. `Fields`: its columns, comma apart; empty for the kind's own.
    /// `Group`: `Yes` to make one row of objects with the same values, with their count. `Level`:
    /// `Current` to list the current level only.
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(KIND, "Spaces"),
        OptionDef::name(FIELDS, ""),
        OptionDef::name(GROUP, "No"),
        OptionDef::name(LEVEL, "All"),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::point("prompt.table.place")]
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let Some(at) = point(cx, 0) else {
            return Ok(Made::default());
        };
        let kind_name = cx.name(KIND);
        let Some(&(label, kind)) = KINDS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&kind_name))
        else {
            return Err(Message::new("error.table.kind"));
        };
        let spec = Spec {
            kind: kind.to_owned(),
            fields: fields(&cx.name(FIELDS), kind),
            group: cx.name(GROUP).eq_ignore_ascii_case("Yes"),
            level: (cx.name(LEVEL).eq_ignore_ascii_case("Current"))
                .then(|| {
                    cx.doc
                        .state()
                        .levels
                        .current()
                        .map(|level| level.name.clone())
                        .unwrap_or_default()
                })
                .filter(|level| !level.is_empty()),
        };
        let [x, y] = cx.plane();
        let mut made = Made::default();
        made.add.push(Shape::Annotation(Annotation::Text(Text {
            content: label.to_owned(),
            origin: at,
            x,
            y,
            height: usual_height(cx.doc),
            font: None,
            align: TextAlign::Left,
            style: cx.doc.current_annotation_style(),
        })));
        made.edits.push(Edit::UserText(vec![(0, spec.user_text())]));
        Ok(made)
    }
}

/// The columns a table lists: those given, else the kind's own.
fn fields(given: &str, kind: &str) -> Vec<String> {
    let listed: Vec<String> = given
        .split(',')
        .map(str::trim)
        .filter(|field| !field.is_empty())
        .map(str::to_owned)
        .collect();
    if !listed.is_empty() {
        listed
    } else if kind == SPACE_KIND {
        ["Name", "Area", "Perimeter", "Level"]
            .map(str::to_owned)
            .to_vec()
    } else {
        ["Type", "Style"].map(str::to_owned).to_vec()
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::run;
    use curva_architecture::{doors, windows};
    use curva_document::annotation::Annotation;
    use curva_document::opo::OpoObject;
    use curva_document::schedule::OWNER_KEY;
    use curva_document::{Document, Shape};
    use curva_kernel::Curve;

    fn rectangle(doc: &mut Document, width: f64, height: f64) -> u64 {
        let corners = vec![
            [0.0, 0.0, 0.0],
            [width, 0.0, 0.0],
            [width, height, 0.0],
            [0.0, height, 0.0],
        ];
        doc.add(Curve::polyline(corners, true).unwrap())
    }

    /// The words of every cell of the schedules in the model.
    fn cells(doc: &Document) -> Vec<String> {
        doc.state()
            .objects
            .iter()
            .filter(|o| o.user_text.contains_key(OWNER_KEY))
            .filter_map(|o| match &o.shape {
                Shape::Annotation(Annotation::Text(text)) => Some(text.content.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_schedule_of_spaces_lists_each_with_its_area_and_a_total() {
        let mut doc = Document::default();
        let kitchen = rectangle(&mut doc, 6000.0, 4000.0);
        let hall = rectangle(&mut doc, 3000.0, 4000.0);
        doc.select(&[kitchen, hall]);
        run(&mut doc, &["Space"]);
        run(&mut doc, &["Table", "Fields", "Name,Area", "20000,0"]);
        let words = cells(&doc);
        assert!(words.contains(&"24.00".to_owned()), "{words:?}");
        assert!(words.contains(&"12.00".to_owned()), "{words:?}");
        assert!(words.contains(&"36.00".to_owned()), "{words:?}");
    }

    #[test]
    fn a_schedule_of_doors_groups_doors_of_one_style_with_a_count() {
        let mut doc = Document::default();
        doc.add_opo(OpoObject::new(doors::DOOR_TYPE));
        doc.add_opo(OpoObject::new(doors::DOOR_TYPE));
        doc.add_opo(OpoObject::new(windows::WINDOW_TYPE));
        run(
            &mut doc,
            &["Table", "Kind", "Doors", "Group", "Yes", "20000,0"],
        );
        let words = cells(&doc);
        assert!(words.contains(&"door-single-swing".to_owned()), "{words:?}");
        assert!(words.contains(&"Count".to_owned()), "{words:?}");
        assert!(words.contains(&"2".to_owned()), "{words:?}");
        assert!(!words.contains(&"window-casement".to_owned()), "{words:?}");
    }

    #[test]
    fn a_schedule_follows_a_space_that_changes() {
        let mut doc = Document::default();
        let kitchen = rectangle(&mut doc, 6000.0, 4000.0);
        doc.select(&[kitchen]);
        run(&mut doc, &["Space"]);
        run(&mut doc, &["Table", "Fields", "Area", "20000,0"]);
        assert!(cells(&doc).contains(&"24.00".to_owned()));
        doc.replace_shape(
            kitchen,
            Shape::Curve(
                Curve::polyline(
                    vec![
                        [0.0, 0.0, 0.0],
                        [3000.0, 0.0, 0.0],
                        [3000.0, 4000.0, 0.0],
                        [0.0, 4000.0, 0.0],
                    ],
                    true,
                )
                .unwrap(),
            ),
        );
        doc.refresh_history();
        let words = cells(&doc);
        assert!(words.contains(&"12.00".to_owned()), "{words:?}");
        assert!(!words.contains(&"24.00".to_owned()), "{words:?}");
    }
}

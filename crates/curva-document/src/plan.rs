//! Plan data of a built copy of OPO objects (#987): what a plan draws of the object, beside the
//! solids it is built of. The builder makes it with the copy and it is saved with the copy, so a
//! file without it opens and gets it at its first rebuild (a rebuild does not mark the document
//! changed and adds no undo step).
//!
//! Units: every length here is in metres, as OPO's files give them; a reader converts to the
//! drawing's units. Colours are OPO's `#rrggbb` strings.

use crate::annotation::Text;
use curva_kernel::{Curve, Point};
use serde::{Deserialize, Serialize};

/// The level of detail an item belongs to, as OPO's `low`, `medium` and `high` representations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Level {
    /// The low representation.
    Low,
    /// The medium representation.
    Medium,
    /// The high representation.
    High,
}

/// Whether a hatch's scale is on the sheet or in the model. A paper hatch keeps its size on the
/// sheet whatever the plan's scale; a model hatch is drawn at real size and shrinks with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScaleMode {
    /// Its size is on the sheet.
    Paper,
    /// Its size is in the model (metres).
    Model,
}

/// One family of parallel lines of a hatch, as OPO's `opo::hatches` gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LineFamily {
    /// The angle of the lines, in radians.
    pub angle: f64,
    /// The point the pattern starts from, `[x, y]`, in metres.
    pub origin: [f64; 2],
    /// The offset from one line to the next, `[along, across]`, in metres.
    pub offset: [f64; 2],
    /// The dashes of a line: positive is pen down, negative is a gap, zero is a dot. In metres.
    pub dashes: Vec<f64>,
}

/// A hatch's definition, taken from the object: its material key, and what it draws, if the
/// object defines that key. A key the object does not define has no spec: its outline is drawn
/// with no fill.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HatchDef {
    /// The material key, as the object gives it.
    pub material: String,
    /// What the hatch draws, if the key has a definition.
    pub spec: Option<HatchSpec>,
}

/// What a hatch draws.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum HatchSpec {
    /// Lines, in one or more families.
    Lines {
        /// Whether its size is on the sheet or in the model.
        scale: ScaleMode,
        /// The families of lines.
        families: Vec<LineFamily>,
    },
    /// A solid fill.
    Solid {
        /// The colour, as OPO's `#rrggbb` string.
        colour: String,
    },
}

/// A closed region of a layer or part, filled with its material's hatch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanHatch {
    /// The closed loops of the region, drawn even-odd.
    pub loops: Vec<Curve>,
    /// The layer it belongs to, counted from the first.
    pub layer: u32,
    /// The level of detail it is drawn at.
    pub level: Level,
    /// Its material and what it draws.
    pub hatch: HatchDef,
    /// The category of the part the region belongs to (`leaf`, `frame`, `glass`, or empty for a wall or
    /// a column), which gives its outline its weight. Empty in a plan saved before it was kept.
    #[serde(default)]
    pub category: String,
}

/// What a plan line is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanRole {
    /// A cut: a line of the object cut at the plan's height (a jamb at medium detail).
    Cut,
    /// The swing of a door, drawn as an arc.
    Swing,
    /// The open leaf of a door, drawn in plan with its hatch.
    OpenLeaf,
    /// A line of the object that lies below the plan's cut and is seen from above, such as a
    /// stair's treads above the cut, drawn dashed.
    Hidden,
    /// A line of the object that is seen from above and is not cut, such as a stair's break line or a
    /// slab's edge below the cut.
    Projected,
    /// A symbol the object draws in plan, such as a stair's walkline and its arrow.
    Symbol,
    /// A part wholly below the plan's cut height, drawn in full as its outline seen from above, thinner
    /// than a cut (the layer weight).
    Below,
    /// A line over the plan's cut, such as a beam, a roof's outline or a stair's upper flight: drawn
    /// dashed, at the layer weight.
    Above,
}

/// One line of a plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanCurve {
    /// The line.
    pub curve: Curve,
    /// What the line is.
    pub role: PlanRole,
    /// The OPO category of the part it belongs to (`structure`, `frame`, `leaf`, `trim`,
    /// `hardware` ...), as the object gives it; display applies the category table.
    pub category: String,
    /// The level of detail it is drawn at.
    pub level: Level,
    /// Its hatch, when it has one.
    pub hatch: Option<HatchDef>,
}

/// One piece of text in a plan, such as a stair's UP. It is placed with its object, as a line is.
/// Its height is the height on paper, in millimetres: a plan draws it at that size at any scale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanText {
    /// The text, in the object's own frame.
    pub text: Text,
    /// What the text is.
    pub role: PlanRole,
    /// The OPO category of the part it belongs to, as the object gives it.
    pub category: String,
    /// The level of detail it is drawn at.
    pub level: Level,
}

/// One built part of an object: its name, category and level, and which of the copy's shapes it
/// is. The shape is not repeated here: `shape` indexes the copy's shapes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlanPart {
    /// The part's name in the object.
    pub name: String,
    /// Its OPO category.
    pub category: String,
    /// The level of detail it is built at.
    pub level: Level,
    /// The index of its shape among the copy's shapes.
    pub shape: usize,
}

/// The plan data of one built copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanData {
    /// The hatched regions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hatches: Vec<PlanHatch>,
    /// The plan lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<PlanCurve>,
    /// The built parts, each pointing at its shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PlanPart>,
    /// The text of the plan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<PlanText>,
    /// The plan as seen from the level above, where it differs from the plan on its own level: a
    /// stair's whole flight with no break line, and its DN. Empty for an object whose plan is the
    /// same from above; files from before this field read as empty. See [`shown_on_plan`].
    #[serde(default, skip_serializing_if = "PlanAbove::is_empty")]
    pub from_above: PlanAbove,
}

/// An object's plan as seen from the level above: its own lines and texts, picked together.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanAbove {
    /// The plan lines seen from above.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curves: Vec<PlanCurve>,
    /// The texts seen from above, such as a stair's DN.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<PlanText>,
}

impl PlanAbove {
    /// Whether there is nothing seen from above.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.curves.is_empty() && self.texts.is_empty()
    }
}

impl PlanData {
    /// Whether there is no plan data at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.hatches.is_empty()
            && self.curves.is_empty()
            && self.parts.is_empty()
            && self.texts.is_empty()
            && self.from_above.is_empty()
    }
}

/// The lines and texts an object shows on a plan of `shown_level`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanShown<'a> {
    /// The lines shown.
    pub curves: &'a [PlanCurve],
    /// The texts shown.
    pub texts: &'a [PlanText],
}

/// What an object shows on a plan of `shown_level`, given its own `object_level` and the storeys.
/// An object with a set from above (a stair) shows its own plan on its own level, the set from
/// above on the next level up only, and nothing on any other level. An object without one shows its
/// own plan on every level, as before. When either level is not known (a stair with no level, or a
/// model with no levels), the object shows its own plan, so nothing is hidden for want of a level.
/// The one place that chooses between the sets; the print path and the store of plan results call
/// it with the object's data, its level and the level shown.
#[must_use]
pub fn shown_on_plan<'a>(
    data: &'a PlanData,
    object_level: Option<u64>,
    shown_level: Option<u64>,
    levels: &crate::levels::Levels,
) -> PlanShown<'a> {
    let own = PlanShown {
        curves: &data.curves,
        texts: &data.texts,
    };
    let (Some(object_level), Some(shown_level)) = (object_level, shown_level) else {
        return own;
    };
    if data.from_above.is_empty() {
        return own;
    }
    if shown_level == object_level {
        return own;
    }
    let next_up = levels.above(object_level).map(|level| level.id);
    if next_up == Some(shown_level) {
        PlanShown {
            curves: &data.from_above.curves,
            texts: &data.from_above.texts,
        }
    } else {
        PlanShown {
            curves: &[],
            texts: &[],
        }
    }
}

/// The plan items at one level of detail.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelPlan<'a> {
    /// The hatched regions at this level.
    pub hatches: Vec<&'a PlanHatch>,
    /// The plan lines at this level.
    pub curves: Vec<&'a PlanCurve>,
    /// The built parts at this level.
    pub parts: Vec<&'a PlanPart>,
    /// The text at this level.
    pub texts: Vec<&'a PlanText>,
}

/// A level whose plan data is not built yet: a view falls back from it, never draws an empty plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotYetBuilt {
    /// The level asked for.
    pub level: Level,
}

impl std::fmt::Display for NotYetBuilt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the {:?} plan data is not built yet", self.level)
    }
}

impl std::error::Error for NotYetBuilt {}

impl PlanData {
    /// The levels whose plan data is built. Only medium for now.
    pub const BUILT_LEVELS: &'static [Level] = &[Level::Medium];

    /// The items at `level`, or [`NotYetBuilt`] when that level is not built yet.
    ///
    /// # Errors
    ///
    /// Returns [`NotYetBuilt`] for a level outside [`Self::BUILT_LEVELS`].
    pub fn at(&self, level: Level) -> Result<LevelPlan<'_>, NotYetBuilt> {
        if !Self::BUILT_LEVELS.contains(&level) {
            return Err(NotYetBuilt { level });
        }
        Ok(LevelPlan {
            hatches: self.hatches.iter().filter(|h| h.level == level).collect(),
            curves: self.curves.iter().filter(|c| c.level == level).collect(),
            parts: self.parts.iter().filter(|p| p.level == level).collect(),
            texts: self.texts.iter().filter(|t| t.level == level).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::BlockDefinition;

    fn sample() -> PlanData {
        PlanData {
            from_above: Default::default(),
            hatches: vec![PlanHatch {
                category: String::new(),
                loops: Vec::new(),
                layer: 2,
                level: Level::Medium,
                hatch: HatchDef {
                    material: "plaster".to_owned(),
                    spec: Some(HatchSpec::Solid {
                        colour: "#d4d4d4".to_owned(),
                    }),
                },
            }],
            curves: vec![PlanCurve {
                curve: Curve::line([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]).unwrap(),
                role: PlanRole::Swing,
                category: "leaf".to_owned(),
                level: Level::Medium,
                hatch: None,
            }],
            parts: vec![PlanPart {
                name: "Leaf".to_owned(),
                category: "leaf".to_owned(),
                level: Level::High,
                shape: 0,
            }],
            texts: Vec::new(),
        }
    }

    #[test]
    fn plan_data_round_trips_with_its_copy() {
        let block = BlockDefinition {
            id: 1,
            name: "OPO door".to_owned(),
            description: String::new(),
            objects: Vec::new(),
            linked: None,
            opo: Some("door".to_owned()),
            plan: Some(sample()),
        };
        let text = serde_json::to_string(&block).unwrap();
        let back: BlockDefinition = serde_json::from_str(&text).unwrap();
        assert_eq!(back, block);
    }

    #[test]
    fn a_block_saved_without_plan_data_opens_with_none() {
        // A block as 0.1.8 writes it: no `plan` key at all.
        let old = r#"{"id":1,"name":"OPO wall","objects":[],"opo":"wall"}"#;
        let block: BlockDefinition = serde_json::from_str(old).unwrap();
        assert_eq!(block.plan, None);
        assert_eq!(block.opo.as_deref(), Some("wall"));
    }

    #[test]
    fn a_block_without_plan_data_writes_no_plan_key() {
        let block = BlockDefinition {
            id: 2,
            name: "Plain".to_owned(),
            description: String::new(),
            objects: Vec::new(),
            linked: None,
            opo: None,
            plan: None,
        };
        let text = serde_json::to_string(&block).unwrap();
        assert!(!text.contains("plan"), "{text}");
    }
}

#[cfg(test)]
mod level_and_file_tests {
    use super::*;
    use crate::Document;
    use crate::blocks::BlockDefinition;

    fn hatch(level: Level) -> PlanHatch {
        PlanHatch {
            category: String::new(),
            loops: Vec::new(),
            layer: 1,
            level,
            hatch: HatchDef {
                material: "plaster".to_owned(),
                spec: None,
            },
        }
    }

    #[test]
    fn low_and_high_are_not_built_yet_and_say_so() {
        let plan = PlanData {
            hatches: vec![hatch(Level::Medium)],
            ..PlanData::default()
        };
        assert_eq!(
            plan.at(Level::Low).unwrap_err(),
            NotYetBuilt { level: Level::Low }
        );
        assert_eq!(
            plan.at(Level::High).unwrap_err(),
            NotYetBuilt { level: Level::High }
        );
    }

    #[test]
    fn medium_returns_only_medium_items() {
        let plan = PlanData {
            hatches: vec![hatch(Level::Medium), hatch(Level::High)],
            ..PlanData::default()
        };
        let medium = plan.at(Level::Medium).unwrap();
        assert_eq!(medium.hatches.len(), 1);
        assert_eq!(medium.hatches[0].level, Level::Medium);
    }

    #[test]
    fn plan_data_survives_a_save_and_reopen_through_the_document_file() {
        let path = std::env::temp_dir().join("curva-plan-data-sample.curva");
        let sample = PlanData {
            hatches: vec![hatch(Level::Medium)],
            ..PlanData::default()
        };
        let mut doc = Document::default();
        doc.state.blocks.push(BlockDefinition {
            id: 9,
            name: "OPO wall".to_owned(),
            description: String::new(),
            objects: Vec::new(),
            linked: None,
            opo: Some("wall".to_owned()),
            plan: Some(sample.clone()),
        });
        // An object uses the copy: a copy no object uses is dropped when the file opens.
        let mut wall = crate::opo::OpoObject::new("wall");
        wall.built = Some(9);
        doc.add_opo(wall);
        doc.save(&path).unwrap();
        let reopened = Document::open(&path).unwrap();
        let block = reopened
            .state()
            .blocks
            .iter()
            .find(|b| b.id == 9)
            .expect("the block is saved");
        assert_eq!(block.plan, Some(sample));
    }
}

#[cfg(test)]
mod shown_on_plan_tests {
    use super::*;
    use crate::Document;

    fn line(category: &str) -> PlanCurve {
        PlanCurve {
            curve: Curve::polyline(vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], false).expect("a line"),
            role: PlanRole::Projected,
            category: category.to_owned(),
            level: Level::Medium,
            hatch: None,
        }
    }

    fn stair() -> PlanData {
        PlanData {
            curves: vec![line("own")],
            from_above: PlanAbove {
                curves: vec![line("above")],
                texts: Vec::new(),
            },
            ..PlanData::default()
        }
    }

    fn storeys() -> (Document, u64, u64, u64) {
        let mut doc = Document::default();
        let ground = doc.add_level("Ground", 0.0).expect("ground");
        let first = doc.add_level("First", 3000.0).expect("first");
        let second = doc.add_level("Second", 6000.0).expect("second");
        (doc, ground, first, second)
    }

    #[test]
    fn a_stair_with_no_level_shows_its_own_plan() {
        let (doc, _, first, _) = storeys();
        let stair = stair();
        let shown = shown_on_plan(&stair, None, Some(first), &doc.state.levels);
        assert_eq!(shown.curves[0].category, "own");
    }

    #[test]
    fn a_plan_with_no_level_shown_shows_the_objects_own_plan() {
        let (doc, ground, _, _) = storeys();
        let stair = stair();
        let shown = shown_on_plan(&stair, Some(ground), None, &doc.state.levels);
        assert_eq!(shown.curves[0].category, "own");
    }

    #[test]
    fn a_stair_is_seen_from_above_on_the_next_level_only() {
        let (doc, ground, first, second) = storeys();
        let stair = stair();
        let next = shown_on_plan(&stair, Some(ground), Some(first), &doc.state.levels);
        assert_eq!(next.curves[0].category, "above");
        let higher = shown_on_plan(&stair, Some(ground), Some(second), &doc.state.levels);
        assert!(
            higher.curves.is_empty(),
            "a stair two floors up is not drawn"
        );
    }
}
/// The ceiling plan's lines: each floor line mirrored across the plane `x = axis`, as the plan
/// reads when it is seen from below. Each keeps its role, category, level and hatch. Lines that are
/// not straight or polylines cannot be mirrored here, so they are left out and counted in the
/// second value, rather than drawn wrong.
#[must_use]
pub fn ceiling_lines(floor: &[PlanCurve], axis: f64) -> (Vec<PlanCurve>, usize) {
    let mirror = |p: Point| [2.0 * axis - p[0], p[1], p[2]];
    let mut lines = Vec::new();
    let mut skipped = 0;
    for line in floor {
        let curve = match &line.curve {
            Curve::Line { start, end } => Curve::line(mirror(*start), mirror(*end)).ok(),
            Curve::Polyline { points, closed } => {
                Curve::polyline(points.iter().map(|p| mirror(*p)).collect(), *closed).ok()
            }
            _ => None,
        };
        match curve {
            Some(curve) => lines.push(PlanCurve {
                curve,
                ..line.clone()
            }),
            None => skipped += 1,
        }
    }
    (lines, skipped)
}

#[cfg(test)]
mod ceiling_tests {
    use super::*;

    fn line_at(start: Point, end: Point, role: PlanRole) -> PlanCurve {
        PlanCurve {
            curve: Curve::line(start, end).expect("a line"),
            role,
            category: "wall".to_owned(),
            level: Level::Medium,
            hatch: None,
        }
    }

    #[test]
    fn a_wall_line_mirrors_across_the_axis_and_keeps_its_role() {
        let floor = [line_at(
            [1000.0, 0.0, 0.0],
            [1000.0, 4000.0, 0.0],
            PlanRole::Cut,
        )];
        let (ceiling, skipped) = ceiling_lines(&floor, 0.0);
        assert_eq!(skipped, 0);
        assert_eq!(ceiling.len(), 1);
        assert_eq!(ceiling[0].role, PlanRole::Cut);
        let Curve::Line { start, end } = ceiling[0].curve else {
            panic!("still a line");
        };
        assert_eq!(start, [-1000.0, 0.0, 0.0]);
        assert_eq!(end, [-1000.0, 4000.0, 0.0]);
    }

    #[test]
    fn mirroring_twice_gives_the_floor_back_and_a_line_on_the_axis_stays() {
        let floor = [line_at(
            [0.0, 0.0, 0.0],
            [0.0, 3000.0, 0.0],
            PlanRole::Projected,
        )];
        let (once, _) = ceiling_lines(&floor, 0.0);
        let (twice, _) = ceiling_lines(&once, 0.0);
        assert_eq!(twice[0].curve, floor[0].curve);
    }
}

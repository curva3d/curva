//! The saved state of the model: everything undo takes back and a file holds.

#[allow(clippy::wildcard_imports)]
use crate::*;
#[allow(unused_imports)]
use serde::{Deserialize, Serialize};

/// Everything undo restores and a file stores.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// The objects, oldest first.
    pub objects: Vec<std::sync::Arc<Object>>,
    /// The id the next object receives. Kept so ids are not reused after an undo.
    pub next_id: u64,
    /// The layers, oldest first.
    pub layers: Vec<Layer>,
    /// The layer new objects go on.
    pub current_layer: u64,
    /// The id the next layer receives.
    pub next_layer: u64,
    /// The model's unit.
    pub unit: Unit,
    /// The id the next group receives.
    pub next_group: u64,
    /// The names groups were given; a group without one is called by its number, as Rhino calls
    /// it ([`crate::numbered_group_name`]). Files leave out an empty list.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub group_names: std::collections::BTreeMap<u64, String>,
    /// The saved view each detail mark belongs to, by the mark's group. A name is not the link, so renaming a view
    /// keeps it. Files leave out an empty list.
    /// A group can have more than one view (an interior elevation mark has four). Files saved with one
    /// view per group still load.
    #[serde(
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "views_from_one_or_many"
    )]
    pub group_views: std::collections::BTreeMap<u64, Vec<u64>>,
    /// Each section line's sheet number, for its marks to draw. Worked out from the sheets and their placed
    /// views, and not saved: the document keeps it current after each change.
    #[serde(skip)]
    pub section_sheet_numbers: std::collections::BTreeMap<u64, String>,
    /// The marks drawn from the sheets and views (callout and interior marks): what each owner curve draws
    /// as text, worked out from the views and their sheets. Not saved; kept current like the numbers above.
    #[serde(skip)]
    pub mark_labels: std::collections::BTreeMap<u64, Vec<crate::annotation::Text>>,
    /// The block definitions.
    pub blocks: Vec<crate::blocks::BlockDefinition>,
    /// The id the next block definition receives.
    pub next_block: u64,
    /// A block definition being edited in place.
    pub block_edit: Option<crate::blocks::BlockEdit>,
    /// How feet and inches are shown; files leave out the usual display.
    #[serde(default, skip_serializing_if = "units::LengthDisplay::is_standard")]
    pub length_display: units::LengthDisplay,
    /// The paper sheets, in their order (spec `layouts.md`); files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layouts: Vec<layouts::Layout>,
    /// The document's revision list, oldest first (`doc_revisions.rs`); files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub document_revisions: Vec<crate::doc_revisions::DocRevision>,
    /// Each revision cloud's group id, with the revision it belongs to (`revision_cloud.rs`); files
    /// leave out an empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub revision_clouds: std::collections::BTreeMap<u64, String>,
    /// The revisions ticked by hand for each sheet, by the sheet's id; files leave out none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sheet_ticks: std::collections::BTreeMap<u64, Vec<String>>,
    /// The sheets whose clouds of older revisions are hidden; files leave out none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub old_clouds_hidden: std::collections::BTreeSet<u64>,
    /// The id the next layout receives.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub next_layout: u64,
    /// The folders layouts are listed in, in their order ([`crate::layout_folders`]); files leave
    /// out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout_folders: Vec<String>,
    /// The start number of a layout folder, by its name (set in the folder's menu); files leave out an
    /// empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub folder_start_numbers: std::collections::BTreeMap<String, String>,
    /// The folders saved views are listed in, kept while empty (the Views panel). Files leave out
    /// an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub view_folders: Vec<String>,
    /// The clone folders of the Views panel (spec `layouts-and-views-panels.md` §6). A file without them opens with
    /// none; an older Curva opens a file with them and drops only the clone folders.
    #[serde(
        default,
        skip_serializing_if = "crate::clone_folders::ViewExtras::is_empty"
    )]
    pub(crate) view_extras: crate::clone_folders::ViewExtras,
    /// The saved view each detail shows, by the detail's frame and the view's id; a detail with no
    /// entry shows its own camera. Undone with the layouts. Files leave out an empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub detail_views: std::collections::BTreeMap<u64, u64>,
    /// The viewpoint each saved view looks from, by the view's id (spec `layouts-and-views-panels.md`
    /// §2.2); a view with no entry is a free camera. Files leave out an empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub view_viewpoints: std::collections::BTreeMap<u64, crate::viewpoints::Viewpoint>,
    /// The saved view each annotation belongs to, by the object's id (spec `layouts-and-views-panels.md`
    /// §2.2): a dimension, text or tag drawn in a view shows only there. Undone with the objects.
    /// Files leave out an empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub annotation_views: std::collections::BTreeMap<u64, u64>,
    /// The margins of sheets that have their own, by the sheet's id: top, right, bottom and left, in the sheet's units.
    /// A sheet with none has the standard margins for its unit. Files leave out an empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub sheet_margins: std::collections::BTreeMap<u64, [f64; 4]>,
    /// The office's own block, by name, that new sheets get as their title block in place of the built-in one;
    /// files leave out none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_title_block: Option<String>,
    /// The drawing title of each detail, by its frame: whether it is drawn and a number typed over its automatic
    /// one. A detail with no entry has no title; files leave out an empty map.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub detail_titles: std::collections::BTreeMap<u64, crate::detail_titles::DetailTitle>,
    /// The frames of details that do not print their frame rectangle; a detail not here prints it. Files leave
    /// out an empty set.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub frames_printed_off: std::collections::BTreeSet<u64>,
    /// The clipping planes (spec `layouts.md` §3); files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clipping_planes: Vec<clipping::ClippingPlane>,
    /// The document's own annotation styles; empty means the standard ones for its unit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub annotation_styles: Vec<annotation::AnnotationStyle>,
    /// The annotation style new annotation takes, by id.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub current_annotation_style: u64,
    /// Hatch patterns the document adds to the built-in ones, as loaded from `.pat` files; a
    /// pattern of a built-in's name takes its place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hatch_patterns: Vec<hatch::Pattern>,
    /// Rhino's document user text: keys and values kept with the file, read by the
    /// `DocumentText` field; keys starting with a full stop are hidden from lists, as in Rhino.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub document_text: std::collections::BTreeMap<String, String>,
    /// The model's notes (Rhino's `Notes`), read by the `Notes` field.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// The default layer of each kind of OPO object, by its type: a new one of the kind goes on it
    /// unless a layer is typed for it. A kind with no entry goes on the current layer.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub default_layers: std::collections::BTreeMap<String, u64>,
    /// Linetypes the document holds beside Curva's own, which [`Linetype::Custom`] names by
    /// place; files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub linetypes: Vec<LinetypeDefinition>,
    /// The types of the document's OPO objects (`opo`); files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opo_types: Vec<crate::opo::OpoType>,
    /// The levels (spec `levels.md`); files leave this out until there is one.
    #[serde(default, skip_serializing_if = "levels::Levels::is_unused")]
    pub levels: levels::Levels,
    /// The section lines' records (spec `section-line.md`); files leave out an empty list.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub section_lines: Vec<crate::section_line::SectionLine>,
}

impl State {
    /// The object with this id, found by binary search while the list is in id order (it is, unless
    /// reordered), else by a scan, so a missing id is still found correctly (#913).
    #[must_use]
    pub fn object(&self, id: u64) -> Option<&std::sync::Arc<Object>> {
        self.objects.get(self.index_of(id)?)
    }

    /// The object with this id, for changing it (#913).
    pub fn object_mut(&mut self, id: u64) -> Option<&mut std::sync::Arc<Object>> {
        let index = self.index_of(id)?;
        self.objects.get_mut(index)
    }

    /// Where the object with this id is in the list (#913).
    fn index_of(&self, id: u64) -> Option<usize> {
        match self.objects.binary_search_by_key(&id, |o| o.id) {
            Ok(index) if self.objects[index].id == id => return Some(index),
            _ => {}
        }
        self.objects.iter().position(|o| o.id == id)
    }
    /// A linetype's name: Curva's own, or the document's.
    #[must_use]
    pub fn linetype_name(&self, linetype: Linetype) -> String {
        match linetype {
            Linetype::Custom(i) => self
                .linetypes
                .get(usize::from(i))
                .map_or_else(|| "Continuous".to_owned(), |l| l.name.clone()),
            other => other.name().to_owned(),
        }
    }

    /// A linetype's pattern in millimetres on paper: lengths drawn and left out in turn; empty
    /// for a solid line. What the viewport and printing draw with.
    #[must_use]
    pub fn linetype_pattern(&self, linetype: Linetype) -> &[f64] {
        match linetype {
            Linetype::Custom(i) => self
                .linetypes
                .get(usize::from(i))
                .map_or(&[], |l| l.pattern.as_slice()),
            other => other.pattern(),
        }
    }

    /// The linetype with this name, ignoring case: Curva's own, then the document's.
    #[must_use]
    pub fn linetype_named(&self, name: &str) -> Option<Linetype> {
        Linetype::named(name).or_else(|| {
            self.linetypes
                .iter()
                .position(|l| l.name.eq_ignore_ascii_case(name.trim()))
                .and_then(|i| u16::try_from(i).ok())
                .map(Linetype::Custom)
        })
    }

    /// A linetype with this name and pattern, as files bring them: Curva's own of that name,
    /// the document's of that name, or a new one of the document's (see
    /// [`Document::add_linetype`]).
    pub fn add_linetype(&mut self, name: &str, pattern: &[f64]) -> Linetype {
        if let Some(found) = self.linetype_named(name) {
            return found;
        }
        let Ok(index) = u16::try_from(self.linetypes.len()) else {
            return Linetype::Continuous;
        };
        self.linetypes.push(LinetypeDefinition {
            name: name.trim().to_owned(),
            pattern: pattern.to_vec(),
        });
        Linetype::Custom(index)
    }

    /// The linetypes on offer, after `ByLayer`: Curva's own, then the document's.
    #[must_use]
    pub fn linetypes_offered(&self) -> Vec<Linetype> {
        Linetype::ALL
            .into_iter()
            .chain(
                (0..self.linetypes.len())
                    .filter_map(|i| u16::try_from(i).ok().map(Linetype::Custom)),
            )
            .collect()
    }

    /// The pattern an object draws with: its own linetype's, or its layer's.
    #[must_use]
    pub fn object_pattern(&self, object: &Object) -> &[f64] {
        self.linetype_pattern(object.linetype.resolved(self.layer(object.layer)))
    }

    /// The colour an object draws with: its own, or its layer's.
    #[must_use]
    pub fn object_colour(&self, object: &Object) -> [f32; 3] {
        object.colour.unwrap_or_else(|| {
            self.layer(object.layer)
                .map_or(STANDARD_COLOUR, |l| l.colour)
        })
    }

    /// The hatch patterns on offer: the built-in ones, with the document's own added or in
    /// their place.
    #[must_use]
    pub fn patterns(&self) -> Vec<hatch::Pattern> {
        let mut all = hatch::built_in_patterns();
        for own in &self.hatch_patterns {
            match all
                .iter_mut()
                .find(|p| p.name.eq_ignore_ascii_case(&own.name))
            {
                Some(held) => *held = own.clone(),
                None => all.push(own.clone()),
            }
        }
        all
    }

    /// A layer by id.
    #[must_use]
    pub fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// A layer and its parents, the layer first. A broken or looping tree stops where it
    /// breaks.
    #[must_use]
    pub fn layer_chain(&self, id: u64) -> Vec<&Layer> {
        let mut chain = Vec::new();
        let mut next = Some(id);
        while let Some(at) = next {
            let Some(layer) = self.layer(at) else {
                break;
            };
            if chain.iter().any(|l: &&Layer| l.id == at) {
                break;
            }
            chain.push(layer);
            next = layer.parent;
        }
        chain
    }

    /// Whether a layer's objects show: it and all its parents are on (spec `sublayers.md` §1).
    /// An unknown layer shows.
    #[must_use]
    pub fn layer_shown(&self, id: u64) -> bool {
        self.layer_chain(id).iter().all(|l| l.visible)
    }

    /// Whether a layer's objects are locked: it or one of its parents is locked.
    #[must_use]
    pub fn layer_locked(&self, id: u64) -> bool {
        self.layer_chain(id).iter().any(|l| l.locked)
    }

    /// Whether an object sits on a hidden level. Such an object counts as hidden, as one on a
    /// hidden layer does: it is not drawn, picked, snapped to, selected or printed.
    #[must_use]
    pub fn on_hidden_level(&self, object: &Object) -> bool {
        // A wall or slab keeps its level in its OPO object, a plain object on the object itself.
        let level = match &object.shape {
            Shape::Opo(opo) => opo.level.map(|level| level.id),
            _ => None,
        }
        .or(object.level.map(|level| level.id));
        level.is_some_and(|id| self.levels.is_hidden(id))
    }

    /// The one answer to "is this object shown": not hidden itself, not on a hidden or off layer,
    /// and not on a hidden level. Drawing, shaded solids, snapping, picking and printing all ask
    /// this, so a new rule is added here and nowhere else.
    #[must_use]
    pub fn is_shown(&self, object: &Object) -> bool {
        !object.hidden && self.layer_shown(object.layer) && !self.on_hidden_level(object)
    }

    /// A layer's full name: the names down its tree joined by `::`, as Rhino writes them.
    #[must_use]
    pub fn layer_path(&self, id: u64) -> String {
        let mut names: Vec<&str> = self
            .layer_chain(id)
            .iter()
            .map(|l| l.name.as_str())
            .collect();
        names.reverse();
        names.join("::")
    }

    /// A layer's sublayers, in their order.
    #[must_use]
    pub fn sublayers(&self, id: u64) -> Vec<&Layer> {
        self.layers
            .iter()
            .filter(|l| l.parent == Some(id))
            .collect()
    }

    /// A layer and every layer under it, the layer first.
    #[must_use]
    pub fn layer_tree(&self, id: u64) -> Vec<u64> {
        let mut out = vec![id];
        let mut index = 0;
        while index < out.len() {
            let at = out[index];
            for child in self.sublayers(at) {
                if !out.contains(&child.id) {
                    out.push(child.id);
                }
            }
            index += 1;
        }
        out
    }

    /// The layer a name means: a full name (`Walls::Exterior`), or a plain name when only one
    /// layer has it. Case does not matter.
    #[must_use]
    pub fn layer_named(&self, name: &str) -> Option<u64> {
        let name = name.trim();
        if let Some(found) = self
            .layers
            .iter()
            .find(|l| self.layer_path(l.id).eq_ignore_ascii_case(name))
        {
            return Some(found.id);
        }
        let mut plain = self
            .layers
            .iter()
            .filter(|l| l.name.eq_ignore_ascii_case(name));
        match (plain.next(), plain.next()) {
            (Some(only), None) => Some(only.id),
            _ => None,
        }
    }
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl State {
    /// Whether `other` is this state, told quickly: objects are the same when they are the
    /// same shared copy. Any change to an object makes a new copy of it (`Arc::make_mut`)
    /// while an earlier state still holds the old one, so this never misses a change; it may
    /// call two equal objects different, which only costs drawing them again.
    #[must_use]
    pub fn same_as(&self, other: &Self) -> bool {
        // Listed field by field, so that a new field cannot be forgotten here.
        let Self {
            objects,
            next_id,
            layers,
            current_layer,
            next_layer,
            unit,
            next_group,
            group_names,
            group_views,
            section_sheet_numbers,
            mark_labels,
            blocks,
            next_block,
            block_edit,
            length_display,
            layouts,
            document_revisions,
            revision_clouds,
            sheet_ticks,
            old_clouds_hidden,
            next_layout,
            layout_folders,
            folder_start_numbers,
            view_folders,
            detail_views,
            view_viewpoints,
            annotation_views,
            sheet_margins,
            default_title_block,
            detail_titles,
            frames_printed_off,
            clipping_planes,
            annotation_styles,
            current_annotation_style,
            hatch_patterns,
            document_text,
            notes,
            default_layers,
            linetypes,
            opo_types,
            levels,
            section_lines,
        } = self;
        objects.len() == other.objects.len()
            && objects
                .iter()
                .zip(&other.objects)
                .all(|(a, b)| std::sync::Arc::ptr_eq(a, b))
            && *next_id == other.next_id
            && *layers == other.layers
            && *current_layer == other.current_layer
            && *next_layer == other.next_layer
            && *unit == other.unit
            && *next_group == other.next_group
            && *group_names == other.group_names
            && *group_views == other.group_views
            && *section_sheet_numbers == other.section_sheet_numbers
            && *document_revisions == other.document_revisions
            && *revision_clouds == other.revision_clouds
            && *sheet_ticks == other.sheet_ticks
            && *old_clouds_hidden == other.old_clouds_hidden
            && *mark_labels == other.mark_labels
            && *blocks == other.blocks
            && *next_block == other.next_block
            && *block_edit == other.block_edit
            && *length_display == other.length_display
            && *layouts == other.layouts
            && *view_folders == other.view_folders
            && *detail_views == other.detail_views
            && *view_viewpoints == other.view_viewpoints
            && *annotation_views == other.annotation_views
            && *sheet_margins == other.sheet_margins
            && *default_title_block == other.default_title_block
            && *detail_titles == other.detail_titles
            && *frames_printed_off == other.frames_printed_off
            && *next_layout == other.next_layout
            && *layout_folders == other.layout_folders
            && *folder_start_numbers == other.folder_start_numbers
            && *clipping_planes == other.clipping_planes
            && *section_lines == other.section_lines
            && *annotation_styles == other.annotation_styles
            && *current_annotation_style == other.current_annotation_style
            && *hatch_patterns == other.hatch_patterns
            && *document_text == other.document_text
            && *notes == other.notes
            && *default_layers == other.default_layers
            && *linetypes == other.linetypes
            && *opo_types == other.opo_types
            && *levels == other.levels
    }
}

/// The unit a model is drawn in (spec `docs/specs/ui-look-and-layout.md` §7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    /// Millimetres, the unit new models start in.
    #[default]
    Millimetres,
    /// Metres.
    Metres,
    /// Feet, shown as feet and inches (spec `feedback-0.4.2.md` §3).
    Feet,
    /// Inches, shown as inches and fractions.
    Inches,
}

impl Unit {
    /// Its symbol, shown after numbers.
    #[must_use]
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Metres => "m",
            Self::Feet => "ft",
            Self::Inches => "in",
        }
    }

    /// How many millimetres one of it is.
    #[must_use]
    pub fn millimetres(self) -> f64 {
        match self {
            Self::Millimetres => 1.0,
            Self::Metres => 1000.0,
            Self::Feet => 304.8,
            Self::Inches => 25.4,
        }
    }

    /// Every unit, in the order Settings offers them.
    pub const ALL: [Self; 4] = [Self::Millimetres, Self::Metres, Self::Feet, Self::Inches];

    /// The absolute tolerance that goes with it, as Rhino's templates set it: how far apart two
    /// points can be and still count as one.
    #[must_use]
    pub fn tolerance(self) -> f64 {
        match self {
            Self::Millimetres => 0.01,
            Self::Metres | Self::Inches => 0.001,
            Self::Feet => 0.0001,
        }
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            objects: Vec::new(),
            next_id: 0,
            layers: standard_layers(),
            current_layer: 0,
            next_layer: first_new_layer(),
            unit: Unit::Millimetres,
            next_group: 0,
            group_names: std::collections::BTreeMap::new(),
            group_views: std::collections::BTreeMap::new(),
            section_sheet_numbers: std::collections::BTreeMap::new(),
            mark_labels: std::collections::BTreeMap::new(),
            document_revisions: Vec::new(),
            revision_clouds: std::collections::BTreeMap::new(),
            sheet_ticks: std::collections::BTreeMap::new(),
            old_clouds_hidden: std::collections::BTreeSet::new(),
            blocks: Vec::new(),
            next_block: 0,
            block_edit: None,
            length_display: units::LengthDisplay::default(),
            layouts: Vec::new(),
            next_layout: 0,
            layout_folders: Vec::new(),
            folder_start_numbers: std::collections::BTreeMap::new(),
            view_folders: Vec::new(),
            detail_views: std::collections::BTreeMap::new(),
            view_viewpoints: std::collections::BTreeMap::new(),
            annotation_views: std::collections::BTreeMap::new(),
            sheet_margins: std::collections::BTreeMap::new(),
            default_title_block: None,
            detail_titles: std::collections::BTreeMap::new(),
            frames_printed_off: std::collections::BTreeSet::new(),
            clipping_planes: Vec::new(),
            annotation_styles: Vec::new(),
            current_annotation_style: 0,
            hatch_patterns: Vec::new(),
            document_text: std::collections::BTreeMap::new(),
            notes: String::new(),
            default_layers: std::collections::BTreeMap::new(),
            linetypes: Vec::new(),
            opo_types: Vec::new(),
            levels: levels::Levels::default(),
            section_lines: Vec::new(),
        }
    }
}

/// Reads each group's views whether the file gives one view id or a list of them.
fn views_from_one_or_many<'de, D>(
    deserializer: D,
) -> Result<std::collections::BTreeMap<u64, Vec<u64>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(u64),
        Many(Vec<u64>),
    }
    let map: std::collections::BTreeMap<u64, OneOrMany> =
        std::collections::BTreeMap::deserialize(deserializer)?;
    Ok(map
        .into_iter()
        .map(|(group, views)| {
            let views = match views {
                OneOrMany::One(view) => vec![view],
                OneOrMany::Many(views) => views,
            };
            (group, views)
        })
        .collect())
}

#[cfg(test)]
mod group_view_format_tests {
    use super::views_from_one_or_many;
    use std::collections::BTreeMap;

    #[derive(serde::Deserialize)]
    struct Holder {
        #[serde(deserialize_with = "views_from_one_or_many")]
        group_views: BTreeMap<u64, Vec<u64>>,
    }

    /// A file saved with one view per group still loads: each group has that one view. A file with a
    /// list loads as the list.
    #[test]
    fn one_view_per_group_and_lists_both_load() {
        let old: Holder = serde_json::from_str(r#"{"group_views":{"3":7}}"#).unwrap();
        assert_eq!(old.group_views.get(&3), Some(&vec![7]));
        let new: Holder = serde_json::from_str(r#"{"group_views":{"3":[7,8]}}"#).unwrap();
        assert_eq!(new.group_views.get(&3), Some(&vec![7, 8]));
    }
}

#[cfg(test)]
mod index_tests {
    use crate::Document;
    use curva_kernel::Curve;

    fn line(x: f64) -> Curve {
        Curve::line([x, 0.0, 0.0], [x + 1.0, 0.0, 0.0]).unwrap()
    }

    #[test]
    fn finds_objects_in_id_order_reversed_and_missing() {
        let mut doc = Document::default();
        let ids: Vec<u64> = (0..5).map(|i| doc.add(line(i as f64))).collect();
        for &id in &ids {
            assert_eq!(doc.state().object(id).map(|o| o.id), Some(id));
        }
        doc.state.objects.reverse();
        for &id in &ids {
            assert_eq!(doc.state().object(id).map(|o| o.id), Some(id));
        }
        assert!(doc.state().object(9999).is_none());
    }
}

/// Reads a group's views as one id (files saved before a group could have more) or as a list.
fn views_from_one_or_many<'de, D>(
    deserializer: D,
) -> Result<std::collections::BTreeMap<u64, Vec<u64>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(u64),
        Many(Vec<u64>),
    }
    let map: std::collections::BTreeMap<u64, OneOrMany> =
        std::collections::BTreeMap::deserialize(deserializer)?;
    Ok(map
        .into_iter()
        .map(|(group, views)| {
            let views = match views {
                OneOrMany::One(view) => vec![view],
                OneOrMany::Many(views) => views,
            };
            (group, views)
        })
        .collect())
}

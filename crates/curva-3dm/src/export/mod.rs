//! A Curva document as a [`Model`] for the writer: layers, groups, blocks and objects, every
//! surface as NURBS (spec `docs/specs/3dm-files.md` §2).

use crate::archive::Uuid;
use crate::import::Report;
use crate::model::{
    self, Attributes, Brep, BrepEdge, BrepFace, BrepLoop, BrepTrim, BrepVertex, Geometry, Model,
    NurbsCurve, NurbsSurface, P3, Plane, Source,
};
use curva_document::annotation::{MARK_OF_KEY, MARK_PART_KEY};
use curva_document::{Object, PrintWidth, Shape, State, Unit};
use curva_kernel::record::{
    Brep as Record, Curve as RecordCurve, Curve2, Loop, Shell, Surface as RecordSurface,
};
use curva_kernel::{Curve, Spline};
use std::collections::BTreeMap;

mod annotation;
mod geometry;
mod objects;
mod recipes;
mod sheets;
mod views;
use annotation::*;
#[allow(clippy::wildcard_imports)]
use geometry::*;
pub(crate) use sheets::*;
use views::*;

/// openNURBS' trim kinds.
mod trim_kind {
    pub const BOUNDARY: i32 = 1;
    pub const MATED: i32 = 2;
    pub const SEAM: i32 = 3;
    pub const SINGULAR: i32 = 4;
}

/// The whole model, or only the objects whose ids are in `only`, as a file's model, with a
/// report of what could not be written.
#[must_use]
pub fn export(state: &State, only: Option<&[u64]>) -> (Model, Report) {
    let mut ids = Ids::default();
    let mut model = new_model(state);
    // The model's standard views' ids, which clipping planes name the views they cut by.
    model.model_views = ["Top", "Front", "Right", "Perspective"]
        .iter()
        .map(|name| ((*name).to_owned(), ids.next()))
        .collect();
    // Each detail's viewport id, by its frame: layers name the details they are off in by it.
    let detail_ids: BTreeMap<u64, Uuid> = state
        .layouts
        .iter()
        .flat_map(|l| l.details.iter())
        .map(|d| (d.frame, ids.next()))
        .collect();
    let layer_index = layers_out(&mut model, &mut ids, state, &detail_ids);
    // Each layout's page id, which objects on it and fields naming it carry.
    let page_ids: BTreeMap<u64, Uuid> = state.layouts.iter().map(|l| (l.id, ids.next())).collect();
    let (expanded, object_ids) = chosen_objects(state, only, &mut ids, &page_ids);
    let chosen: Vec<&Object> = expanded.iter().collect();
    // The OPO types the objects use, in the document user text (#988).
    for opo_type in opo_types_used(state, &chosen) {
        model.document_text.push((
            format!("{}{}", curva_document::opo::FILE_TYPE_KEY, opo_type.key),
            opo_type.bytes_text(),
        ));
    }
    let block_ids = blocks_needed(state, &chosen, only.is_none(), &mut ids);
    let style_ids = styles_out(&mut model, &mut ids, state, &chosen);
    let pattern_index = patterns_out(&mut model, &mut ids, state, &chosen);
    // Section styles on layers, now that the patterns they name have their places.
    for layer in &state.layers {
        if let (Some(style), Some(&index)) = (&layer.section, layer_index.get(&layer.id)) {
            model.layers[index].section = Some(crate::sections::to_rhino(style, &pattern_index));
        }
    }
    pages_out(&mut model, state, &page_ids);
    let tables = objects::Tables {
        state,
        object_uuids: object_ids.clone(),
        detail_ids,
        page_ids,
        block_ids,
        style_ids,
        pattern_index,
        layer_index,
    };
    let mut out = objects::Out {
        model,
        report: Report::default(),
        ids,
        object_ids,
        groups: BTreeMap::new(),
    };
    for b in &state.blocks {
        let Some(id) = tables.block_ids.get(&b.id).copied() else {
            continue;
        };
        let objects = b
            .objects
            .iter()
            .filter_map(|o| out.add(&tables, o, true))
            .collect();
        out.model.blocks.push(model::Block {
            name: b.name.clone(),
            id,
            description: b.description.clone(),
            objects,
            linked: None,
        });
    }
    for o in chosen {
        out.add(&tables, o, false);
    }
    out.finish(state)
}

/// The OPO types the chosen objects use, each once.
fn opo_types_used<'a>(
    state: &'a State,
    chosen: &[&Object],
) -> Vec<&'a curva_document::opo::OpoType> {
    (state.opo_types.iter())
        .filter(|t| {
            (chosen.iter()).any(|o| matches!(&o.shape, Shape::Opo(opo) if opo.opo_type == t.key))
        })
        .collect()
}

/// An empty file's model with the document's unit, tolerances, text and notes.
fn new_model(state: &State) -> Model {
    Model {
        version: 70,
        // Rhino's unit codes; its feet and inches are Curva's.
        unit: match state.unit {
            Unit::Millimetres => 2,
            Unit::Metres => 4,
            Unit::Inches => 8,
            Unit::Feet => 9,
        },
        tolerance: state.unit.tolerance(),
        angle_tolerance: 1f64.to_radians(),
        document_text: state
            .document_text
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        notes: state.notes.clone(),
        ..Model::default()
    }
}

/// A layer as Rhino's with its defaults: black, shown, unlocked, continuous.
fn plain_layer(name: &str, id: Uuid, parent: Uuid) -> model::Layer {
    model::Layer {
        name: name.to_owned(),
        id,
        parent,
        color: [0, 0, 0],
        visible: true,
        locked: false,
        print_color: None,
        print_width: 0.0,
        linetype: -1,
        hidden_in: Vec::new(),
        section: None,
    }
}

/// The layers into the model, each Curva layer's index in it by its id. Each layer's full name
/// (its sublayer tree, spec `sublayers.md` §3, or an older "Parent::Child" name) becomes Rhino's
/// nested layers, parents made as needed; a model with none gets Rhino's "Default".
fn layers_out(
    model: &mut Model,
    ids: &mut Ids,
    state: &State,
    detail_ids: &BTreeMap<u64, Uuid>,
) -> BTreeMap<u64, usize> {
    let mut layer_index: BTreeMap<u64, usize> = BTreeMap::new();
    let mut by_path: BTreeMap<String, usize> = BTreeMap::new();
    for layer in &state.layers {
        let mut parent = Uuid::NIL;
        let full = state.layer_path(layer.id);
        let parts: Vec<&str> = full.split("::").collect();
        for (depth, part) in parts.iter().enumerate() {
            let path = parts[..=depth].join("::");
            let index = match by_path.get(&path) {
                Some(i) => *i,
                None => {
                    model.layers.push(plain_layer(part, ids.next(), parent));
                    by_path.insert(path, model.layers.len() - 1);
                    model.layers.len() - 1
                }
            };
            if depth + 1 == parts.len() {
                let linetype = linetype_in(model, ids, state, layer.linetype);
                let l = &mut model.layers[index];
                l.linetype = linetype;
                l.color = colour_of(layer.colour);
                l.visible = layer.visible;
                l.locked = layer.locked;
                l.print_color = layer.print_colour.map(colour_of);
                l.print_width = layer.print_width.unwrap_or(0.0);
                l.hidden_in = state
                    .layouts
                    .iter()
                    .flat_map(|s| s.details.iter())
                    .filter(|d| d.hidden_layers.contains(&layer.id))
                    .filter_map(|d| detail_ids.get(&d.frame).copied())
                    .collect();
                layer_index.insert(layer.id, index);
            }
            parent = model.layers[index].id;
        }
    }
    if model.layers.is_empty() {
        model
            .layers
            .push(plain_layer("Default", ids.next(), Uuid::NIL));
    }
    layer_index
}

/// The objects to write, with each one's id settled first so that fields measuring an object
/// can name it. Scale bars and tables, which Rhino has not, go out as the plain drawing they
/// make: lines, solid hatches for their filled blocks, and notes, grouped.
fn chosen_objects(
    state: &State,
    only: Option<&[u64]>,
    ids: &mut Ids,
    page_ids: &BTreeMap<u64, Uuid>,
) -> (Vec<Object>, BTreeMap<u64, Uuid>) {
    let fields = curva_document::fields::FieldContext::now(None);
    let object_ids: BTreeMap<u64, Uuid> = state
        .objects
        .iter()
        .filter(|o| only.is_none_or(|ids| ids.contains(&o.id)))
        .map(|o| (o.id, ids.next()))
        .collect();
    let mut expanded: Vec<Object> = Vec::new();
    let mut next_group = state.next_group;
    for o in state
        .objects
        .iter()
        .filter(|o| only.is_none_or(|ids| ids.contains(&o.id)))
    {
        match plain_parts(o, state, next_group, expanded.len()) {
            Some(mut parts) => {
                if is_mark(o) {
                    // The point keeps the user's own group; the drawn copy takes a group of its
                    // own (`next_group`). Both carry the mark's id, which the reader matches, so
                    // the copy is dropped on import and the user's group stays on the point.
                    let mut point = with_rhino_fields(o, state, &fields, page_ids, &object_ids);
                    point
                        .user_text
                        .insert(MARK_OF_KEY.to_owned(), o.id.to_string());
                    expanded.push(point);
                    for part in &mut parts {
                        part.user_text
                            .insert(MARK_PART_KEY.to_owned(), o.id.to_string());
                    }
                }
                next_group += 1;
                expanded.extend(parts);
            }
            None => expanded.push(with_rhino_fields(o, state, &fields, page_ids, &object_ids)),
        }
    }
    (expanded, object_ids)
}

/// Whether `o` is a level or slope mark, which goes out as its point and its drawn copy.
fn is_mark(o: &Object) -> bool {
    use curva_document::annotation::Annotation;
    matches!(
        o.shape,
        Shape::Annotation(Annotation::Level(_) | Annotation::Slope(_))
    )
}

/// The block definitions to write, each with its id: for the whole model every block, placed or
/// not, as Rhino keeps them (#1048; Purge is what removes unused ones); for chosen objects the
/// blocks they use, nested ones included. Built copies of OPO objects are the document's own and
/// are not blocks.
fn blocks_needed(
    state: &State,
    chosen: &[&Object],
    whole: bool,
    ids: &mut Ids,
) -> BTreeMap<u64, Uuid> {
    let mut needed: Vec<u64> = if whole {
        state
            .blocks
            .iter()
            .filter(|b| b.opo.is_none())
            .map(|b| b.id)
            .collect()
    } else {
        Vec::new()
    };
    let mut queue: Vec<&Object> = chosen.to_vec();
    while let Some(o) = queue.pop() {
        if let Some(i) = o.shape.as_instance()
            && !needed.contains(&i.definition)
        {
            needed.push(i.definition);
            if let Some(d) = state.blocks.iter().find(|b| b.id == i.definition) {
                queue.extend(d.objects.iter());
            }
        }
    }
    state
        .blocks
        .iter()
        .filter(|b| needed.contains(&b.id))
        .map(|b| (b.id, ids.next()))
        .collect()
}

/// The shapes of the chosen objects and of every block definition's objects.
fn every_shape<'a>(state: &'a State, chosen: &'a [&Object]) -> impl Iterator<Item = &'a Shape> {
    chosen.iter().map(|o| &o.shape).chain(
        state
            .blocks
            .iter()
            .flat_map(|b| b.objects.iter().map(|o| &o.shape)),
    )
}

/// The annotation styles into the model: each Curva style the annotation uses, under its own
/// name with its font, sizes (in the model's unit) and decimals. A note of another height or
/// alignment than its style's overrides those in its style, as Rhino's notes do.
fn styles_out(model: &mut Model, ids: &mut Ids, state: &State, chosen: &[&Object]) -> StyleIds {
    use curva_document::annotation::Annotation;
    let mut style_ids: StyleIds = BTreeMap::new();
    let wanted: Vec<StyleKey> = every_shape(state, chosen)
        .filter_map(|s| match s {
            Shape::Annotation(
                a @ (Annotation::Text(_)
                | Annotation::Dimension(_)
                | Annotation::Radial(_)
                | Annotation::Angle(_)
                | Annotation::Ordinate(_)
                | Annotation::Level(_)
                | Annotation::Slope(_)
                | Annotation::Leader(_)),
            ) => Some(dimension_key(state, a.style())),
            _ => None,
        })
        .collect();
    for key in wanted {
        if style_ids.contains_key(&key) {
            continue;
        }
        let id = ids.next();
        style_ids.insert(key, id);
        let style = annotation_style(state, key.0);
        model.dim_styles.push(model::DimStyle {
            id,
            name: style.name.clone(),
            ..rhino_style(state, key.0, f64::from_bits(key.1), 0)
        });
    }
    style_ids
}

/// The hatch patterns into the model: those the hatches and section styles use, in Rhino's
/// model units at scale one; each one's index by its name in small letters.
fn patterns_out(
    model: &mut Model,
    ids: &mut Ids,
    state: &State,
    chosen: &[&Object],
) -> BTreeMap<String, i32> {
    let mut pattern_index: BTreeMap<String, i32> = BTreeMap::new();
    let per_mm = 1.0 / state.unit.millimetres();
    let all_patterns = state.patterns();
    let used = every_shape(state, chosen)
        .filter_map(|s| match s {
            Shape::Annotation(curva_document::annotation::Annotation::Hatch(h)) => {
                Some(h.pattern.to_lowercase())
            }
            _ => None,
        })
        .chain(crate::sections::patterns_used(
            state,
            chosen.iter().copied(),
        ));
    for name in used {
        if pattern_index.contains_key(&name) {
            continue;
        }
        let Some(own) = all_patterns.iter().find(|p| p.name.to_lowercase() == name) else {
            continue;
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
        pattern_index.insert(name, model.hatch_patterns.len() as i32);
        model.hatch_patterns.push(model::HatchPattern {
            id: ids.next(),
            name: own.name.clone(),
            description: own.description.clone(),
            solid: own.is_solid(),
            lines: own
                .lines
                .iter()
                .map(|l| model::HatchLine {
                    angle: l.angle.to_radians(),
                    base: [l.origin[0] * per_mm, l.origin[1] * per_mm],
                    offset: [l.shift * per_mm, l.spacing * per_mm],
                    dashes: l.dashes.iter().map(|d| d * per_mm).collect(),
                })
                .collect(),
        });
    }
    pattern_index
}

/// The layouts into the model as Rhino's pages, in millimetres.
fn pages_out(model: &mut Model, state: &State, page_ids: &BTreeMap<u64, Uuid>) {
    for (index, layout) in state.layouts.iter().enumerate() {
        let mm = layout.unit.millimetres();
        model.pages.push(model::Page {
            id: page_ids[&layout.id],
            name: if layout.name.is_empty() {
                format!("Layout {}", index + 1)
            } else {
                layout.name.clone()
            },
            size_mm: [layout.size[0] * mm, layout.size[1] * mm],
            user_text: layout
                .user_text
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        });
    }
    if !state.layouts.is_empty() {
        model.page_unit = Some(2);
    }
}

/// The linetype table's index for a linetype (Curva's own or the document's), adding it to the
/// table the first time; -1 for a continuous line, which Rhino leaves unnamed.
fn linetype_in(
    model: &mut Model,
    ids: &mut Ids,
    state: &State,
    linetype: curva_document::Linetype,
) -> i32 {
    let pattern = state.linetype_pattern(linetype);
    if linetype.is_by_layer() || pattern.is_empty() {
        return -1;
    }
    let name = state.linetype_name(linetype);
    let index = match model.linetypes.iter().position(|l| l.name == name) {
        Some(i) => i,
        None => {
            model.linetypes.push(model::Linetype {
                id: ids.next(),
                name,
                segments: pattern
                    .iter()
                    .enumerate()
                    .map(|(k, length)| (*length, k % 2 == 0))
                    .collect(),
            });
            model.linetypes.len() - 1
        }
    };
    i32::try_from(index).unwrap_or(-1)
}

/// Fresh ids for one file.
#[derive(Default)]
pub(super) struct Ids(u64);

impl Ids {
    pub(super) fn next(&mut self) -> Uuid {
        self.0 += 1;
        Uuid::fresh(self.0)
    }
}

fn count(list: &mut Vec<(String, usize)>, kind: &str) {
    match list.iter_mut().find(|(k, _)| k == kind) {
        Some((_, n)) => *n += 1,
        None => list.push((kind.to_owned(), 1)),
    }
}

fn kind_of(shape: &Shape) -> &'static str {
    match shape {
        Shape::Curve(Curve::Point { .. }) => "points",
        Shape::Curve(_) => "curves",
        Shape::Body(_) => "polysurfaces",
        Shape::Instance(_) => "block instances",
        Shape::Opo(_) => "walls, doors and other OPO objects",
        Shape::Annotation(_) => "texts",
        Shape::Mesh(_) => "meshes",
        Shape::SubD(_) => "SubDs",
    }
}

/// A layer colour; Curva's standard colour goes back to Rhino's black, as it came in.
fn colour_of(c: [f32; 3]) -> [u8; 3] {
    if c == curva_document::STANDARD_COLOUR {
        [0, 0, 0]
    } else {
        c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
    }
}

fn geometry_of(
    shape: &Shape,
    space: Option<u64>,
    blocks: &BTreeMap<u64, Uuid>,
    patterns: &BTreeMap<String, i32>,
    styles: &StyleIds,
    state: &State,
) -> Result<Geometry, String> {
    Ok(match shape {
        Shape::Curve(Curve::Point { at }) => Geometry::Point(*at),
        Shape::Curve(c) => Geometry::Curve(curve(c)?),
        Shape::Body(b) => Geometry::Brep(brep(&b.portable_record().map_err(|e| e.0)?)?),
        Shape::Instance(_) | Shape::Opo(_) => {
            let i = shape.as_instance().ok_or("an OPO object not built yet")?;
            let block = *blocks
                .get(&i.definition)
                .ok_or("a block that is not defined")?;
            // Curva's placements are rows; openNURBS transforms columns.
            let xform = std::array::from_fn(|i2| std::array::from_fn(|j| i.placement[j][i2]));
            Geometry::Instance { block, xform }
        }
        Shape::Annotation(a) => return annotation_geometry(a, space, patterns, styles, state),
        Shape::Mesh(m) => Geometry::Mesh(m.clone()),
        Shape::SubD(s) => Geometry::SubD(s.clone()),
    })
}

/// The document as a file's model: [`export`]'s objects, with its named views and construction
/// planes.
#[must_use]
pub fn export_document(doc: &curva_document::Document, only: Option<&[u64]>) -> (Model, Report) {
    let (mut model, report) = export(doc.state(), only);
    recipes::stamp_inputs(&mut model);
    model.document_text.extend(crate::own_record::document_text(
        &crate::own_record::encode(0, &crate::own_record::levels_body(&doc.state().levels)),
    ));
    model.views = doc.views().iter().map(view_of).collect();
    crate::styles::text_out(doc, &mut model);
    model.cplanes = doc
        .cplanes()
        .iter()
        .map(|c| model::NamedCPlane {
            name: c.name.clone(),
            plane: Plane {
                origin: c.origin,
                x: c.x,
                y: c.y,
                z: cross(c.x, c.y),
            },
        })
        .collect();
    (model, report)
}

/// A fingerprint of some geometry: every number in it, rounded to a millionth and sorted, so a
/// re-save that writes the same numbers in another order, or with rounding noise, keeps it, and
/// any change of a point or a size shows.
#[must_use]
pub fn geometry_fingerprint<'a>(geometries: impl IntoIterator<Item = &'a Geometry>) -> u64 {
    let mut numbers: Vec<i64> = Vec::new();
    for geometry in geometries {
        let text = format!("{geometry:?}");
        for token in
            text.split(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e')))
        {
            if let Ok(value) = token.parse::<f64>()
                && value.is_finite()
            {
                #[allow(clippy::cast_possible_truncation)]
                numbers.push((value * 1e6).round() as i64);
            }
        }
    }
    numbers.sort_unstable();
    let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
    crate::own_record::fingerprint(&bytes)
}

/// A fingerprint of a definition's geometry: its members' geometry.
#[must_use]
pub fn definition_fingerprint(model: &Model, def: &crate::model::Block) -> u64 {
    geometry_fingerprint(
        def.objects
            .iter()
            .filter_map(|id| model.objects.iter().find(|o| o.attributes.id == *id))
            .map(|member| &member.geometry),
    )
}

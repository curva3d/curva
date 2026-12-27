//! What the file says about its objects beyond their shape: the property sets each object is given
//! (kept as user text, `set.property = value`) and the colours of the representation items (from the
//! surface styles the file assigns them). Both are read from the file's own relations, in one pass.

use crate::read::{File, Value};
use std::collections::BTreeMap;

/// The property sets of each object, as `(name, value)` text, by the object's number. A property
/// named `Set.Property` in the set `Set`.
#[must_use]
pub fn properties_of(file: &File) -> BTreeMap<u32, Vec<(String, String)>> {
    let mut out: BTreeMap<u32, Vec<(String, String)>> = BTreeMap::new();
    for relation in file
        .entities
        .iter()
        .filter(|e| e.kind == "IFCRELDEFINESBYPROPERTIES")
    {
        let (Some(Value::List(objects)), Some(Value::Ref(set))) =
            (relation.args.get(4), relation.args.get(5))
        else {
            continue;
        };
        let Some(set) = entity(file, *set) else {
            continue;
        };
        if set.kind != "IFCPROPERTYSET" {
            continue;
        }
        let set_name = text(set.args.get(2).unwrap_or(&Value::Nil));
        let props: Vec<(String, String)> = match set.args.get(4) {
            Some(Value::List(refs)) => refs
                .iter()
                .filter_map(|r| match r {
                    Value::Ref(id) => entity(file, *id),
                    _ => None,
                })
                .filter(|p| p.kind == "IFCPROPERTYSINGLEVALUE")
                .map(|p| {
                    let name = text(p.args.first().unwrap_or(&Value::Nil));
                    let value = p.args.get(2).map(text).unwrap_or_default();
                    (format!("{set_name}.{name}"), value)
                })
                .collect(),
            _ => Vec::new(),
        };
        for object in objects {
            if let Value::Ref(id) = object {
                out.entry(*id).or_default().extend(props.iter().cloned());
            }
        }
    }
    out
}

/// The colour (red, green, blue, each 0 to 1) of each styled representation item, by the item's number.
/// An item with several styles takes the first colour the file gives it.
#[must_use]
pub fn colours_of(file: &File) -> BTreeMap<u32, [f64; 3]> {
    let mut out = BTreeMap::new();
    for styled in file.entities.iter().filter(|e| e.kind == "IFCSTYLEDITEM") {
        let Some(Value::Ref(item)) = styled.args.first() else {
            continue;
        };
        if out.contains_key(item) {
            continue;
        }
        if let Some(colour) = styled_colour(file, styled.args.get(1)) {
            out.insert(*item, colour);
        }
    }
    out
}

/// The colour of an item's styles: the list of style assignments, each naming styles, each style
/// naming a surface colour.
fn styled_colour(file: &File, styles: Option<&Value>) -> Option<[f64; 3]> {
    let Some(Value::List(assignments)) = styles else {
        return None;
    };
    for assignment in assignments {
        let Value::Ref(id) = assignment else { continue };
        let assignment = entity(file, *id)?;
        let Some(Value::List(styles)) = assignment.args.first() else {
            continue;
        };
        for style in styles {
            let Value::Ref(style_id) = style else {
                continue;
            };
            let style = entity(file, *style_id)?;
            if let Some(colour) = surface_colour(file, style, 0) {
                return Some(colour);
            }
        }
    }
    None
}

/// How deep surface styles may refer to styles before the file is taken as broken.
const MAX_NESTING: usize = 16;

/// The colour a surface style gives, through a rendering, shading or a surface style's own list.
fn surface_colour(file: &File, style: &crate::read::Entity, depth: usize) -> Option<[f64; 3]> {
    if depth > MAX_NESTING {
        return None;
    }
    match style.kind.as_str() {
        "IFCSURFACESTYLE" => match style.args.get(2) {
            Some(Value::List(parts)) => parts.iter().find_map(|p| match p {
                Value::Ref(id) => surface_colour(file, entity(file, *id)?, depth + 1),
                _ => None,
            }),
            _ => None,
        },
        "IFCSURFACESTYLERENDERING" | "IFCSURFACESTYLESHADING" => {
            let Some(Value::Ref(colour)) = style.args.first() else {
                return None;
            };
            let colour = entity(file, *colour)?;
            if colour.kind != "IFCCOLOURRGB" {
                return None;
            }
            let channel = |at: usize| match colour.args.get(at) {
                Some(Value::Real(c)) => Some(*c),
                #[allow(clippy::cast_precision_loss)]
                Some(Value::Int(c)) => Some(*c as f64),
                _ => None,
            };
            Some([channel(1)?, channel(2)?, channel(3)?])
        }
        _ => None,
    }
}

fn entity(file: &File, id: u32) -> Option<&crate::read::Entity> {
    file.entities.iter().find(|e| e.id == id)
}

/// A value as the text the file would show for it.
fn text(value: &Value) -> String {
    match value {
        Value::Text(s) | Value::Enum(s) => s.clone(),
        Value::Real(r) => r.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Typed(_, args) => args.first().map(text).unwrap_or_default(),
        Value::Ref(id) => format!("#{id}"),
        Value::List(items) => items.iter().map(text).collect::<Vec<_>>().join(", "),
        Value::Nil | Value::Derived => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read::read;

    const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#1=IFCPROPERTYSINGLEVALUE('FireRating',$,IFCLABEL('60'),$);\n\
#2=IFCPROPERTYSET('g',$,'Pset_WallCommon',$,(#1));\n\
#3=IFCWALL('w',$,$,$,$,$,$,$);\n\
#4=IFCRELDEFINESBYPROPERTIES('r',$,$,$,(#3),#2);\n\
#5=IFCCOLOURRGB($,0.5,0.25,0.125);\n\
#6=IFCSURFACESTYLERENDERING(#5,$,$,$,$,$,$,$,.FLAT.);\n\
#7=IFCSURFACESTYLE('st',.BOTH.,(#6));\n\
#8=IFCPRESENTATIONSTYLEASSIGNMENT((#7));\n\
#9=IFCEXTRUDEDAREASOLID($,$,$,1.);\n\
#10=IFCSTYLEDITEM(#9,(#8),$);\n\
ENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn a_property_set_is_given_to_each_object_as_set_dot_property_text() {
        let file = read(FILE).expect("a file");
        let props = properties_of(&file);
        assert_eq!(
            props.get(&3),
            Some(&vec![(
                "Pset_WallCommon.FireRating".to_owned(),
                "60".to_owned()
            )])
        );
    }

    #[test]
    fn an_item_takes_the_colour_of_its_surface_style() {
        let file = read(FILE).expect("a file");
        assert_eq!(colours_of(&file).get(&9), Some(&[0.5, 0.25, 0.125]));
    }
}

#[cfg(test)]
mod loop_tests {
    use super::*;
    use crate::read::read;

    #[test]
    fn a_surface_style_that_refers_to_itself_gives_no_colour_and_the_file_still_reads() {
        let text = "ISO-10303-21;\nHEADER;\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n\
#7=IFCSURFACESTYLE('st',.BOTH.,(#7));\n\
#8=IFCPRESENTATIONSTYLEASSIGNMENT((#7));\n\
#9=IFCEXTRUDEDAREASOLID($,$,$,1.);\n\
#10=IFCSTYLEDITEM(#9,(#8),$);\n\
ENDSEC;\nEND-ISO-10303-21;\n";
        let file = read(text).expect("a file");
        assert!(!colours_of(&file).contains_key(&9));
    }
}

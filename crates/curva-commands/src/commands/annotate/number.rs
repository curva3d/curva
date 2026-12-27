//! `Number`: gives the picked objects their numbers, one sequence per kind (`D01`), per level
//! (`1.02`) or per room (`1.02-03`), with a prefix typed by hand when given. Only the picked objects
//! with no number get one, unless `Mode` is `All`, which renumbers them afresh, in plan order. A
//! number that is given stays, so renumbering is only ever asked for.

use crate::Message;
use crate::commands::arguments::objects;
use crate::recipe::{Context, Edit, Made, OptionDef, Recipe, StepDef};
use curva_document::Shape;
use curva_document::schedule::{Scheme, numbers_in, scheme_of};

/// The option that picks the scheme the numbers are built in.
const SCHEME: &str = "Scheme";
/// The option that types a prefix put before every number; empty for the scheme's own.
const PREFIX: &str = "Prefix";
/// The option that numbers the picked objects that have none, or all of them afresh.
const MODE: &str = "Mode";
const SCHEME_WORDS: [&str; 3] = ["Sequence", "Level", "Room"];
const MODE_WORDS: [&str; 2] = ["Blank", "All"];

/// The recipe.
#[derive(Default)]
pub struct Number;

impl Recipe for Number {
    const NAME: &'static str = "Number";
    const OPTIONS: &'static [OptionDef] = &[
        OptionDef::name(SCHEME, "Sequence"),
        OptionDef::name(PREFIX, ""),
        OptionDef::name(MODE, "Blank"),
    ];

    fn steps(&self, _cx: &Context<'_>) -> Vec<StepDef> {
        vec![StepDef::objects("prompt.number.objects")]
    }

    fn choices(&self, _cx: &Context<'_>, option: &str) -> Option<Vec<String>> {
        match option {
            SCHEME => Some(SCHEME_WORDS.map(str::to_owned).to_vec()),
            MODE => Some(MODE_WORDS.map(str::to_owned).to_vec()),
            _ => None,
        }
    }

    fn make(&self, cx: &Context<'_>) -> Result<Made, Message> {
        if cx.previewing {
            return Ok(Made::default());
        }
        let picked: Vec<u64> = objects(cx, 0).to_vec();
        let mut types: Vec<String> = picked
            .iter()
            .filter_map(|id| match &cx.doc.state().objects.iter().find(|o| o.id == *id)?.shape {
                Shape::Opo(opo) => Some(opo.opo_type.clone()),
                _ => None,
            })
            .collect();
        types.sort();
        types.dedup();
        let type_refs: Vec<&str> = types.iter().map(String::as_str).collect();
        let scheme = scheme_of(&cx.name(SCHEME));
        let typed = cx.name(PREFIX);
        let blank = cx.name(MODE) != "All";
        let prefix = if typed.is_empty() {
            match scheme {
                Scheme::Sequence => sequence_prefix(&types),
                Scheme::Level | Scheme::Room => String::new(),
            }
        } else {
            typed
        };
        let numbers: Vec<(u64, String)> = numbers_in(cx.doc, scheme, &prefix, &type_refs, blank)
            .into_iter()
            .filter(|(id, _)| picked.contains(id))
            .collect();
        let mut made = Made::default();
        let mut sorted: Vec<&String> = numbers.iter().map(|(_, n)| n).collect();
        sorted.sort_by(|a, b| curva_document::natural::natural_order(a, b));
        if let (Some(first), Some(last)) = (sorted.first(), sorted.last()) {
            made.message = Some(Message::with(
                "done.number.range",
                vec![numbers.len().to_string(), (*first).clone(), (*last).clone()],
            ));
            made.edits.push(Edit::SetNumbers(numbers));
        } else {
            made.message = Some(Message::with("done.number.none", Vec::new()));
        }
        Ok(made)
    }
}

/// The prefix a sequence starts with for the types picked: D for doors, W for windows, WL for
/// walls and S for slabs, as the tables number them.
fn sequence_prefix(types: &[String]) -> String {
    let first = types.first().map_or("", String::as_str);
    if first.starts_with("window") {
        "W".to_owned()
    } else if first.starts_with("wall") {
        "WL".to_owned()
    } else if first.starts_with("slab") {
        "S".to_owned()
    } else {
        "D".to_owned()
    }
}

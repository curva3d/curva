//! The style commands: `StyleNew` makes a style from an object chosen (its size for a column or a
//! beam, its layers and line for a wall or a slab), and `StyleAssign` gives the objects chosen the
//! style of a name typed. The actions themselves are in `curva_architecture::style::actions`.

use crate::commands::support::{ask_objects, chosen, unexpected};
use crate::{Answer, Command, Kind, Message, Request, Step};
use curva_architecture::style::actions::{self, ActionError};
use curva_document::Document;

/// Turns an action's refusal into the message the person reads.
fn refused(error: ActionError) -> Step {
    Step::Failed(match error {
        ActionError::Blank => Message::new("error.style.blank"),
        ActionError::NameTaken(name) => Message::with("error.style.taken", vec![name]),
        ActionError::NoSuchStyle(name) => Message::with("error.style.missing", vec![name]),
        ActionError::NoSuchSize(name) => Message::with("error.style.nosize", vec![name]),
        ActionError::NoSuchLayer(_) => Message::new("error.style.nolayer"),
        ActionError::NotStyled(_) => Message::new("error.style.notstyled"),
        ActionError::InUse { name, users } => {
            Message::with("error.style.inuse", vec![name, users.to_string()])
        }
    })
}

/// `StyleNew`: makes a style from the object chosen, under a name typed.
#[derive(Default)]
pub struct StyleNew {
    object: Option<u64>,
}

impl Command for StyleNew {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.object, answer) {
            (None, answer) => {
                let objects = chosen(doc, &answer);
                let Some(&id) = objects.first() else {
                    return ask_objects("prompt.stylenew.object");
                };
                self.object = Some(id);
                Step::Ask(Request::new("prompt.stylenew.name", Kind::Path))
            }
            (Some(id), Some(Answer::Path(name))) => {
                match actions::new_from_object(doc, id, &name) {
                    Ok(()) => Step::Done(None),
                    Err(error) => refused(error),
                }
            }
            _ => unexpected(),
        }
    }
}

/// `StyleAssign`: gives the objects chosen the style of a name typed. The objects must be of the
/// kind the style is of; the others are left as they are.
#[derive(Default)]
pub struct StyleAssign {
    objects: Vec<u64>,
    kind: Option<&'static str>,
}

impl Command for StyleAssign {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match (self.kind, answer) {
            (None, answer) => {
                let objects = chosen(doc, &answer);
                let kind = objects
                    .iter()
                    .find_map(|id| doc.opo_object(*id))
                    .and_then(|o| actions::member_kind(&o.opo_type));
                let Some(kind) = kind else {
                    return ask_objects("prompt.styleassign.object");
                };
                self.objects = objects;
                self.kind = Some(kind);
                Step::Ask(Request::new("prompt.styleassign.name", Kind::Path))
            }
            (Some(kind), Some(Answer::Path(name))) => {
                match actions::assign(doc, &self.objects, kind, name.trim(), None) {
                    Ok(_) => Step::Done(None),
                    Err(error) => refused(error),
                }
            }
            _ => unexpected(),
        }
    }
}

/// The style an object chosen takes, as its kind and name; `None` when it takes none.
fn style_of_pick(doc: &Document, answer: &Option<Answer>) -> Option<(&'static str, String)> {
    chosen(doc, answer).iter().find_map(|id| {
        let object = doc.opo_object(*id)?;
        let kind = actions::member_kind(&object.opo_type)?;
        let style = object.style.as_ref()?;
        Some((kind, style.name.clone()))
    })
}

/// `StyleBack`: takes what the objects chosen hold by hand off them, so they show their style again.
#[derive(Default)]
pub struct StyleBack;

impl Command for StyleBack {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        let objects = chosen(doc, &answer);
        if objects.is_empty() {
            return ask_objects("prompt.styleback.objects");
        }
        actions::back_to_style(doc, &objects);
        Step::Done(None)
    }
}

/// `StyleDuplicate`: picks an object of a style, then copies that style under a name typed.
#[derive(Default)]
pub struct StyleDuplicate {
    from: Option<(&'static str, String)>,
}

impl Command for StyleDuplicate {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match self.from.clone() {
            None => {
                let Some(from) = style_of_pick(doc, &answer) else {
                    return ask_objects("prompt.stylecopy.object");
                };
                self.from = Some(from);
                Step::Ask(Request::new("prompt.styleduplicate.name", Kind::Path))
            }
            Some((kind, from)) => match answer {
                Some(Answer::Path(to)) => match actions::duplicate(doc, kind, &from, &to) {
                    Ok(()) => Step::Done(None),
                    Err(error) => refused(error),
                },
                _ => unexpected(),
            },
        }
    }
}

/// `StyleRename`: picks an object of a style, then renames that style, and every object in it.
#[derive(Default)]
pub struct StyleRename {
    from: Option<(&'static str, String)>,
}

impl Command for StyleRename {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match self.from.clone() {
            None => {
                let Some(from) = style_of_pick(doc, &answer) else {
                    return ask_objects("prompt.stylecopy.object");
                };
                self.from = Some(from);
                Step::Ask(Request::new("prompt.stylerename.name", Kind::Path))
            }
            Some((kind, from)) => match answer {
                Some(Answer::Path(to)) => match actions::rename(doc, kind, &from, &to) {
                    Ok(_) => Step::Done(None),
                    Err(error) => refused(error),
                },
                _ => unexpected(),
            },
        }
    }
}

/// `StyleDelete`: picks an object of a style, then deletes the style. While objects use it the
/// delete is refused, unless a replacement style is named; the objects then take that one.
#[derive(Default)]
pub struct StyleDelete {
    of: Option<(&'static str, String)>,
}

impl Command for StyleDelete {
    fn step(&mut self, doc: &mut Document, answer: Option<Answer>) -> Step {
        match self.of.clone() {
            None => {
                let Some(of) = style_of_pick(doc, &answer) else {
                    return ask_objects("prompt.stylecopy.object");
                };
                self.of = Some(of);
                Step::Ask(Request {
                    allow_empty: true,
                    ..Request::new("prompt.styledelete.replace", Kind::Path)
                })
            }
            Some((kind, name)) => match answer {
                Some(Answer::Empty) => match actions::delete(doc, kind, &name, None) {
                    Ok(_) => Step::Done(None),
                    Err(error) => refused(error),
                },
                Some(Answer::Path(replace)) => {
                    match actions::delete(doc, kind, &name, Some(replace.trim())) {
                        Ok(_) => Step::Done(None),
                        Err(error) => refused(error),
                    }
                }
                _ => unexpected(),
            },
        }
    }
}

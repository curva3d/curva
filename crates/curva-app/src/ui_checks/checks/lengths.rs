//! `--check lengths`: the lengths of a wall and a door in Properties, in each unit a model can have.

use super::architecture::frame_wall;
use super::*;
use curva_document::Unit;

pub(super) fn lengths() -> Vec<Step> {
    vec![
        Step::Start,
        Step::Settle,
        Step::Command("wall"),
        Step::Command("0,0"),
        Step::Command("5000,0"),
        Step::Command(""),
        Step::Command("door"),
        Step::Command("2000,0"),
        Step::Do("frame the wall", frame_wall),
        Step::Click(Spot::Tab(layout::Piece::Properties), false),
        Step::Do("select the wall", |c, _, _| select(c, false)),
        Step::Wait(SETTLE),
        Step::Picture("lengths-wall-mm.png"),
        Step::Do("select the door", |c, _, _| select(c, true)),
        Step::Wait(SETTLE),
        Step::Picture("lengths-door-mm.png"),
        Step::Do("the model in metres", |c, _, _| in_unit(c, Unit::Metres)),
        Step::Wait(SETTLE),
        Step::Picture("lengths-door-m.png"),
        Step::Do("the model in feet", |c, _, _| in_unit(c, Unit::Feet)),
        Step::Wait(SETTLE),
        Step::Picture("lengths-door-ft.png"),
        Step::Check("U1 the door is still 0.9 m wide by its type", |c, _, _| {
            let door = c.doc.state().objects.last().map(|o| o.id);
            let kept = door
                .and_then(|id| c.doc.opo_object(id))
                .is_none_or(|door| door.values.contains_key("nominal_width"));
            if kept {
                Err("changing the unit gave the door a width of its own".to_owned())
            } else {
                Ok("no width of its own".to_owned())
            }
        }),
    ]
}

/// Selects the door, or the wall it is in.
fn select(c: &mut Curva, door: bool) -> Result<String, String> {
    let objects = &c.doc.state().objects;
    let found = if door {
        objects.last()
    } else {
        objects.first()
    };
    let id = found.map(|o| o.id).ok_or("nothing was made")?;
    c.doc.select(&[id]);
    Ok(format!("selected object {id}"))
}

fn in_unit(c: &mut Curva, unit: Unit) -> Result<String, String> {
    c.doc.set_unit(unit, true);
    Ok(format!("the model is in {}", unit.symbol()))
}

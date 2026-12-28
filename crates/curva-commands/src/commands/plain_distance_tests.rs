//! A plain distance (`OptionDef::distance`, not `OptionDef::size`) has its default in the model's
//! unit. A real size such as a wall's 3000 mm must be declared with `OptionDef::size`, which
//! converts its default to the model's unit; a plain distance above the limit is a size declared
//! by mistake.

use crate::commands::COMMANDS;
use crate::recipe::OptionKind;

/// The most a plain distance's default may be, in the model's unit, before it looks like a size.
const LIMIT: f64 = 10.0;

/// Plain distances above the limit that really are not sizes, as `(command, option, reason)`.
/// Empty: no command on main has one, so nothing is excepted.
const EXCEPTIONS: &[(&str, &str, &str)] = &[];

#[test]
fn no_plain_distance_has_a_default_that_looks_like_a_size() {
    let mut found = Vec::new();
    for def in &COMMANDS {
        for option in def.options {
            let OptionKind::Distance {
                default,
                millimetres: false,
                ..
            } = option.kind
            else {
                continue;
            };
            let excepted = EXCEPTIONS
                .iter()
                .any(|(command, name, _)| *command == def.name && *name == option.name);
            if default > LIMIT && !excepted {
                found.push(format!("{} {} = {default}", def.name, option.name));
            }
        }
    }
    assert!(
        found.is_empty(),
        "plain distances above {LIMIT} should be OptionDef::size: {found:?}"
    );
}

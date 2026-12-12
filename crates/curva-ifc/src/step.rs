//! STEP text for IFC files: each entity is one `#n=TYPE(arguments);` line in the DATA section of an
//! ISO 10303-21 file. Only what the IFC writer uses is here.

use std::fmt::Write as _;

/// One argument of an entity.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    /// A reference to another entity, by its number.
    Ref(u32),
    /// A string, written in single quotes.
    Text(String),
    /// A real number; always written with a decimal point, as STEP requires.
    Real(f64),
    /// An integer.
    Int(i64),
    /// An enumeration value, written between dots, such as `.ELEMENT.`.
    Enum(&'static str),
    /// A list of arguments, in parentheses.
    List(Vec<Arg>),
    /// An absent optional argument, written `$`.
    Nil,
    /// A derived attribute, written `*`.
    Derived,
    /// A typed value, such as `IFCBOOLEAN(.T.)`: the type name and its value.
    Typed(&'static str, Box<Arg>),
}

/// Collects entities and numbers them from 1.
#[derive(Debug, Default)]
pub struct Writer {
    lines: Vec<String>,
}

impl Writer {
    /// Adds an entity and returns its number.
    pub fn add(&mut self, entity: &str, args: &[Arg]) -> u32 {
        let id = u32::try_from(self.lines.len() + 1).unwrap_or(u32::MAX);
        let body: Vec<String> = args.iter().map(arg_text).collect();
        self.lines
            .push(format!("#{id}={entity}({});", body.join(",")));
        id
    }

    /// The whole file: the ISO header with the given `FILE_DESCRIPTION`, `FILE_NAME` and
    /// `FILE_SCHEMA` lines, then the entities.
    #[must_use]
    pub fn file(&self, header: &str) -> String {
        let mut out = String::from("ISO-10303-21;\nHEADER;\n");
        out.push_str(header);
        out.push_str("ENDSEC;\nDATA;\n");
        for line in &self.lines {
            let _ = writeln!(out, "{line}");
        }
        out.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        out
    }
}

fn arg_text(arg: &Arg) -> String {
    match arg {
        Arg::Ref(id) => format!("#{id}"),
        Arg::Text(text) => format!("'{}'", text.replace('\'', "''")),
        Arg::Real(value) => {
            let text = format!("{value}");
            if text.contains('.') {
                text
            } else {
                format!("{text}.")
            }
        }
        Arg::Int(value) => value.to_string(),
        Arg::Enum(name) => format!(".{name}."),
        Arg::List(items) => {
            let inner: Vec<String> = items.iter().map(arg_text).collect();
            format!("({})", inner.join(","))
        }
        Arg::Nil => "$".to_owned(),
        Arg::Derived => "*".to_owned(),
        Arg::Typed(ty, value) => format!("{ty}({})", arg_text(value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reals_always_have_a_point_and_text_escapes_quotes() {
        assert_eq!(arg_text(&Arg::Real(2.0)), "2.");
        assert_eq!(arg_text(&Arg::Real(2.5)), "2.5");
        assert_eq!(arg_text(&Arg::Real(0.00001)), "0.00001");
        assert_eq!(arg_text(&Arg::Text("Bob's wall".into())), "'Bob''s wall'");
    }

    #[test]
    fn entities_are_numbered_from_one_and_lists_nest() {
        let mut w = Writer::default();
        let a = w.add(
            "IFCCARTESIANPOINT",
            &[Arg::List(vec![Arg::Real(1.0), Arg::Real(0.0)])],
        );
        let b = w.add(
            "IFCDIRECTION",
            &[Arg::List(vec![Arg::Ref(a), Arg::Nil, Arg::Enum("ELEMENT")])],
        );
        assert_eq!((a, b), (1, 2));
        let text = w.file("FILE_SCHEMA(('IFC4X3_ADD2'));\n");
        assert!(text.contains("#1=IFCCARTESIANPOINT((1.,0.));"));
        assert!(text.contains("#2=IFCDIRECTION((#1,$,.ELEMENT.));"));
        assert!(text.starts_with("ISO-10303-21;\nHEADER;\n"));
        assert!(text.ends_with("ENDSEC;\nEND-ISO-10303-21;\n"));
    }
}

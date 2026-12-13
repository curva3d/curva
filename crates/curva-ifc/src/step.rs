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
    problems: Vec<String>,
}

impl Writer {
    /// Adds an entity and returns its number. What STEP cannot take is written as `$` and noted
    /// in [`Writer::problems`], so the file is still whole and the fault is visible.
    pub fn add(&mut self, entity: &str, args: &[Arg]) -> u32 {
        let id = u32::try_from(self.lines.len() + 1).unwrap_or(u32::MAX);
        if !is_name(entity) {
            self.problems
                .push(format!("#{id}: {entity:?} is not a STEP entity name"));
        }
        let body: Vec<String> = args
            .iter()
            .map(|arg| arg_text(arg, id, &mut self.problems))
            .collect();
        self.lines
            .push(format!("#{id}={entity}({});", body.join(",")));
        id
    }

    /// What STEP cannot take, found while writing: one line per fault, naming the entity. Empty
    /// for a file that can be read.
    #[cfg(test)]
    #[must_use]
    pub fn problems(&self) -> &[String] {
        &self.problems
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

/// The text of one argument of entity `id`. A value STEP cannot take is written as `$` and
/// added to `problems`.
fn arg_text(arg: &Arg, id: u32, problems: &mut Vec<String>) -> String {
    match arg {
        Arg::Ref(target) => format!("#{target}"),
        Arg::Text(text) => format!("'{}'", escape(text)),
        Arg::Real(value) => {
            if !value.is_finite() {
                problems.push(format!("#{id}: {value} is not a number STEP can take"));
                return "$".to_owned();
            }
            // Rounded to 1e-9, well under the file's precision, so 115.00000000000001 is 115.
            let rounded = (value * 1e9).round() / 1e9 + 0.0;
            let text = format!("{rounded}");
            if text.contains('.') {
                text
            } else {
                format!("{text}.")
            }
        }
        Arg::Int(value) => value.to_string(),
        Arg::Enum(name) => {
            if !is_name(name) {
                problems.push(format!("#{id}: .{name}. is not a STEP enumeration"));
            }
            format!(".{name}.")
        }
        Arg::List(items) => {
            let inner: Vec<String> = items
                .iter()
                .map(|item| arg_text(item, id, problems))
                .collect();
            format!("({})", inner.join(","))
        }
        Arg::Nil => "$".to_owned(),
        Arg::Derived => "*".to_owned(),
        Arg::Typed(ty, value) => {
            if !is_name(ty) {
                problems.push(format!("#{id}: {ty:?} is not a STEP type name"));
            }
            format!("{ty}({})", arg_text(value, id, problems))
        }
    }
}

/// A string's text as ISO 10303-21 §6.4.3 writes it, so the file stays plain ASCII: an apostrophe
/// is doubled, a backslash is doubled, a control character is `\X\` and two hex digits, and any
/// other non-ASCII character is `\X2\` with its UTF-16 code units in hex, then `\X0\`.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\'' => out.push_str("''"),
            '\\' => out.push_str("\\\\"),
            ' '..='~' => out.push(c),
            c if u32::from(c) < 0x20 || u32::from(c) == 0x7F => {
                let _ = write!(out, "\\X\\{:02X}", u32::from(c));
            }
            c => {
                out.push_str("\\X2\\");
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units).iter() {
                    let _ = write!(out, "{unit:04X}");
                }
                out.push_str("\\X0\\");
            }
        }
    }
    out
}

/// An entity, type or enumeration name: an upper-case letter, then upper-case letters, digits and
/// underscores, as the schema spells them.
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some('A'..='Z'))
        && chars.all(|c| matches!(c, 'A'..='Z' | '0'..='9' | '_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(arg: &Arg) -> String {
        arg_text(arg, 1, &mut Vec::new())
    }

    #[test]
    fn reals_always_have_a_point_and_text_escapes_quotes() {
        assert_eq!(text(&Arg::Real(2.0)), "2.");
        assert_eq!(text(&Arg::Real(2.5)), "2.5");
        assert_eq!(text(&Arg::Real(0.00001)), "0.00001");
        assert_eq!(text(&Arg::Text("Bob's wall".into())), "'Bob''s wall'");
    }

    #[test]
    fn a_backslash_is_doubled_and_a_control_character_is_hex() {
        assert_eq!(escape("a\\b"), "a\\\\b");
        assert_eq!(escape("tab\there"), "tab\\X\\09here");
        assert_eq!(escape("\u{7f}"), "\\X\\7F");
    }

    #[test]
    fn non_ascii_text_is_written_as_utf16_hex_so_the_file_stays_ascii() {
        assert_eq!(escape("é"), "\\X2\\00E9\\X0\\");
        assert_eq!(escape("Parede ç"), "Parede \\X2\\00E7\\X0\\");
        // A character beyond the basic plane is a surrogate pair.
        assert_eq!(escape("😀"), "\\X2\\D83DDE00\\X0\\");
        assert!(escape("é😀ç").is_ascii());
    }

    #[test]
    fn a_number_that_is_not_finite_is_refused_and_noted() {
        let mut w = Writer::default();
        let id = w.add("IFCLENGTHMEASURE", &[Arg::Real(f64::NAN)]);
        assert_eq!(id, 1);
        assert!(w.file("").contains("#1=IFCLENGTHMEASURE($);"));
        assert_eq!(w.problems().len(), 1);
        assert!(w.problems()[0].contains("#1"));
    }

    #[test]
    fn names_that_are_not_schema_names_are_noted() {
        let mut w = Writer::default();
        w.add("IFCWALL", &[Arg::Enum("ELEMENTED")]);
        w.add("ifcWall", &[]);
        w.add("IFCWALL", &[Arg::Typed("ifcBoolean", Box::new(Arg::Nil))]);
        w.add("IFCWALL", &[Arg::Enum("NOT A NAME")]);
        assert_eq!(w.problems().len(), 3);
        assert!(w.problems()[0].contains("ifcWall"));
    }

    #[test]
    fn a_clean_file_has_no_problems() {
        let mut w = Writer::default();
        w.add("IFCWALL", &[Arg::Text("Parede".into()), Arg::Real(1.0)]);
        assert!(w.problems().is_empty());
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

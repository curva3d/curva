//! Reads an IFC file (ISO 10303-21, STEP text) into its entities: each `#n=KIND(arguments);` as a
//! number, a kind and its arguments, in one pass over the text. Geometry and meaning are left to the
//! importer; this only reads the file's structure. A broken line is reported with its line number.

/// One argument of an entity, as the file writes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `$`: an absent optional argument.
    Nil,
    /// `*`: a derived attribute.
    Derived,
    /// `#n`: a reference to another entity.
    Ref(u32),
    /// `'...'`: a string, with its escapes decoded.
    Text(String),
    /// A real number, such as `2.5` or `1.E-3`.
    Real(f64),
    /// An integer.
    Int(i64),
    /// `.NAME.`: an enumeration, a logical (`.T.`, `.F.`, `.U.`) included.
    Enum(String),
    /// `( ... )`: a list.
    List(Vec<Value>),
    /// `IFCNAME(...)`: a typed value, such as `IFCLABEL('x')`, with its arguments.
    Typed(String, Vec<Value>),
}

/// One entity: its number, its kind (such as `IFCWALL`), its arguments and the line it starts on.
#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    /// Its number, as `#n` names it.
    pub id: u32,
    /// Its kind, in capitals (`IFCWALL`).
    pub kind: String,
    /// Its arguments, in order.
    pub args: Vec<Value>,
    /// The line it starts on, from 1.
    pub line: usize,
}

/// A read file: its schema (`IFC2X3`, `IFC4`, `IFC4X3_ADD2`...) and its entities, in file order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    /// The schema name from the header, such as `IFC4`.
    pub schema: String,
    /// Every entity of the data section, in file order.
    pub entities: Vec<Entity>,
}

/// Why a file could not be read, and on which line.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadError {
    /// The line the broken statement starts on, from 1.
    pub line: usize,
    /// What is wrong with it.
    pub message: String,
}

/// Reads the text of an IFC file.
///
/// # Errors
///
/// When a statement is broken, or the file is not STEP text; the error names the line.
pub fn read(text: &str) -> Result<File, ReadError> {
    let mut p = Parser {
        bytes: text.as_bytes(),
        at: 0,
        line: 1,
    };
    p.expect_word("ISO-10303-21")?;
    p.expect_byte(b';')?;
    let mut file = File::default();
    p.skip_space();
    if p.peek_word() == "HEADER" {
        p.expect_word("HEADER")?;
        p.expect_byte(b';')?;
        while p.peek_word() != "ENDSEC" {
            let line = p.line;
            let kind = p.word()?;
            p.expect_byte(b'(')?;
            let args = p.arguments()?;
            p.expect_byte(b';')?;
            if kind == "FILE_SCHEMA" {
                file.schema = schema_of(&args)
                    .ok_or_else(|| p.error_at(line, "FILE_SCHEMA has no schema name"))?;
            }
            p.skip_space();
        }
        p.expect_word("ENDSEC")?;
        p.expect_byte(b';')?;
    }
    // The data section opens as `DATA;` (ISO 10303-21 section 8.2), with no arguments.
    p.expect_word("DATA")?;
    p.expect_byte(b';')?;
    loop {
        p.skip_space();
        if p.peek_word() == "ENDSEC" {
            break;
        }
        let line = p.line;
        p.expect_byte(b'#')?;
        let id = p.number()?;
        p.expect_byte(b'=')?;
        p.skip_space();
        if p.peek_byte() == Some(b'(') {
            return Err(p.error_at(
                line,
                "complex entities (several kinds in one #n) are not read",
            ));
        }
        let kind = p.word()?;
        p.expect_byte(b'(')?;
        let args = p.arguments()?;
        p.expect_byte(b';')?;
        file.entities.push(Entity {
            id,
            kind,
            args,
            line,
        });
    }
    Ok(file)
}

/// The first schema name in `FILE_SCHEMA(('IFC4X3_ADD2'))`.
fn schema_of(args: &[Value]) -> Option<String> {
    let Value::List(names) = args.first()? else {
        return None;
    };
    match names.first()? {
        Value::Text(name) => Some(name.clone()),
        _ => None,
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
    line: usize,
}

impl Parser<'_> {
    fn error_at(&self, line: usize, message: &str) -> ReadError {
        ReadError {
            line,
            message: message.to_owned(),
        }
    }

    fn error(&self, message: &str) -> ReadError {
        self.error_at(self.line, message)
    }

    fn peek_byte(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek_byte()?;
        self.at += 1;
        if byte == b'\n' {
            self.line += 1;
        }
        Some(byte)
    }

    /// Skips spaces, line breaks and `/* ... */` comments.
    fn skip_space(&mut self) {
        loop {
            match self.peek_byte() {
                Some(b) if b.is_ascii_whitespace() => {
                    self.bump();
                }
                Some(b'/') if self.bytes.get(self.at + 1) == Some(&b'*') => {
                    while let Some(b) = self.bump() {
                        if b == b'*' && self.peek_byte() == Some(b'/') {
                            self.bump();
                            break;
                        }
                    }
                }
                _ => break,
            }
        }
    }

    /// The upper-case word at the cursor, without moving it; empty when there is none.
    fn peek_word(&mut self) -> String {
        self.skip_space();
        let rest = &self.bytes[self.at..];
        let len = rest
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b == b'-')
            .count();
        String::from_utf8_lossy(&rest[..len]).into_owned()
    }

    fn word(&mut self) -> Result<String, ReadError> {
        let word = self.peek_word();
        if word.is_empty() {
            return Err(self.error("expected a name"));
        }
        self.at += word.len();
        Ok(word)
    }

    fn expect_word(&mut self, want: &str) -> Result<(), ReadError> {
        if self.peek_word() == want {
            self.at += want.len();
            Ok(())
        } else {
            Err(self.error(&format!("expected {want}")))
        }
    }

    fn expect_byte(&mut self, want: u8) -> Result<(), ReadError> {
        self.skip_space();
        if self.peek_byte() == Some(want) {
            self.bump();
            Ok(())
        } else {
            Err(self.error(&format!("expected '{}'", want as char)))
        }
    }

    /// An unsigned integer, for an entity's number.
    fn number(&mut self) -> Result<u32, ReadError> {
        let start = self.at;
        while self.peek_byte().is_some_and(|b| b.is_ascii_digit()) {
            self.bump();
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .ok()
            .and_then(|digits| digits.parse().ok())
            .ok_or_else(|| self.error("expected an entity number"))
    }

    /// The arguments up to and including the closing `)`, after the opening one.
    fn arguments(&mut self) -> Result<Vec<Value>, ReadError> {
        let mut args = Vec::new();
        self.skip_space();
        if self.peek_byte() == Some(b')') {
            self.bump();
            return Ok(args);
        }
        loop {
            args.push(self.value()?);
            self.skip_space();
            match self.bump() {
                Some(b',') => {}
                Some(b')') => return Ok(args),
                _ => return Err(self.error("expected ',' or ')'")),
            }
        }
    }

    fn value(&mut self) -> Result<Value, ReadError> {
        self.skip_space();
        match self.peek_byte() {
            Some(b'$') => {
                self.bump();
                Ok(Value::Nil)
            }
            Some(b'*') => {
                self.bump();
                Ok(Value::Derived)
            }
            Some(b'#') => {
                self.bump();
                Ok(Value::Ref(self.number()?))
            }
            Some(b'\'') => self.text(),
            Some(b'.') => {
                self.bump();
                let name = self.word()?;
                self.expect_byte(b'.')?;
                Ok(Value::Enum(name))
            }
            Some(b'(') => {
                self.bump();
                Ok(Value::List(self.arguments()?))
            }
            Some(b) if b == b'-' || b == b'+' || b.is_ascii_digit() => self.real_or_int(),
            Some(b) if b.is_ascii_alphabetic() => {
                let name = self.word()?;
                self.expect_byte(b'(')?;
                Ok(Value::Typed(name, self.arguments()?))
            }
            _ => Err(self.error("expected a value")),
        }
    }

    /// A string: `''` is one quote, and the escapes (see `escape`) are decoded to characters.
    fn text(&mut self) -> Result<Value, ReadError> {
        self.bump();
        let mut out = String::new();
        // Plain bytes gather here until an escape or the end, so a UTF-8 character written as is
        // comes out whole.
        let mut plain: Vec<u8> = Vec::new();
        loop {
            match self.bump() {
                None => return Err(self.error("a string is not closed")),
                Some(b'\'') => {
                    if self.peek_byte() == Some(b'\'') {
                        self.bump();
                        plain.push(b'\'');
                    } else {
                        out.push_str(&String::from_utf8_lossy(&plain));
                        return Ok(Value::Text(out));
                    }
                }
                Some(b'\\') => {
                    out.push_str(&String::from_utf8_lossy(&std::mem::take(&mut plain)));
                    self.escape(&mut out)?;
                }
                Some(b) => plain.push(b),
            }
        }
    }

    /// One escape after its backslash: `\X2\` (UTF-16 units), `\X4\` (code points), `\X\hh`
    /// (one byte) and `\S\c` (a byte with its top bit set). Any other backslash is kept as it is.
    fn escape(&mut self, out: &mut String) -> Result<(), ReadError> {
        if self.bytes[self.at..].starts_with(b"X2\\") {
            self.at += 3;
            self.utf16_run(out)
        } else if self.bytes[self.at..].starts_with(b"X4\\") {
            self.at += 3;
            self.code_point_run(out)
        } else if self.bytes[self.at..].starts_with(b"X\\") {
            self.at += 2;
            let hex = self.take_hex(2)?;
            out.push(char::from(hex as u8));
            Ok(())
        } else if self.bytes[self.at..].starts_with(b"S\\") {
            self.at += 2;
            let Some(b) = self.bump() else {
                return Err(self.error("a \\S\\ escape has no character after it"));
            };
            out.push(char::from(b | 0x80));
            Ok(())
        } else {
            out.push('\\');
            Ok(())
        }
    }

    /// Eight hex digits per code point, until `\X0\`.
    fn code_point_run(&mut self, out: &mut String) -> Result<(), ReadError> {
        while !self.bytes[self.at..].starts_with(b"\\X0\\") {
            let code = self.take_hex(8)?;
            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
        }
        self.at += 4;
        Ok(())
    }

    /// Four hex digits per UTF-16 unit, until `\X0\`.
    fn utf16_run(&mut self, out: &mut String) -> Result<(), ReadError> {
        // A surrogate pair (two units for one character) only decodes once both units are in.
        let mut units: Vec<u16> = Vec::new();
        while !self.bytes[self.at..].starts_with(b"\\X0\\") {
            units.push(self.take_hex(4)? as u16);
        }
        self.at += 4;
        out.extend(char::decode_utf16(units).map(|c| c.unwrap_or('\u{fffd}')));
        Ok(())
    }

    fn take_hex(&mut self, digits: usize) -> Result<u32, ReadError> {
        let slice = self
            .bytes
            .get(self.at..self.at + digits)
            .ok_or_else(|| self.error("an escape is cut short"))?;
        let text = std::str::from_utf8(slice).map_err(|_| self.error("an escape is not hex"))?;
        let value =
            u32::from_str_radix(text, 16).map_err(|_| self.error("an escape is not hex"))?;
        self.at += digits;
        Ok(value)
    }

    fn real_or_int(&mut self) -> Result<Value, ReadError> {
        let start = self.at;
        let mut real = false;
        while let Some(b) = self.peek_byte() {
            match b {
                b'0'..=b'9' | b'+' | b'-' => {}
                b'.' | b'E' | b'e' => real = true,
                _ => break,
            }
            self.bump();
        }
        let text = std::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| self.error("a number is not text"))?;
        if real {
            text.parse::<f64>()
                .map(Value::Real)
                .map_err(|_| self.error("a number is not read"))
        } else {
            text.parse::<i64>()
                .map(Value::Int)
                .map_err(|_| self.error("an integer is not read"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition'),'2;1');\nFILE_SCHEMA(('IFC4X3_ADD2'));\nENDSEC;\nDATA;\n#1=IFCLABEL('It''s');\n#2=IFCWALL('g',#1,$,*,(1.5,-2.E-3,3),.T.);\nENDSEC;\nEND-ISO-10303-21;\n";

    #[test]
    fn a_file_reads_its_schema_and_its_entities_in_order() {
        let file = read(FILE).expect("a file");
        assert_eq!(file.schema, "IFC4X3_ADD2");
        assert_eq!(file.entities.len(), 2);
        assert_eq!(file.entities[1].id, 2);
        assert_eq!(file.entities[1].kind, "IFCWALL");
        assert_eq!(file.entities[1].line, 8);
    }

    #[test]
    fn arguments_keep_their_kinds_and_quotes_are_doubled_in_strings() {
        let file = read(FILE).expect("a file");
        assert_eq!(file.entities[0].args, vec![Value::Text("It's".into())]);
        assert_eq!(
            file.entities[1].args,
            vec![
                Value::Text("g".into()),
                Value::Ref(1),
                Value::Nil,
                Value::Derived,
                Value::List(vec![Value::Real(1.5), Value::Real(-0.002), Value::Int(3)]),
                Value::Enum("T".into()),
            ]
        );
    }

    #[test]
    fn an_ifc2x3_header_reads_its_schema_too() {
        let text = FILE.replace("IFC4X3_ADD2", "IFC2X3");
        assert_eq!(read(&text).expect("a file").schema, "IFC2X3");
    }

    #[test]
    fn unicode_escapes_are_decoded() {
        let text = FILE.replace("It''s", "\\X2\\00C900E9\\X0\\");
        let file = read(&text).expect("a file");
        assert_eq!(
            file.entities[0].args,
            // \X2\00C9 is capital E with acute (U+00C9), then 00E9 is e with acute.
            vec![Value::Text("\u{c9}\u{e9}".into())]
        );
    }

    #[test]
    fn a_utf16_surrogate_pair_is_one_character() {
        // D83D DE00 is U+1F600 in UTF-16: a high and a low surrogate, one character.
        let text = FILE.replace("It''s", "\\X2\\D83DDE00\\X0\\");
        assert_eq!(
            read(&text).expect("a file").entities[0].args,
            vec![Value::Text("\u{1f600}".into())]
        );
    }

    #[test]
    fn a_comment_between_statements_is_skipped() {
        let text = FILE.replace(
            "#2=IFCWALL",
            "/* a note, with 'quotes' and #9=NOT(a statement) */\n#2=IFCWALL",
        );
        let file = read(&text).expect("a file");
        assert_eq!(file.entities.len(), 2);
        assert_eq!(file.entities[1].kind, "IFCWALL");
    }

    #[test]
    fn the_shift_and_code_point_escapes_are_decoded() {
        // \S\A is A with its top bit set: capital A with acute, U+00C1 (ISO 10303-21, 6.4.3).
        let shifted = FILE.replace("It''s", "\\S\\A");
        assert_eq!(
            read(&shifted).expect("a file").entities[0].args,
            vec![Value::Text("\u{c1}".into())]
        );
        // \X4\ takes eight hex digits per code point: U+1F600 is one character, not two.
        let code_point = FILE.replace("It''s", "\\X4\\0001F600\\X0\\");
        assert_eq!(
            read(&code_point).expect("a file").entities[0].args,
            vec![Value::Text("\u{1f600}".into())]
        );
    }

    #[test]
    fn a_character_written_as_is_in_utf8_comes_out_whole() {
        let text = FILE.replace("It''s", "caf\u{e9}");
        assert_eq!(
            read(&text).expect("a file").entities[0].args,
            vec![Value::Text("caf\u{e9}".into())]
        );
    }

    #[test]
    fn every_entity_of_a_curva_export_reads_back_with_its_count_and_kind() {
        let cube = curva_kernel::Body::cuboid([10.0, 0.0, 0.0], [10.0; 3]).unwrap();
        let text = crate::solid::solids_view(
            "Model",
            "2026-12-27T00:00:00",
            &[("Cube", &cube), ("Other", &cube)],
            1.0,
        )
        .unwrap();
        let read_back = read(&text).expect("Curva's own file reads");
        // Counted from the text itself, one `#n=KIND(` per statement, not by the reader.
        let mut written: std::collections::BTreeMap<String, usize> = Default::default();
        for line in text.lines() {
            let Some((_, after)) = line.strip_prefix('#').and_then(|r| r.split_once('=')) else {
                continue;
            };
            let kind: String = after
                .chars()
                .take_while(char::is_ascii_alphanumeric)
                .collect();
            *written.entry(kind).or_default() += 1;
        }
        let mut read_kinds: std::collections::BTreeMap<String, usize> = Default::default();
        for entity in &read_back.entities {
            *read_kinds.entry(entity.kind.clone()).or_default() += 1;
        }
        assert!(
            written.values().sum::<usize>() > 0,
            "the export has entities"
        );
        assert_eq!(read_kinds, written);
    }

    #[test]
    fn a_broken_line_is_reported_with_its_line_number() {
        let text = FILE.replace("#2=IFCWALL('g',#1,$,*,(1.5", "#2=IFCWALL('g',#1,$,*,(1.5)x");
        let error = read(&text).expect_err("a broken file");
        assert_eq!(error.line, 8);
        assert!(error.message.contains("expected"), "{}", error.message);
    }

    #[test]
    fn a_complex_entity_is_reported_not_read() {
        let text = FILE.replace(
            "#2=IFCWALL",
            "#2=(IFCWALL('g',#1,$,*,(1.5,-2.E-3,3),.T.)IFCX(1))\n#3=IFCWALL",
        );
        let error = read(&text).expect_err("a complex entity");
        assert_eq!(error.line, 8);
    }
}

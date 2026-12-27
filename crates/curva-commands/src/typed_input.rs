//! Reading what is typed on the command line, as plain functions: a sum such as `3000/2` or
//! `2*(3+4)` (numbers, the operators + - * / and brackets, no names), and a `Name=value` pair for
//! an option. Anything else is left to the usual reading of the typed text.

/// The value of a typed sum, or `None` when the text is not one or divides by zero. Spaces are
/// allowed around operators, but not between the digits of a number, so a feet-and-inches entry
/// such as `3 1/2` is not a sum.
#[must_use]
pub fn evaluate(text: &str) -> Option<f64> {
    let mut sum = Sum {
        text: text.trim().as_bytes(),
        at: 0,
    };
    let value = sum.expression()?;
    sum.skip_spaces();
    (sum.at == sum.text.len() && value.is_finite()).then_some(value)
}

/// The option name and the value typed after it, as in `Radius=250`: the name is letters only,
/// and both sides must be given.
#[must_use]
pub fn split_named(text: &str) -> Option<(&str, &str)> {
    let (name, value) = text.trim().split_once('=')?;
    let (name, value) = (name.trim(), value.trim());
    let letters = !name.is_empty() && name.chars().all(char::is_alphabetic);
    (letters && !value.is_empty()).then_some((name, value))
}

struct Sum<'a> {
    text: &'a [u8],
    at: usize,
}

impl Sum<'_> {
    fn expression(&mut self) -> Option<f64> {
        let mut value = self.term()?;
        loop {
            self.skip_spaces();
            match self.peek() {
                Some(b'+') => {
                    self.at += 1;
                    value += self.term()?;
                }
                Some(b'-') => {
                    self.at += 1;
                    value -= self.term()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn term(&mut self) -> Option<f64> {
        let mut value = self.factor()?;
        loop {
            self.skip_spaces();
            match self.peek() {
                Some(b'*') => {
                    self.at += 1;
                    value *= self.factor()?;
                }
                Some(b'/') => {
                    self.at += 1;
                    let divisor = self.factor()?;
                    if divisor == 0.0 {
                        return None;
                    }
                    value /= divisor;
                }
                _ => return Some(value),
            }
        }
    }

    fn factor(&mut self) -> Option<f64> {
        self.skip_spaces();
        match self.peek()? {
            b'(' => {
                self.at += 1;
                let value = self.expression()?;
                self.skip_spaces();
                if self.peek()? != b')' {
                    return None;
                }
                self.at += 1;
                Some(value)
            }
            b'-' => {
                self.at += 1;
                Some(-self.factor()?)
            }
            b'0'..=b'9' | b'.' => self.number(),
            _ => None,
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.at;
        while matches!(self.peek(), Some(b'0'..=b'9' | b'.')) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at])
            .ok()?
            .parse::<f64>()
            .ok()
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(b' ') {
            self.at += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_of_numbers_is_its_value() {
        assert_eq!(evaluate("3000/2"), Some(1500.0));
        assert_eq!(evaluate("2*(3+4)"), Some(14.0));
        assert_eq!(evaluate("10-2-3"), Some(5.0));
        assert_eq!(evaluate("3 - 2"), Some(1.0));
        assert_eq!(evaluate("2 * 3.5"), Some(7.0));
    }

    #[test]
    fn what_is_not_a_sum_is_not_read_as_one() {
        assert_eq!(evaluate("3 1/2"), None);
        assert_eq!(evaluate("1/0"), None);
        assert_eq!(evaluate("(1+2"), None);
        assert_eq!(evaluate("20mm"), None);
        assert_eq!(evaluate("abc"), None);
        assert_eq!(evaluate(""), None);
    }

    #[test]
    fn a_name_and_a_value_split_at_the_equals_sign() {
        assert_eq!(split_named("Radius=250"), Some(("Radius", "250")));
        assert_eq!(split_named(" Length = 2'6 "), Some(("Length", "2'6")));
        assert_eq!(split_named("Radius="), None);
        assert_eq!(split_named("=250"), None);
        assert_eq!(split_named("250"), None);
        assert_eq!(split_named("Ra1ius=2"), None);
    }
}

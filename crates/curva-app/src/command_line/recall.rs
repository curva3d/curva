//! The lines typed on the command line, for Up and Down and for the full history (F2). Only what
//! was submitted on the command line is kept, never text typed into another field, and the list
//! keeps the newest `LIMIT` lines across sessions.

/// The most lines kept.
pub(crate) const LIMIT: usize = 200;

/// The typed lines, oldest first, and where Up and Down have got to in them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Recall {
    lines: Vec<String>,
    at: Option<usize>,
}

impl Recall {
    /// The history saved with the settings, kept to its newest lines.
    pub(crate) fn from_saved(saved: &[String]) -> Self {
        let mut recall = Self::default();
        for line in saved {
            recall.lines.push(line.clone());
        }
        let excess = recall.lines.len().saturating_sub(LIMIT);
        recall.lines.drain(..excess);
        recall
    }

    /// The lines, oldest first.
    pub(crate) fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Adds a submitted line, unless it is empty or the same as the newest one. Returns whether it
    /// was added. Moving back through the history starts again from the newest line.
    pub(crate) fn push(&mut self, line: &str) -> bool {
        self.at = None;
        let line = line.trim();
        if line.is_empty() || self.lines.last().is_some_and(|last| last == line) {
            return false;
        }
        self.lines.push(line.to_owned());
        let excess = self.lines.len().saturating_sub(LIMIT);
        self.lines.drain(..excess);
        true
    }

    /// The line one step older than the last one returned, the oldest staying put. The first step
    /// goes to the newest line.
    pub(crate) fn older(&mut self) -> Option<&str> {
        let next = match self.at {
            None => self.lines.len().checked_sub(1)?,
            Some(index) => index.saturating_sub(1),
        };
        self.at = Some(next);
        self.lines.get(next).map(String::as_str)
    }

    /// The line one step newer. Past the newest line it gives an empty line and stops there, as
    /// the command line clears itself.
    pub(crate) fn newer(&mut self) -> Option<&str> {
        let index = self.at?;
        if index + 1 >= self.lines.len() {
            self.at = None;
            return Some("");
        }
        self.at = Some(index + 1);
        self.lines.get(index + 1).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_repeated_lines_are_not_kept_twice_in_a_row() {
        let mut recall = Recall::default();
        assert!(!recall.push("   "));
        assert!(recall.push("Line"));
        assert!(!recall.push("Line"));
        assert!(recall.push("Circle"));
        assert_eq!(recall.lines(), ["Line", "Circle"]);
    }

    #[test]
    fn up_goes_back_and_stops_at_the_oldest_line() {
        let mut recall = Recall::default();
        recall.push("Line");
        recall.push("Circle");
        assert_eq!(recall.older(), Some("Circle"));
        assert_eq!(recall.older(), Some("Line"));
        assert_eq!(recall.older(), Some("Line"));
    }

    #[test]
    fn down_comes_back_to_an_empty_line_after_the_newest() {
        let mut recall = Recall::default();
        recall.push("Line");
        recall.push("Circle");
        recall.older();
        recall.older();
        assert_eq!(recall.newer(), Some("Circle"));
        assert_eq!(recall.newer(), Some(""));
        assert_eq!(recall.newer(), None);
    }

    #[test]
    fn only_the_newest_lines_are_kept() {
        let mut recall = Recall::default();
        for index in 0..LIMIT + 5 {
            recall.push(&format!("Line {index}"));
        }
        assert_eq!(recall.lines().len(), LIMIT);
        assert_eq!(recall.lines()[0], "Line 5");
        let saved: Vec<String> = recall.lines().to_vec();
        assert_eq!(Recall::from_saved(&saved), recall);
    }
}

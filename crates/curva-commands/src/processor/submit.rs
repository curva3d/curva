//! The entry points for a typed line: the whole wait for scripts and tests, and the narrower
//! wait for the command line on screen.

use super::Processor;
use curva_document::Document;
use curva_kernel::Point;

impl Processor {
    /// Handles a line from the command line, including Enter on an empty line.
    pub fn submit(&mut self, doc: &mut Document, typed: &str) {
        self.submit_at(doc, typed, None);
    }

    /// As [`Self::submit`], with where the pointer aims in the model, if over a view: the running
    /// command can read it with the answer (`Context::cursor`), so a typed amount goes on the
    /// side the pointer is on, as in Rhino. Typed distances and angles held apply to it.
    ///
    /// Remakes of live results still running in the background (#live-booleans) are applied
    /// before the command reads the document, and again before this returns: a command, and the
    /// caller after it, always see the result as its inputs are now, however fast the remake was.
    pub fn submit_at(&mut self, doc: &mut Document, typed: &str, cursor: Option<Point>) {
        doc.finish_remakes(true);
        self.submit_line(doc, typed, cursor);
        doc.finish_remakes(true);
    }

    /// As [`Self::submit_at`], for the command line on screen. Only the remakes of the objects
    /// selected before and after the line are waited for, so a slow boolean elsewhere in the
    /// model does not hold the window while a command starts or ends. Scripts and tests use
    /// [`Self::submit_at`], which waits for every remake.
    pub fn submit_interactive_at(
        &mut self,
        doc: &mut Document,
        typed: &str,
        cursor: Option<Point>,
    ) {
        doc.finish_remakes_touching(&doc.selection());
        self.submit_line(doc, typed, cursor);
        doc.finish_remakes_touching(&doc.selection());
    }
}

//! The links a detail keeps to its frame on a sheet, which go with the frame: the view it shows, its
//! title and its print setting. Copied when a sheet is copied, and forgotten when a frame goes. Moved
//! out of `layouts.rs`; no change in behaviour.

use super::Detail;
use crate::Document;
use std::collections::BTreeMap;

impl Document {
    /// Gives each copied frame the view, title and print setting of the frame it was copied from.
    /// `copies` maps each old object id on the sheet to its copy. One view may sit on several sheets.
    pub(crate) fn copy_detail_links(&mut self, copies: &BTreeMap<u64, u64>) {
        for (&old, &new) in copies {
            if let Some(&view) = self.state.detail_views.get(&old) {
                self.state.detail_views.insert(new, view);
            }
            if let Some(title) = self.state.detail_titles.get(&old).cloned() {
                self.state.detail_titles.insert(new, title);
            }
            if self.state.frames_printed_off.contains(&old) {
                self.state.frames_printed_off.insert(new);
            }
        }
    }

    /// Forgets the links of frames that are going: their views no longer count as placed there.
    pub(crate) fn forget_detail_links(&mut self, frames: &[u64]) {
        for frame in frames {
            self.state.detail_views.remove(frame);
            self.state.detail_titles.remove(frame);
            self.state.frames_printed_off.remove(frame);
        }
    }

    /// Adds a detail the user makes on `layout`: as [`Self::add_detail`], with the defaults of a new detail, its
    /// title shown and its frame left off the print.
    pub fn add_new_detail(&mut self, layout: u64, detail: Detail) {
        let frame = detail.frame;
        self.add_detail(layout, detail);
        self.state
            .detail_titles
            .entry(frame)
            .or_insert(crate::detail_titles::DetailTitle {
                shown: true,
                number: None,
            });
        self.state.frames_printed_off.insert(frame);
    }
}

//! Make2D from a section view (the projection `Section`, with the section view chosen by
//! `SectionView`): the chosen objects drawn once per region of the section, each with its own
//! cut and the chosen clipping planes, and the lines in a joint between two regions left out. The
//! regions are the ones a sheet's section detail draws, so the two agree.

use super::{Inputs, Make2D, Projection};
use crate::{Kind, Request, Step};
use curva_document::Document;
use curva_document::clipping::PlaneCut;
use curva_kernel::hidden::{DrawnLine, Options, View, hidden_lines};

/// What a section drawing takes: the section view, its regions, the planes that cut the whole
/// drawing, and the options and hidden-line choice of the drawing.
pub(super) struct Parts {
    section: u64,
    regions: Vec<Vec<PlaneCut>>,
    cuts: Vec<PlaneCut>,
    options: Options,
    without_hidden: bool,
}

impl Make2D {
    /// The parts of a section drawing, or `None` when Make2D draws from something else, no section
    /// view is chosen, or its section has no region to draw.
    pub(super) fn section_parts(
        &self,
        doc: &Document,
        cuts: &[PlaneCut],
        options: Options,
    ) -> Option<Parts> {
        if self.projection != Projection::Section {
            return None;
        }
        let section = self.section_view?;
        let regions = doc.section_regions(section).ok()?;
        (!regions.is_empty()).then(|| Parts {
            section,
            regions,
            cuts: cuts.to_vec(),
            options,
            without_hidden: self.without_hidden,
        })
    }

    /// The view a section drawing is seen from, or `None` when no section view is chosen.
    pub(super) fn section_look(&self, doc: &Document) -> Option<View> {
        if self.projection != Projection::Section {
            return None;
        }
        doc.section_look(self.section_view?)
    }

    /// The name of the chosen section view, or "None".
    pub(super) fn section_name(&self, doc: &Document) -> String {
        self.section_view
            .and_then(|id| {
                doc.section_views()
                    .into_iter()
                    .find(|(view, _)| *view == id)
                    .map(|(_, name)| name)
            })
            .unwrap_or_else(|| "None".to_owned())
    }
}

/// The section view after `current` in turn: each section view by name, then none, then the first
/// again. Starts at the first when none is chosen.
pub(super) fn next_section_view(doc: &Document, current: Option<u64>) -> Option<u64> {
    let views: Vec<u64> = doc.section_views().into_iter().map(|(id, _)| id).collect();
    let next = match current {
        None => 0,
        Some(id) => views
            .iter()
            .position(|view| *view == id)
            .map_or(0, |i| i + 1),
    };
    views.get(next).copied()
}

/// The lines of the chosen objects seen from `view`, one region at a time, with the lines in a
/// joint between regions left out.
pub(super) fn lines(
    doc: &Document,
    gather: &dyn Fn(&[PlaneCut]) -> Result<Inputs, curva_kernel::KernelError>,
    parts: &Parts,
    view: &View,
) -> Result<Vec<DrawnLine>, curva_kernel::KernelError> {
    let mut lines = Vec::new();
    for region in &parts.regions {
        let cuts: Vec<PlaneCut> = parts.cuts.iter().chain(region).cloned().collect();
        let inputs = gather(&cuts)?;
        lines.extend(
            hidden_lines(&inputs.bodies, &inputs.curves, view, parts.options)?
                .into_iter()
                .filter(|line| line.visible || !parts.without_hidden),
        );
    }
    Ok(doc.section_joint_lines(parts.section, view, lines))
}

/// The section view a typed name or reference letter names: its name (`Section A`, or any name it
/// has been given), or its reference (`A`), ignoring case.
pub(super) fn section_named(doc: &Document, text: &str) -> Option<u64> {
    doc.section_views()
        .into_iter()
        .find(|(_, name)| {
            name.eq_ignore_ascii_case(text)
                || name
                    .strip_prefix("Section ")
                    .is_some_and(|reference| reference.eq_ignore_ascii_case(text))
        })
        .map(|(id, _)| id)
}

impl Make2D {
    /// The prompt for a section view: a name or letter typed, or Enter for the next one.
    pub(super) fn ask_section(&self) -> Step {
        Step::Ask(Request::new("prompt.make2d.section", Kind::Path))
    }
}

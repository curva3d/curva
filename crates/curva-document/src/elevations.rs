//! New elevation (spec `layouts-and-views-panels.md`, the views): a section line outside the model
//! on its south side, drawn from west to east so that its view looks north at the model, and the
//! view made from that line, an elevation named "Elevation A" (the next free letter) in the
//! Elevations folder. The line stays a section line.

use crate::Document;
use crate::viewpoints::Viewpoint;
use curva_kernel::Point;

/// The gap between the model and an elevation's section line, and the line's reach past the
/// model's ends: two metres, in millimetres (converted to the model's unit).
const GAP_MM: f64 = 2000.0;

impl Document {
    /// Makes an elevation of the whole visible model: a section line two metres south of it, and its
    /// elevation view. Returns the view's id, or None when there is nothing visible to show or no
    /// letter is free. One call is one step of the model's history only when the caller records it.
    pub fn add_elevation(&mut self) -> Option<u64> {
        let (low, high) = self.visible_extent()?;
        let gap = GAP_MM / self.state().unit.millimetres();
        let letter = self.free_elevation_letter()?;
        let y = low[1] - gap;
        let z = (low[2] + high[2]) / 2.0;
        let points: Vec<Point> = vec![[low[0] - gap, y, z], [high[0] + gap, y, z]];
        let depth = high[1] - low[1] + 2.0 * gap;
        let object = self.add_section_line(points, depth, &letter)?;
        let view = self.section_line(object)?.view?;
        let mut elevation = self.view_by_id(view)?.clone();
        elevation.name = format!("Elevation {letter}");
        elevation.kind = "Elevation".to_owned();
        self.put_view(elevation);
        self.set_viewpoint(view, Some(Viewpoint::Section(object)));
        Some(view)
    }

    /// The smallest and largest corners of every visible object, or None when there is none.
    fn visible_extent(&self) -> Option<(Point, Point)> {
        let mut extent: Option<(Point, Point)> = None;
        for (low, high) in self
            .state
            .objects
            .iter()
            .filter(|object| !object.hidden)
            .filter_map(|object| object.shape.bounds())
        {
            extent = Some(match extent {
                None => (low, high),
                Some((a, b)) => (
                    [a[0].min(low[0]), a[1].min(low[1]), a[2].min(low[2])],
                    [b[0].max(high[0]), b[1].max(high[1]), b[2].max(high[2])],
                ),
            });
        }
        extent
    }

    /// The first letter for which neither "Elevation X" nor its "Section X" line is taken.
    fn free_elevation_letter(&self) -> Option<String> {
        ('A'..='Z').map(|letter| letter.to_string()).find(|letter| {
            self.saved_view(&format!("Elevation {letter}")).is_none()
                && self.saved_view(&format!("Section {letter}")).is_none()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_kernel::Curve;

    /// A model of one line from (0, 0, 0) to (4000, 3000, 0).
    fn model() -> Document {
        let mut doc = Document::default();
        let curve = Curve::polyline(vec![[0.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]], false).unwrap();
        doc.add(curve);
        doc
    }

    #[test]
    fn a_new_elevation_is_an_elevation_outside_the_model_on_its_south_side() {
        let mut doc = model();
        let view = doc.add_elevation().unwrap();
        let saved = doc.view_by_id(view).unwrap();
        assert_eq!(saved.name, "Elevation A");
        assert_eq!(saved.kind, "Elevation");
        assert_eq!(saved.target[1], -GAP_MM, "the line is south of the model");
    }

    #[test]
    fn each_new_elevation_takes_the_next_letter() {
        let mut doc = model();
        doc.add_elevation().unwrap();
        let second = doc.add_elevation().unwrap();
        assert_eq!(doc.view_by_id(second).unwrap().name, "Elevation B");
    }

    #[test]
    fn an_empty_model_makes_no_elevation() {
        let mut doc = Document::default();
        assert!(doc.add_elevation().is_none());
        assert!(doc.saved_view("Elevation A").is_none());
    }

    #[test]
    fn the_gap_is_two_metres_in_a_metre_model() {
        let mut doc = model();
        doc.state.unit = crate::Unit::Metres;
        let view = doc.add_elevation().unwrap();
        let saved = doc.view_by_id(view).unwrap();
        assert!((saved.target[1] + 2.0).abs() < 1e-9, "{}", saved.target[1]);
    }
}

//! Rhino's views, construction planes, details and clipping planes as Curva's.

#[allow(clippy::wildcard_imports)]
use super::*;

/// The folder a file's named views go in (spec `layouts-and-views-panels.md` §3, #478).
const NAMED_FOLDER: &str = "Named views";

/// A file's view as a Curva saved view, its sizes multiplied by `scale`.
fn saved_view(v: &model::View, scale: f64) -> Option<SavedView> {
    let forward = unit3(v.direction)?;
    // Rhino keeps the up it was given, such as Z for a view looking down at an angle: squared
    // to the line of sight here.
    let up = unit3(sub(v.up, forward.map(|c| c * dot3(v.up, forward))))?;
    let eye = v.location.map(|c| c * scale);
    let target = v.target.map(|c| c * scale);
    // Curva's target lies on the line of sight.
    let along = dot3(sub(target, eye), forward);
    let along = if along > 1e-12 {
        along
    } else {
        0.5 * (v.frustum[4] + v.frustum[5]) * scale
    };
    let target: P3 = std::array::from_fn(|k| eye[k] + along * forward[k]);
    let distance = if v.parallel {
        // A flat view's zoom is its frustum's height.
        (v.frustum[3] - v.frustum[2]).abs() * 0.5 * scale / HALF_FIELD.tan()
    } else {
        along
    };
    if !(distance.is_finite() && distance > 0.0) {
        return None;
    }
    let pitch = (-forward[2]).clamp(-1.0, 1.0).asin();
    let yaw = (-forward[1]).atan2(-forward[0]);
    let looks = |axis: usize, sign: f64| v.parallel && forward[axis] * sign > 1.0 - 1e-9;
    let kind = if looks(2, -1.0) {
        "Top"
    } else if looks(1, 1.0) {
        "Front"
    } else if looks(0, -1.0) {
        "Right"
    } else {
        "Perspective"
    };
    // Yaw and pitch hold views with Z up; flat views along an axis keep their own directions, as
    // Curva's standard views do, and so does any view that is not upright.
    let right = unit3(cross3(forward, [0.0, 0.0, 1.0]));
    let z_up = kind == "Perspective"
        && right.is_some_and(|r| dot3(cross3(r, forward), up) > 1.0 - 1e-6)
        && pitch.abs() < 1.55;
    let axes = if z_up {
        None
    } else {
        let right = unit3(cross3(forward, up))?;
        Some([forward, right, cross3(right, forward)])
    };
    Some(SavedView {
        shadows: None,
        id: 0,
        look: None,
        display: None,
        name: v.name.clone(),
        kind: kind.to_owned(),
        target,
        yaw,
        pitch,
        distance,
        axes,
        parallel: v.parallel,
        lens: lens_of(v),
        style: None,
        hidden_layers: None,
        sun: None,
        locked: false,
        folder: Some(NAMED_FOLDER.to_owned()),
        scale: None,
    })
}

/// A file's named views and construction planes for a Curva model of `unit`; views Curva cannot
/// use (no name, a broken camera) are counted in the report.
fn views_and_planes(
    model: &Model,
    unit: Unit,
    report: &mut Report,
) -> (Vec<SavedView>, Vec<SavedCPlane>) {
    let scale = millimetres_per(model.unit).unwrap_or(1.0) / unit.millimetres();
    let mut views = Vec::new();
    for v in &model.views {
        match saved_view(v, scale).filter(|s| !s.name.trim().is_empty()) {
            Some(saved) => views.push(saved),
            None => Report::count(&mut report.skipped, "unusable named views"),
        }
    }
    let planes = model
        .cplanes
        .iter()
        .filter_map(|c| {
            let x = unit3(c.plane.x)?;
            let y = unit3(sub(c.plane.y, x.map(|v| v * dot3(c.plane.y, x))))?;
            Some(SavedCPlane {
                name: c.name.clone(),
                origin: c.plane.origin.map(|v| v * scale),
                x,
                y,
            })
        })
        .collect();
    (views, planes)
}

/// Adds a file's named views and planes to a document, keeping any it already has by that name.
pub(super) fn add_views_and_planes(model: &Model, doc: &mut Document, report: &mut Report) {
    let (views, planes) = views_and_planes(model, doc.state().unit, report);
    for v in views {
        if doc.saved_view(&v.name).is_none() {
            Report::count(&mut report.brought, "named views");
            doc.save_view(v);
        }
    }
    for p in planes {
        if doc.saved_cplane(&p.name).is_none() {
            Report::count(&mut report.brought, "named construction planes");
            doc.save_cplane(p);
        }
    }
}

/// A detail from a file: its outline as a curve on the sheet (in millimetres), and what it shows:
/// its standard view by the way it looks (else a perspective), the point it looks at, and its
/// scale (Rhino keeps page units per model unit; Curva, millimetres per millimetre).
pub(super) fn detail_in(
    d: &model::Detail,
    page_mm: f64,
    file_mm: f64,
    model_scale: f64,
) -> Result<(Curve, curva_document::layouts::Detail), String> {
    let outline = curve(&model::Curve::Nurbs(d.boundary.clone())).map_err(|e| e.0)?;
    let Shape::Curve(frame) = scaled(Shape::Curve(outline), page_mm)? else {
        return Err("a detail without an outline".to_owned());
    };
    let v = &d.view;
    // Any of the six flat views, within a degree (#478: Back and Left elevations, and ones a
    // hair off square, came in as perspectives).
    let projection = if v.parallel {
        curva_document::layouts::flat_view_looking(v.direction).unwrap_or("Perspective")
    } else {
        "Perspective"
    };
    // Kept as it looks, so an isometric is not turned into a perspective (#873), and a plan
    // turned on the sheet stays turned (#478: it came in square).
    let look = if projection == "Perspective" {
        curva_document::layouts::DetailLook::new(v.direction, v.up, lens_of(v))
    } else {
        turned(projection, v.up)
    };
    let apart = sub(v.target, v.location);
    // A perspective's target on its line of sight, as the view's middle is the frame's.
    let sight = look.filter(|_| projection == "Perspective");
    let target: P3 = match sight.map(|l| (l.direction, dot3(apart, l.direction))) {
        Some((way, along)) if along > 1e-12 => {
            std::array::from_fn(|k| (v.location[k] + way[k] * along) * model_scale)
        }
        _ => v.target.map(|c| c * model_scale),
    };
    // How high a perspective opens by the time it reaches its target.
    let gap = dot3(apart, apart).sqrt() * model_scale;
    let shown = lens_of(v).map_or(gap, |lens| gap * 24.0 / lens);
    Ok((
        frame,
        curva_document::layouts::Detail {
            frame: 0,
            projection: projection.to_owned(),
            target,
            distance: shown,
            // Rhino keeps page units per model unit (#478: it was taken the other way up, so a
            // 1:100 detail came in at 100:1).
            scale: (v.parallel && d.ratio > 0.0).then(|| d.ratio * page_mm / file_mm),
            display: model::display_mode_name(d.display).map_or_else(
                || {
                    if projection == "Perspective" {
                        "Shaded".to_owned()
                    } else {
                        "Wireframe".to_owned()
                    }
                },
                str::to_owned,
            ),
            locked: d.locked,
            hidden_layers: Vec::new(),
            look,
        },
    ))
}

/// How a flat standard view looks with `up` at the top of the sheet, when that is not its own
/// up: looking exactly along the standard view, turned about it. `None` when it is square.
fn turned(projection: &str, up: P3) -> Option<curva_document::layouts::DetailLook> {
    let (way, standard) = curva_document::layouts::flat_view_axes(projection)?;
    let look = curva_document::layouts::DetailLook::new(way, up, None)?;
    // Turned by more than a millionth of a radian.
    (dot3(look.up, standard) < 1.0 - 5e-13).then_some(look)
}

/// A perspective view's lens in millimetres, whose 24 mm of film span the view's height as in
/// Curva's views; `None` for a flat view or a frustum without a height.
fn lens_of(v: &model::View) -> Option<f64> {
    let height = (v.frustum[3] - v.frustum[2]).abs();
    let lens = 24.0 * v.frustum[4] / height;
    (!v.parallel && lens.is_finite() && lens > 0.0).then_some(lens)
}

/// A clipping plane's rectangle as a closed polyline whose corners run counter-clockwise about
/// its plane's normal, so that the side it keeps is the rectangle's own normal side, as Curva's
/// clipping planes take it unflipped.
pub(super) fn clipping_rectangle(c: &model::ClippingPlane) -> Result<Curve, KernelError> {
    let p = &c.plane;
    let at =
        |u: f64, v: f64| -> P3 { std::array::from_fn(|k| p.origin[k] + p.x[k] * u + p.y[k] * v) };
    let [[x0, x1], [y0, y1]] = c.extents;
    Curve::polyline(vec![at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)], true)
}

/// The model's views as the file was saved, as Curva's saved views named as Rhino's viewports
/// are (Top, Front, Right, Perspective and any others), for an opened file to show (#479).
pub(super) fn opened_views(model: &Model, unit: Unit) -> Vec<SavedView> {
    let scale = millimetres_per(model.unit).unwrap_or(1.0) / unit.millimetres();
    model
        .model_cameras
        .iter()
        .filter_map(|v| saved_view(v, scale))
        .collect()
}

#[cfg(test)]
mod lens_tests {
    use super::*;

    /// Measured in Rhino 8 (#1020): the Perspective of a file saved with a 35 mm lens, and of one
    /// with the standard 50 mm, as their frustums were written.
    fn perspective(frustum: [f64; 6], parallel: bool) -> model::View {
        model::View {
            name: "Perspective".to_owned(),
            location: [150.0, 40.0, 40.0],
            direction: [-45.0, 65.0, -35.0],
            up: [0.0, 0.0, 1.0],
            target: [105.0, 105.0, 5.0],
            parallel,
            frustum,
        }
    }

    #[test]
    fn a_views_lens_comes_in_with_it() {
        let wide = [
            -23.959_159,
            23.959_159,
            -13.041_936,
            13.041_936,
            38.038_98,
            50.648_67,
        ];
        let standard = [
            -16.771_411,
            16.771_411,
            -9.129_355,
            9.129_355,
            38.038_98,
            50.648_67,
        ];
        let lens = |frustum, parallel| {
            saved_view(&perspective(frustum, parallel), 1.0)
                .unwrap()
                .lens
        };
        assert!((lens(wide, false).unwrap() - 35.0).abs() < 1e-3);
        assert!((lens(standard, false).unwrap() - 50.0).abs() < 1e-3);
        assert_eq!(lens(standard, true), None, "a flat view has no lens");
    }
}

/// Links each detail to the view it showed when the file was saved by Curva: the detail's frame
/// names the view by id, and the view's name is kept with its id (spec `layouts-and-views-panels.md`
/// §2.3). The id is matched first; a view's id in the file and its id now differ after an import,
/// so the view is found through the name kept with the old id. A frame with no view, or one whose
/// view is not in the file, is left for `detail_views_in`.
pub(super) fn detail_links_in(model: &Model, doc: &mut Document) {
    let mut now = std::collections::BTreeMap::new();
    for (key, text) in &model.document_text {
        let Some(name) = key.strip_prefix(crate::styles::VIEW_ID_KEY) else {
            continue;
        };
        if let (Ok(old), Some(view)) = (text.parse::<u64>(), doc.saved_view(name)) {
            now.insert(old, view.id);
        }
    }
    let links: Vec<(u64, u64)> = doc
        .state()
        .objects
        .iter()
        .filter_map(|o| {
            let old = o
                .user_text
                .get(crate::styles::DETAIL_VIEW_KEY)?
                .parse::<u64>()
                .ok()?;
            Some((o.id, *now.get(&old)?))
        })
        .collect();
    for (frame, view) in links {
        doc.link_detail_to_view(frame, Some(view));
    }
}

/// Each detail a file brought in gets a view of its own, in the folder named after its sheet, and
/// is linked to it (spec `layouts-and-views-panels.md` §2.3 and §4): the detail keeps its camera,
/// scale, display and lock. A detail that already shows a view gets nothing more.
pub(super) fn detail_views_in(doc: &mut Document) {
    doc.views_for_unlinked_details(str::to_owned);
}

#[cfg(test)]
mod tests {
    use super::*;
    use curva_document::layouts::{Detail, paper_size};

    #[test]
    fn an_imported_detail_gets_a_view_in_its_sheets_folder_once() {
        let mut doc = Document::default();
        let sheet = doc.add_layout("Plan".to_owned(), paper_size("A3").unwrap(), true);
        doc.add_detail(
            sheet,
            Detail {
                frame: 9,
                projection: "Top".to_owned(),
                target: [1.0, 2.0, 0.0],
                distance: 30.0,
                scale: Some(0.02),
                display: "Shaded".to_owned(),
                locked: true,
                hidden_layers: Vec::new(),
                look: None,
            },
        );
        detail_views_in(&mut doc);
        let view = doc.detail_view(9).expect("a linked view");
        assert_eq!(view.folder.as_deref(), Some("Plan"));
        assert_eq!(view.scale, Some(0.02));
        assert!(view.locked);
        let count = doc.views().len();
        detail_views_in(&mut doc);
        assert_eq!(doc.views().len(), count);
    }
}

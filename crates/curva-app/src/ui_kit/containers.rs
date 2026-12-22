//! What holds the controls: the panel frame, dialogs and notes, scroll areas, and the glass
//! behind a see-through panel.

use super::{LINE, PAD, PANEL_RADIUS, colours};
use eframe::egui;

/// What the whole window stands on, behind the viewports: plain, edge to edge.
pub(crate) fn window_frame() -> egui::Frame {
    egui::Frame::NONE.fill(crate::theme::current().window)
}

/// The frame every panel is drawn in: rounded, edged and shadowed, glass or solid.
pub(crate) fn panel_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(crate::theme::current().glass)
        .stroke(egui::Stroke::new(LINE, colours::edge()))
        .corner_radius(PANEL_RADIUS)
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: colours::shadow(),
        })
        .inner_margin(PAD)
}

/// The panel frame, see-through (`glass`) or solid, its shadow deeper the further it is `lifted`
/// (0 to 1), as while it is dragged.
pub(crate) fn panel_frame_for(glass: bool, lifted: f32) -> egui::Frame {
    let mut frame = panel_frame();
    frame.shadow.offset[1] += (4.0 * lifted) as i8;
    frame.shadow.blur += (12.0 * lifted) as u8;
    frame.fill(if glass {
        crate::theme::current().glass
    } else {
        colours::panel()
    })
}

/// A panel frame with a firm edge all round, for a box being typed into (text edited in place).
pub(crate) fn lit_panel_frame() -> egui::Frame {
    panel_frame()
        .stroke(colours::strong_line(super::UNDERLINE))
        .shadow(egui::Shadow {
            offset: [0, 4],
            blur: 24,
            spread: 0,
            color: colours::shadow(),
        })
}

/// The blurred view behind a glass panel at `rect` with corners of `radius`, under the tint its frame paints.
pub(crate) fn glass_backdrop(ui: &egui::Ui, rect: egui::Rect, radius: u8) {
    ui.painter().add(egui::Shape::from(
        eframe::egui_wgpu::Callback::new_paint_callback(
            rect,
            curva_viewport::Glass {
                rect,
                radius: f32::from(radius),
                // A dark panel lets no more than a dim grey through, so a white page or a light
                // background behind it does not turn it pale (owner, 25 November 2026).
                ceiling: if crate::theme::current().dark {
                    0.3
                } else {
                    1.0
                },
            },
        ),
    ));
}

/// The light catching the top edge of a glass panel at `rect`, as on Apple's frosted glass: a
/// fine line inside the edge, brightest in the middle, fading towards the corners.
pub(crate) fn glass_edge_light(ui: &egui::Ui, rect: egui::Rect, radius: u8) {
    let radius = f32::from(radius);
    let (left, right, y) = (rect.min.x + radius, rect.max.x - radius, rect.min.y + 0.75);
    if right <= left {
        return;
    }
    let mut mesh = egui::Mesh::default();
    let steps = 16;
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let x = left + (right - left) * t;
        let strength = (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0);
        let colour = egui::Color32::from_white_alpha((120.0 * strength) as u8);
        mesh.colored_vertex(egui::pos2(x, y - 0.75), colour);
        mesh.colored_vertex(egui::pos2(x, y + 0.75), colour);
        if step > 0 {
            let i = (step * 2) as u32;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i, i + 1);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// A short note in a popup with a firm edge, with its `pivot` corner at `at`, that the
/// pointer passes through: "copied", and the like.
pub(crate) fn note(
    ctx: &egui::Context,
    id: &str,
    at: egui::Pos2,
    pivot: egui::Align2,
    text: String,
) {
    egui::Area::new(egui::Id::NULL.with(("note", id)))
        .order(egui::Order::Tooltip)
        .fixed_pos(at)
        .pivot(pivot)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .stroke(colours::strong_line(LINE))
                .show(ui, |ui| ui.label(text));
        });
}

/// A popup's frame, for a floating list of controls.
pub(crate) fn popup_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::popup(ui.style())
}

/// Which ways a panel's contents scroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scroll {
    Down,
    Both,
}

/// A panel's contents, scrolling `way` when they do not fit, filling the panel.
pub(crate) fn scroll<R>(ui: &mut egui::Ui, way: Scroll, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let area = match way {
        Scroll::Down => egui::ScrollArea::vertical(),
        Scroll::Both => egui::ScrollArea::both(),
    };
    area.auto_shrink([false, false]).show(ui, add).inner
}

/// A list at most `height` tall, scrolling down when it is longer.
pub(crate) fn scroll_list<R>(
    ui: &mut egui::Ui,
    height: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::ScrollArea::vertical()
        .max_height(height)
        .show(ui, add)
        .inner
}

/// The two parts of a panel drawn by [`over_foot`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PanelPart {
    /// What scrolls, in the height the foot leaves.
    List,
    /// What always shows at the panel's foot.
    Foot,
}

/// A panel's contents in two parts: a list that scrolls, kept at its end when `at_end`, over a foot
/// that is always whole, however low the panel is.
pub(crate) fn over_foot(
    ui: &mut egui::Ui,
    at_end: bool,
    mut add: impl FnMut(&mut egui::Ui, PanelPart),
) {
    let key = ui.scope_id().with("foot height");
    // As high as it was last drawn: it changes only with what it holds.
    let foot = ui.data(|data| data.get_temp::<f32>(key));
    let gap = ui.spacing().item_spacing.y;
    let height = ui.available_height() - foot.unwrap_or(2.0 * super::ROW) - gap;
    // A list kept at its end is not the one that was here before, scrolled to its top.
    egui::ScrollArea::vertical()
        .id_salt(at_end)
        .max_height(height.max(super::ROW))
        .stick_to_bottom(at_end)
        .auto_shrink([false, false])
        .show(ui, |ui| add(ui, PanelPart::List));
    let drawn = ui.scope(|ui| add(ui, PanelPart::Foot));
    let now = drawn.response.rect.height();
    if foot != Some(now) {
        ui.data_mut(|data| data.insert_temp(key, now));
        ui.ctx().request_repaint();
    }
}

/// Where a dragged panel would dock, outlined over everything.
pub(crate) fn dock_preview(ctx: &egui::Context, spot: egui::Rect) {
    let spot = super::glide_rect(ctx, egui::Id::NULL.with("dock preview"), spot);
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::NULL.with("dock preview"),
    ))
    .rect(
        spot,
        PANEL_RADIUS,
        colours::dock_fill(),
        colours::strong_line(super::MARK),
        egui::StrokeKind::Inside,
    );
}

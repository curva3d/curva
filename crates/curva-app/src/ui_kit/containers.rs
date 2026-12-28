//! What holds the controls: the panel frame, dialogs and notes, scroll areas, and the shadows
//! under all of them.

use super::{LINE, PAD, PANEL_RADIUS, colours};
use eframe::egui;

/// A soft shadow `down` below what casts it, spreading `around`, `strength` of black. These are
/// the numbers of the drawings; `soft_shadow.rs` fades them as the drawings do.
const fn shadow_of(down: i8, around: u8, strength: f32) -> (i8, u8, f32) {
    (down, around, strength)
}

/// Under a panel or bar; under one being dragged; under the command line; under a menu; under a
/// dialog; under what the pointer rests on is said in.
pub(super) const PANEL_SHADOW: (i8, u8, f32) = shadow_of(6, 22, 0.14);
pub(super) const LIFTED_SHADOW: (i8, u8, f32) = shadow_of(18, 44, 0.34);
pub(super) const COMMAND_SHADOW: (i8, u8, f32) = shadow_of(8, 24, 0.3);
pub(super) const MENU_SHADOW: (i8, u8, f32) = shadow_of(16, 40, 0.25);
pub(super) const DIALOG_SHADOW: (i8, u8, f32) = shadow_of(16, 44, 0.25);
pub(super) const TIP_SHADOW: (i8, u8, f32) = shadow_of(6, 18, 0.28);

fn shadow((down, blur, strength): (i8, u8, f32)) -> egui::Shadow {
    egui::Shadow {
        offset: [0, down],
        blur,
        spread: 0,
        color: colours::shadow(strength),
    }
}

/// Under a page shown before it is printed.
pub(super) const PAGE_SHADOW: (i8, u8, f32) = shadow_of(4, 18, 0.25);

/// The white ground of a page shown before it is printed, lying on its panel.
pub(crate) fn page_ground(painter: &egui::Painter, paper: egui::Rect) {
    let round = super::PAGE_RADIUS;
    painter.add(shadow(PAGE_SHADOW).as_shape(paper, round));
    painter.rect_filled(paper, round, egui::Color32::WHITE);
}

/// The shadow under menus and lists that open.
pub(crate) fn menu_shadow() -> egui::Shadow {
    shadow(MENU_SHADOW)
}

/// What the whole window stands on, behind the viewports: plain, edge to edge.
pub(crate) fn window_frame() -> egui::Frame {
    egui::Frame::NONE.fill(crate::theme::current().window)
}

/// The frame every panel is drawn in: rounded and lying on a soft shadow, with no edge. Only with
/// Increase contrast is there a line round it.
pub(crate) fn panel_frame() -> egui::Frame {
    let frame = egui::Frame::new()
        .fill(crate::theme::current().glass)
        .corner_radius(PANEL_RADIUS)
        .shadow(shadow(PANEL_SHADOW))
        .inner_margin(PAD);
    if crate::theme::current().contrast {
        frame.stroke(colours::strong_line(LINE))
    } else {
        frame
    }
}

/// The panel frame, see-through (`glass`) or solid, its shadow deeper the further it is `lifted`
/// (0 to 1), as while it is dragged.
pub(crate) fn panel_frame_for(glass: bool, lifted: f32) -> egui::Frame {
    let between = |from: f32, to: f32| from + (to - from) * lifted.clamp(0.0, 1.0);
    let ((down, blur, strength), (down_up, blur_up, strength_up)) = (PANEL_SHADOW, LIFTED_SHADOW);
    let frame = panel_frame().shadow(shadow((
        between(f32::from(down), f32::from(down_up)) as i8,
        between(f32::from(blur), f32::from(blur_up)) as u8,
        between(strength, strength_up),
    )));
    frame.fill(if glass {
        crate::theme::current().glass
    } else {
        colours::panel()
    })
}

/// The command line's own frame: always solid, with a firm fine edge, as it is what is typed in.
pub(crate) fn command_line_frame() -> egui::Frame {
    panel_frame()
        .fill(colours::panel())
        // Over its own ground, so that its shadow does not show through the line.
        .stroke(egui::Stroke::new(
            LINE,
            colours::panel().blend(colours::strong_line(LINE).color),
        ))
        .shadow(shadow(COMMAND_SHADOW))
}

/// A dialog's frame.
pub(crate) fn dialog_frame() -> egui::Frame {
    panel_frame()
        .fill(colours::panel())
        .shadow(shadow(DIALOG_SHADOW))
        .inner_margin(super::DIALOG_PAD)
}

/// The frame of a description under the pointer: the text's colour behind the panel's, so it is
/// never taken for part of the panel under it.
pub(crate) fn tip_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(colours::on())
        .corner_radius(super::TIP_RADIUS)
        .shadow(shadow(TIP_SHADOW))
        .inner_margin(egui::Margin {
            left: 10,
            right: 10,
            top: 6,
            bottom: 7,
        })
}

/// A panel frame with a firm edge all round, for a box being typed into (text edited in place).
pub(crate) fn lit_panel_frame() -> egui::Frame {
    command_line_frame().stroke(egui::Stroke::new(super::MARK, colours::text()))
}

/// The place kept for the ground of an island whose width is known only once what stands on it is
/// drawn; [`fill_island`] fills it.
pub(crate) fn kept_island(ui: &egui::Ui) -> egui::layers::ShapeIdx {
    ui.painter().add(egui::Shape::Noop)
}

/// Draws an island at `rect` in the place `under` kept for it.
pub(crate) fn fill_island(
    ui: &egui::Ui,
    under: egui::layers::ShapeIdx,
    rect: egui::Rect,
    glass: bool,
) {
    let frame = panel_frame_for(glass, 0.0)
        .corner_radius(super::COMMAND_BAR_RADIUS)
        .inner_margin(0);
    ui.painter().set(under, frame.paint(rect));
}

/// Room for what a panel of `size` holds, inside a margin of `pad`, with nothing painted.
pub(crate) fn panel_room(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    pad: f32,
    contents: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE.inner_margin(pad).show(ui, |ui| {
        ui.set_max_size(size - egui::Vec2::splat(2.0 * pad));
        contents(ui);
    });
}

/// A short note, looking as a description does, with its `pivot` corner at `at`, that the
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
            let text = egui::RichText::new(text)
                .font(super::small_font())
                .color(colours::on_text());
            tip_frame().show(ui, |ui| ui.label(text));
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
    let shown = area.auto_shrink([false, false]).show(ui, add);
    let more = shown.content_size.y - shown.inner_rect.height();
    ui.data_mut(|data| *data.get_temp_mut_or_default::<f32>(hidden_height()) += more);
    shown.inner
}

fn hidden_height() -> egui::Id {
    egui::Id::NULL.with("hidden height")
}

/// Shows `add` and says how much taller it would be with nothing scrolled out of sight; less than
/// nothing when it has room to spare.
pub(crate) fn with_hidden_height<R>(
    ui: &mut egui::Ui,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> (R, f32) {
    ui.data_mut(|data| data.insert_temp(hidden_height(), 0.0_f32));
    let shown = add(ui);
    let more = ui.data(|data| data.get_temp(hidden_height()));
    (shown, more.unwrap_or(0.0))
}

/// Text a little smaller, as a panel's rows have.
pub(crate) fn panel_text(ui: &mut egui::Ui) {
    for style in [egui::TextStyle::Body, egui::TextStyle::Button] {
        ui.style_mut()
            .text_styles
            .insert(style, super::small_font());
    }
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

/// A conversation or log at most `height` tall, scrolling down, kept at its newest line.
pub(crate) fn scroll_to_bottom<R>(
    ui: &mut egui::Ui,
    height: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    egui::ScrollArea::vertical()
        .max_height(height)
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, add)
        .inner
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
        egui::Stroke::new(super::MARK, colours::text()),
        egui::StrokeKind::Inside,
    );
}

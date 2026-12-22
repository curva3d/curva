//! Tries Curva's window without the system's title bar, before the real top row is built
//! (docs/specs/ui-frame.md, step 3). On Windows the window itself answers where its edges, its title
//! row and its maximise button are, so resizing, snapping and the snap choices stay the system's own.

use eframe::egui::{self, Align2, Color32, FontId, Rect, ViewportCommand, pos2, vec2};

/// The gap round the top row and the row's height, from the plan's measurements.
const GAP: f32 = 14.0;
const ROW: f32 = 44.0;
const BUTTON: f32 = 46.0;

const TRY: [&str; 12] = [
    "1. Drag the empty part of the top row: the window moves.",
    "2. Drag it to the left, right and top screen edges, and to a corner: it snaps.",
    "3. Rest the pointer on the maximise button: Windows 11 shows the snap choices. Pick one.",
    "4. Click maximise, then again: it fills the screen, then goes back.",
    "5. Maximised: the taskbar stays visible and nothing is cut off at the edges.",
    "6. Double-click the empty part of the row: maximise and back.",
    "7. Right-click the empty part of the row: the system's window menu opens.",
    "8. Resize from all four edges and all four corners, with the right pointers.",
    "9. Win+Left, Win+Right, Win+Up, Win+Down, Win+Z and Alt+Space work.",
    "10. Drag it to a screen with another scale, if there is one: the hit areas still fit.",
    "11. The window has its shadow and (Windows 11) round corners, with no black or white line at the top.",
    "12. Minimise, bring it back from the taskbar, close.",
];

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Curva window test")
            .with_decorations(false)
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Curva window test",
        options,
        Box::new(|cc| {
            #[cfg(windows)]
            system::attach(cc);
            #[cfg(not(windows))]
            let _ = cc;
            Ok(Box::new(Test))
        }),
    )
}

struct Test;

impl eframe::App for Test {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let window = ui.max_rect().expand(100.0).intersect(ctx.content_rect());
        let painter = ui.painter().with_clip_rect(window);
        let words = Color32::from_rgb(0xf4, 0xf4, 0xf6);
        painter.rect_filled(window, 0.0, Color32::from_rgb(0x55, 0x56, 0x60));

        let row = Rect::from_min_size(
            window.min + vec2(GAP, GAP),
            vec2(window.width() - 2.0 * GAP, ROW),
        );
        painter.rect_filled(row, 14.0, Color32::from_rgb(0x3a, 0x3b, 0x42));
        painter.text(
            pos2(row.left() + 18.0, row.center().y),
            Align2::LEFT_CENTER,
            "Curva window test",
            FontId::proportional(14.0),
            words,
        );

        // The three buttons, Windows' order: minimise, maximise, close.
        let button = |from_right: f32| {
            Rect::from_min_size(
                pos2(row.right() - 4.0 - BUTTON * from_right, row.top() + 4.0),
                vec2(BUTTON, ROW - 8.0),
            )
        };
        let (minimise, maximise, close) = (button(3.0), button(2.0), button(1.0));
        let maximised = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        for (name, rect) in [("min", minimise), ("max", maximise), ("close", close)] {
            let answer = ui.interact(rect, egui::Id::unique(name), egui::Sense::click());
            #[cfg_attr(not(windows), allow(unused_mut))]
            let mut hovered = answer.hovered();
            #[cfg(windows)]
            if name == "max" {
                hovered |= system::over_maximise();
            }
            if hovered {
                painter.rect_filled(rect, 10.0, Color32::from_white_alpha(24));
            }
            let line = egui::Stroke::new(1.2, words);
            let sign = Rect::from_center_size(rect.center(), vec2(10.0, 10.0));
            match name {
                "min" => {
                    painter.hline(sign.x_range(), sign.center().y, line);
                }
                "max" => {
                    painter.rect_stroke(sign, 2.0, line, egui::StrokeKind::Middle);
                }
                _ => {
                    painter.line_segment([sign.left_top(), sign.right_bottom()], line);
                    painter.line_segment([sign.right_top(), sign.left_bottom()], line);
                }
            }
            if answer.clicked() {
                ctx.send_viewport_cmd(match name {
                    "min" => ViewportCommand::Minimized(true),
                    "max" => ViewportCommand::Maximized(!maximised),
                    _ => ViewportCommand::Close,
                });
            }
        }

        // Elsewhere than Windows the pointer moves the window through egui.
        #[cfg(not(windows))]
        {
            let free = Rect::from_min_max(row.min, pos2(minimise.left(), row.bottom()));
            let answer = ui.interact(free, egui::Id::unique("row"), egui::Sense::click_and_drag());
            if answer.double_clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximised));
            } else if answer.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
        }

        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut said = format!(
            "maximised: {maximised}   scale: {}   size: {:.0} x {:.0}",
            ctx.pixels_per_point(),
            window.width(),
            window.height()
        );
        #[cfg(windows)]
        {
            let scale = ctx.pixels_per_point();
            system::place(row, minimise.left(), maximise, scale);
            said.push_str(&system::report());
        }

        let left = window.left() + 2.0 * GAP;
        let mut top = row.bottom() + 24.0;
        for line in TRY.iter().copied().chain(["", said.as_str()]) {
            let galley = painter.layout(
                line.to_owned(),
                FontId::proportional(15.0),
                words,
                window.width() - 4.0 * GAP,
            );
            let height = galley.size().y.max(15.0);
            painter.galley(pos2(left, top), galley, words);
            top += height + 9.0;
        }
        // The last lines tell what the window is doing now.
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
}

/// What the window tells Windows about itself.
#[cfg(windows)]
mod system {
    use eframe::egui::{self, Rect};
    use eframe::wgpu::rwh::{HasWindowHandle, RawWindowHandle};
    use std::sync::{Mutex, OnceLock};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient,
    };
    use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// How far in from the window's edge the pointer resizes it, in points.
    const EDGE: f32 = 6.0;

    /// The parts of the window that Windows asks about, in its own pixels.
    #[derive(Clone, Copy, Default)]
    struct Places {
        edge: i32,
        row: [i32; 4],
        maximise: [i32; 4],
        over_maximise: bool,
        pressed: bool,
        last: u32,
    }

    static PLACES: Mutex<Option<Places>> = Mutex::new(None);
    static CONTEXT: OnceLock<egui::Context> = OnceLock::new();
    static WINDOW: OnceLock<isize> = OnceLock::new();

    fn change<T>(what: impl FnOnce(&mut Places) -> T) -> T {
        let mut places = PLACES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        what(places.get_or_insert_with(Places::default))
    }

    fn pixels(rect: Rect, scale: f32) -> [i32; 4] {
        [rect.left(), rect.top(), rect.right(), rect.bottom()]
            .map(|side| (side * scale).round() as i32)
    }

    fn holds([left, top, right, bottom]: [i32; 4], at: POINT) -> bool {
        (left..right).contains(&at.x) && (top..bottom).contains(&at.y)
    }

    pub fn attach(cc: &eframe::CreationContext<'_>) {
        let Ok(handle) = cc.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return;
        };
        let _ = CONTEXT.set(cc.egui_ctx.clone());
        let _ = WINDOW.set(handle.hwnd.get());
        // SAFETY: the handle is this program's own window, and this is the thread that made it.
        let set = unsafe { SetWindowSubclass(handle.hwnd.get() as HWND, Some(answer), 1, 0) };
        assert!(set != 0, "Windows refused the window's own answers");
    }

    /// Tells where the row and the maximise button are now. The row moves the window up to `until`.
    pub fn place(row: Rect, until: f32, maximise: Rect, scale: f32) {
        // From the window's very top, so a drag that starts above the row works too.
        let row = Rect::from_min_max(egui::pos2(row.left(), 0.0), egui::pos2(until, row.bottom()));
        change(|places| {
            places.edge = (EDGE * scale).round() as i32;
            places.row = pixels(row, scale);
            places.maximise = pixels(maximise, scale);
        });
    }

    pub fn over_maximise() -> bool {
        change(|places| places.over_maximise)
    }

    pub fn report() -> String {
        let Some(window) = WINDOW.get() else {
            return "   not attached".to_owned();
        };
        let window = *window as HWND;
        let mut place = RECT::default();
        let mut screen = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: the window is this program's own, and both structures are ours and sized.
        unsafe {
            GetWindowRect(window, &mut place);
            GetMonitorInfoW(
                MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                &mut screen,
            );
        }
        let work = screen.rcWork;
        let part = match change(|places| places.last) {
            HTCLIENT => "inside",
            HTCAPTION => "row",
            HTMAXBUTTON => "maximise",
            HTLEFT | HTRIGHT | HTTOP | HTBOTTOM => "edge",
            HTTOPLEFT | HTTOPRIGHT | HTBOTTOMLEFT | HTBOTTOMRIGHT => "corner",
            _ => "other",
        };
        format!(
            "\npointer on: {part}\nwindow: {} {} {} {}\nscreen without the taskbar: {} {} {} {}",
            place.left,
            place.top,
            place.right,
            place.bottom,
            work.left,
            work.top,
            work.right,
            work.bottom
        )
    }

    /// Which part of the window a point is on.
    fn part(window: HWND, at: POINT) -> u32 {
        let mut size = RECT::default();
        // SAFETY: the window is this program's own, and the rectangle is ours.
        let maximised = unsafe {
            GetClientRect(window, &mut size);
            IsZoomed(window) != 0
        };
        change(|places| {
            let (left, right) = (at.x < places.edge, at.x >= size.right - places.edge);
            let (top, bottom) = (at.y < places.edge, at.y >= size.bottom - places.edge);
            let found = match (left, right, top, bottom) {
                _ if holds(places.maximise, at) => HTMAXBUTTON,
                // A maximised window has no edges to pull.
                _ if maximised => {
                    if holds(places.row, at) {
                        HTCAPTION
                    } else {
                        HTCLIENT
                    }
                }
                (true, _, true, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, true, _, true) => HTBOTTOMRIGHT,
                (true, ..) => HTLEFT,
                (_, true, ..) => HTRIGHT,
                (_, _, true, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                _ if holds(places.row, at) => HTCAPTION,
                _ => HTCLIENT,
            };
            places.last = found;
            found
        })
    }

    fn hover(over: bool) {
        let changed = change(|places| {
            if !over {
                places.pressed = false;
            }
            std::mem::replace(&mut places.over_maximise, over) != over
        });
        if changed && let Some(context) = CONTEXT.get() {
            context.request_repaint();
        }
    }

    /// Answers the messages about the row, the edges and the maximise button; the rest go on as before.
    unsafe extern "system" fn answer(
        window: HWND,
        message: u32,
        wide: WPARAM,
        long: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        let on_maximise = wide == HTMAXBUTTON as usize;
        match message {
            WM_NCHITTEST => {
                let mut at = POINT {
                    x: i32::from(long as u16 as i16),
                    y: i32::from((long >> 16) as u16 as i16),
                };
                // SAFETY: the window is this program's own, and the point is ours.
                unsafe { ScreenToClient(window, &mut at) };
                return part(window, at) as LRESULT;
            }
            WM_NCMOUSEMOVE => {
                hover(on_maximise);
                if on_maximise {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: window,
                        dwHoverTime: 0,
                    };
                    // SAFETY: the structure is ours and sized.
                    unsafe { TrackMouseEvent(&mut track) };
                }
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE | WM_MOUSEMOVE => hover(false),
            // Windows would draw its own old button here, so the press is kept and acted on.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_maximise => {
                change(|places| places.pressed = true);
                return 0;
            }
            WM_NCLBUTTONUP if on_maximise => {
                if change(|places| std::mem::take(&mut places.pressed)) {
                    // SAFETY: the window is this program's own.
                    unsafe {
                        let show = if IsZoomed(window) != 0 {
                            SW_RESTORE
                        } else {
                            SW_MAXIMIZE
                        };
                        ShowWindow(window, show);
                    }
                }
                return 0;
            }
            // The system's window menu, which a window without a title bar must open itself.
            WM_NCRBUTTONUP if wide == HTCAPTION as usize => {
                // SAFETY: the window is this program's own; the menu belongs to it.
                unsafe {
                    let menu = GetSystemMenu(window, 0);
                    let (x, y) = (
                        i32::from(long as u16 as i16),
                        i32::from((long >> 16) as u16 as i16),
                    );
                    let chosen =
                        TrackPopupMenu(menu, TPM_RETURNCMD, x, y, 0, window, std::ptr::null());
                    if chosen != 0 {
                        PostMessageW(window, WM_SYSCOMMAND, chosen as usize, 0);
                    }
                }
                return 0;
            }
            _ => {}
        }
        // SAFETY: the same arguments go on to the window's earlier answers.
        unsafe { DefSubclassProc(window, message, wide, long) }
    }
}

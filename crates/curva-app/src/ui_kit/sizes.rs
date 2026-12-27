//! Every size of the interface, each written once and here only: gaps, heights, widths, corners,
//! text and how near the pointer must be. All are in points, at 100% interface size. To change how
//! big something is, change it here; a test (`sizes_and_times_are_written_once`) fails the build
//! if a size is written anywhere else. How long things take is in `motion.rs`, colours are in
//! `theme.rs`.

use eframe::egui;

// Controls and rows.

/// Room inside every panel, on all four sides.
pub(crate) const PAD: f32 = 8.0;
/// The height of a row: buttons, fields and chips.
pub(crate) const ROW: f32 = 26.0;
/// A filled row of the Properties panel.
pub(crate) const FIELD: f32 = 30.0;
/// The most of such a row its name may take.
pub(crate) const FIELD_NAME: f32 = 0.55;
/// A colour in such a row.
pub(crate) const ROW_COLOUR: egui::Vec2 = egui::vec2(32.0, 16.0);
/// Between one row and the next.
pub(crate) const ROW_GAP: f32 = 4.0;
/// Between things side by side in a row.
pub(crate) const ITEM_GAP: f32 = 8.0;
/// Between chips side by side, closer than other things so a set of them reads as one.
pub(crate) const CHIP_GAP: f32 = 4.0;
/// Between tight things in a row: toolbar buttons, a tree's arrow and its name.
pub(crate) const TIGHT_GAP: f32 = 2.0;
/// Room either side of a chip's or button's name.
pub(crate) const CONTROL_PAD: f32 = 8.0;
/// The height of a panel's title row.
pub(crate) const TITLE_ROW: f32 = ROW;
/// The size of a small square icon button, as in a panel's toolbar.
pub(crate) const TOOL_BUTTON: f32 = 22.0;
/// The narrowest a command's button on the bar is, and how wide it is without its name.
pub(crate) const BAR_BUTTON: f32 = 34.0;
/// How tall a command's button on the bar is: its icon and its name.
pub(crate) const BAR_BUTTON_HEIGHT: f32 = 40.0;
/// The size of a command's icon on the bar.
pub(crate) const COMMAND_ICON: f32 = 20.0;
/// The size of a command's icon in the sheet of all of them.
pub(crate) const SHEET_ICON: f32 = 18.0;
/// How wide a column of the sheet is, at least.
pub(crate) const SHEET_COLUMN: f32 = 236.0;
/// The widest the sheet is.
pub(crate) const SHEET_WIDEST: f32 = 794.0;
/// The tallest the sheet is before it scrolls, so that the command line stays in view.
pub(crate) const SHEET_TALLEST: f32 = 620.0;
/// How wide the sheet's search is.
pub(crate) const SHEET_FIELD: f32 = 240.0;
/// The room between groups in a row: a thin line with the gaps either side, or the gap alone.
pub(crate) const DIVIDER_ROOM: f32 = 13.0;
/// The width of a line: edges, outlines.
pub(crate) const LINE: f32 = 1.0;
/// The width of drawn marks: chevrons, crosses, glows.
pub(crate) const MARK: f32 = 1.5;
/// How much of a dragged command shows where letting go would not put it on the bar.
pub(crate) const FAINT: f32 = 0.5;
/// The width of the underline under the chosen tab.
pub(crate) const UNDERLINE: f32 = 2.0;
/// The least height of a row in a group of settings, and room at both its ends.
pub(crate) const SETTING_ROW: f32 = 32.0;
pub(crate) const SETTING_PAD: f32 = 12.0;
/// The field of a project's detail, such as its name.
pub(crate) const PROJECT_FIELD: f32 = 240.0;
/// How wide the names of the pages are down the left of Settings, and the narrowest panel that has
/// them there rather than above.
pub(crate) const SIDE_NAMES: f32 = 150.0;
pub(crate) const SIDE_NAMES_LEAST: f32 = 480.0;
/// Room inside a dialog, on all four sides.
pub(crate) const DIALOG_PAD: i8 = 16;
/// A switch, and the knob that slides across it (also how big a tick's box is).
pub(crate) const SWITCH: egui::Vec2 = egui::vec2(36.0, 20.0);
pub(crate) const SWITCH_KNOB: f32 = 14.0;
/// How wide a form's labels are, so the controls line up.
pub(crate) const LABEL_WIDTH: f32 = 120.0;
/// Room either side of a name inside its part of a pill, and above and below it.
pub(crate) const PILL_PAD: egui::Vec2 = egui::vec2(12.0, 4.0);
/// The narrowest a dialog is.
pub(crate) const DIALOG_NARROWEST: f32 = 320.0;
/// The widest a dialog is.
pub(crate) const DIALOG_WIDEST: f32 = 440.0;
/// The most a list in a dialog takes, about ten rows, before it scrolls.
pub(crate) const DIALOG_LIST: f32 = 320.0;
/// Rows the list of names shows before it scrolls.
pub(crate) const MOST_SUGGESTIONS: f32 = 10.0;

// Corners. One rule (owner, 22 December 2026: "lets make sure our rounded corners are neat"): an
// inner corner's radius is the outer one's less the gap between them, so the two run side by side.

/// The radius of a corner `gap` inside one of `outer`.
pub(crate) const fn inside(outer: u8, gap: f32) -> u8 {
    outer.saturating_sub(gap as u8)
}

/// The radius that makes something `height` tall round at its ends, as chips and pills are.
pub(crate) const fn round_ends(height: f32) -> u8 {
    (height / 2.0) as u8
}

/// The corners of panels.
pub(crate) const PANEL_RADIUS: u8 = 18;
/// The corners of buttons, fields and rows, [`PAD`] inside a panel.
pub(crate) const CONTROL_RADIUS: u8 = inside(PANEL_RADIUS, PAD);
/// The corners of chips, round at their ends.
pub(crate) const CHIP_RADIUS: u8 = round_ends(ROW);
/// Between a segmented control's edge and its parts.
pub(crate) const SEGMENT_INSET: f32 = 2.0;
/// The corners of a segmented control's parts.
pub(crate) const SEGMENT_RADIUS: u8 = inside(CONTROL_RADIUS, SEGMENT_INSET);
/// The corners of menus and lists that open.
pub(crate) const MENU_RADIUS: u8 = 16;
/// Room inside a menu, on all four sides, so that its rows' corners run beside its own.
pub(crate) const MENU_PAD: i8 = 6;

// Text.

/// Panel titles, the same on every panel.
pub(crate) const TITLE_FONT: f32 = 13.0;
/// Body text, buttons and fields: 13, as macOS uses (Apple's guidelines; owner, 23 November 2026).
pub(crate) const BODY_FONT: f32 = 13.0;
/// Smaller text: group names, file names.
pub(crate) const SMALL_FONT: f32 = 12.0;
/// The smallest text: captions, table headers, the version.
pub(crate) const CAPTION_FONT: f32 = 11.0;
/// Headings, on the About page only.
pub(crate) const HEADING_FONT: f32 = 18.0;
/// The command history, so typed values line up.
pub(crate) const MONO_FONT: f32 = 13.0;

// Where panels go, and how big they start.

/// Space between a panel and the window's edge, and between panels: the grid's step.
pub(crate) const GAP: f32 = 14.0;
/// Between a floating panel and another that opens beside it, so as not to cover it.
pub(crate) const FLOATING_GAP: f32 = 12.0;
/// How near a floating panel's edge must be to another edge to line up with it.
pub(crate) const ALIGN_REACH: f32 = 12.0;
/// The command bar's height at first: a row of buttons with their groups' names under them.
pub(crate) const COMMAND_TABS_HEIGHT: f32 = 72.0;
/// The bars along the bottom: one row of controls with a panel's room round them.
pub(crate) const BAR_HEIGHT: f32 = ROW + 2.0 * PAD;
/// One past line above the command line's row.
pub(crate) const PAST_LINE: f32 = 17.0;
/// Between the past lines and the row being typed in.
pub(crate) const PAST_GAP: f32 = 9.0;
/// How many past lines the command line shows at first.
pub(crate) const PAST_LINES: usize = 3;
/// The command line's height at first, with its past lines above the row.
pub(crate) const COMMAND_HEIGHT: f32 = BAR_HEIGHT + PAST_GAP + PAST_LINES as f32 * PAST_LINE;
/// How far along a past line what was made stands, after the command's name.
pub(crate) const PAST_TEXT_AT: f32 = 116.0;
/// A command's option as a button, and one row of them with the gap under it.
pub(crate) const OPTION_HEIGHT: f32 = 22.0;
pub(crate) const OPTION_ROW: f32 = OPTION_HEIGHT + CHIP_GAP;
/// How wide the command line is in the standard arrangement, and the least it goes down to
/// beside the bars at its ends.
pub(crate) const COMMAND_WIDTH: f32 = 560.0;
pub(crate) const COMMAND_LEAST: f32 = 360.0;
/// Narrower than this between the two, it takes a row of its own over them.
pub(crate) const COMMAND_SQUEEZED: f32 = 260.0;
/// The least room for typing before a command's options go on a row of their own.
pub(crate) const TYPING_ROOM: f32 = 90.0;
/// The bar at the bottom left, with the level, the pointer's place and the layer, and how narrow
/// it goes, with the pointer's place and the layer's colour alone.
pub(crate) const STATUS_WIDTH: f32 = 430.0;
pub(crate) const STATUS_LEAST: f32 = 304.0;
/// Words in a bar start this much further in than its controls, clear of its round ends.
pub(crate) const BAR_INSET: f32 = 8.0;
/// How wide one of the pointer's coordinates is, whatever its number, so nothing beside it moves.
pub(crate) const COORDINATE_WIDTH: f32 = 72.0;
/// The bar of drawing aids until it has been measured.
pub(crate) const AIDS_WIDTH: f32 = 370.0;
/// The room of the chevron after a name that opens a list.
pub(crate) const CHEVRON_ROOM: f32 = 20.0;
/// The radius of the dot in a layer's colour before its name, and the room it takes.
pub(crate) const LAYER_DOT: f32 = 4.5;
pub(crate) const LAYER_DOT_ROOM: f32 = 2.0 * LAYER_DOT + CONTROL_PAD;
/// The bar at the bottom right until it has been measured.
pub(crate) const CORNER_WIDTH: f32 = 250.0;
/// The view's buttons over that bar: how tall and wide theirs is, and the gap under it.
pub(crate) const NAVIGATION_HEIGHT: f32 = ROW + 2.0 * NAVIGATION_PAD;
pub(crate) const NAVIGATION_WIDTH: f32 = 4.0 * VIEW_BUTTON + 2.0 * NAVIGATION_PAD;
pub(crate) const NAVIGATION_PAD: f32 = 6.0;
pub(crate) const VIEW_BUTTON: f32 = 40.0;
pub(crate) const CORNER_GAP: f32 = 8.0;
/// The row of the open views' tabs over the command line: how tall it is, the room inside it and
/// the gap under it.
pub(crate) const VIEW_TABS_HEIGHT: f32 = ROW + 2.0 * VIEW_TABS_PAD;
pub(crate) const VIEW_TABS_PAD: f32 = 3.0;
pub(crate) const VIEW_TABS_GAP: f32 = 10.0;
/// The most of a view's name its tab shows, and the room the cross on the one in use takes.
pub(crate) const VIEW_TAB_NAME: f32 = 160.0;
pub(crate) const VIEW_TAB_CLOSE: f32 = 20.0;
/// A window narrower than this leaves out what can be said on hover, and folds its right side.
pub(crate) const NARROW_WINDOW: f32 = 1240.0;
/// The least the window can be made.
pub(crate) const LEAST_WINDOW: egui::Vec2 = egui::vec2(1040.0, 640.0);
/// How wide the list of object snaps is.
pub(crate) const SNAPS_WIDTH: f32 = 280.0;
/// The narrowest the Display panel opens at: its two halves, the display mode and the view,
/// each wide enough for the longest name, "View: Perspective" and its arrow (#470, #471).
pub(crate) const DISPLAY_WIDTH: f32 = 290.0;
pub(crate) const DISPLAY_HEIGHT: f32 = 64.0;
/// The width of the Layers and Properties column in the standard layout, which the agent panel
/// below it shares so their edges line up (spec `feedback-0.4.2.md` §5). Wider than the 325 it
/// was, which left long layer names hard to read (#488).
pub(crate) const SIDE_WIDTH: f32 = 400.0;
/// How wide the Layouts panel stands at the left in the Documentation workspace.
pub(crate) const LAYOUTS_WIDTH: f32 = 360.0;
/// How wide the Style panel opens.
pub(crate) const STYLES_WIDTH: f32 = 440.0;
/// The side column's width in layouts saved before #488, which is taken as never resized.
pub(crate) const OLD_SIDE_WIDTH: f32 = 325.0;
/// The command panel's height and width in layouts saved up to 0.2.0, also taken as never resized.
pub(crate) const OLD_COMMAND_HEIGHT: f32 = 128.0;
pub(crate) const OLD_COMMAND_WIDTH: f32 = 720.0;
/// Where the Display panel stood in layouts saved up to 0.2.0, taken as never moved.
pub(crate) const OLD_DISPLAY_CORNER: egui::Vec2 = egui::vec2(24.0, 140.0);
/// Where the Display panel opens: under the command bar, on the left.
pub(crate) const DISPLAY_CORNER: egui::Vec2 = egui::vec2(GAP, GAP + COMMAND_TABS_HEIGHT + GAP);
/// The size a panel brought back without a standard place opens at, as Settings does.
pub(crate) const FLOATING_STANDARD: egui::Vec2 = egui::vec2(560.0, 460.0);
/// The sizes Settings and Print open at: names or sheets at the left, the page beside them.
pub(crate) const SETTINGS_SIZE: egui::Vec2 = egui::vec2(720.0, 560.0);
pub(crate) const PRINT_SIZE: egui::Vec2 = egui::vec2(720.0, 420.0);
/// How wide the column of sheets is in Print, and the narrowest panel that has it at the left.
pub(crate) const PRINT_SIDE: f32 = 290.0;
pub(crate) const PRINT_SIDE_LEAST: f32 = 600.0;
/// How wide the card on an empty model is, and how far above the middle of the free room it stands, as
/// a part of its height.
pub(crate) const START_CARD: f32 = 440.0;
pub(crate) const START_CARD_ABOVE: f32 = 0.05;
/// The smallest a panel can be made.
pub(crate) const MIN_PANEL: egui::Vec2 = egui::vec2(160.0, 60.0);
/// How near a window edge a dragged panel's pointer must be to dock there.
pub(crate) const DOCK_REACH: f32 = 56.0;
/// How much of a hidden panel stays in view, so it can be found again: its edge tab.
pub(crate) const STRIP: f32 = 22.0;
/// How much of a hidden panel shows while the pointer is over its tab.
pub(crate) const PEEK: f32 = 48.0;
/// The length of a hidden panel's edge tab along its edge, at most.
pub(crate) const TAB_LENGTH: f32 = 140.0;
/// The strip of icons a folded side leaves: how wide it is and how big its round buttons are.
pub(crate) const SIDE_STRIP: f32 = 44.0;
pub(crate) const ROUND_BUTTON: f32 = 32.0;
/// The corners of the command bar's islands, as round as a side's icons.
pub(crate) const ISLAND_RADIUS: u8 = round_ends(SIDE_STRIP);
/// Between what the command bar's two islands hold: their margins, and a gap to see through.
pub(crate) const ISLANDS_APART: f32 = 2.0 * PAD + 14.0;
/// The least room between the side panels for the command bar to stand there.
pub(crate) const LEAST_BAR: f32 = 560.0;
/// Room kept at each end of a title row for the hide and close buttons, so the tabs stay centred
/// and never run under them.
pub(crate) const TITLE_BUTTONS_ROOM: f32 = 48.0;
/// How wide the hide and close buttons of a title row are.
pub(crate) const TITLE_BUTTON: f32 = 16.0;
/// How near a panel's edge the pointer turns into a resize arrow.
pub(crate) const RESIZE_REACH: f32 = 6.0;
/// Room left around a panel for its shadow, beyond which nothing it holds is drawn.
pub(crate) const SHADOW_ROOM: f32 = 20.0;
/// The height of the top bar.
pub(crate) const TOP_BAR_HEIGHT: f32 = ROW + 2.0 * PAD;
/// The top bar's corners, round at its ends; what is [`PAD`] inside it is round too.
pub(crate) const BAR_RADIUS: u8 = round_ends(TOP_BAR_HEIGHT);
/// The size of Curva's mark in the top bar.
pub(crate) const BRAND_MARK: f32 = 25.0;
/// And on the About page.
pub(crate) const ABOUT_MARK: f32 = 64.0;
/// The size of an icon in the top bar's buttons.
pub(crate) const BAR_ICON: f32 = 15.0;
/// Between a button's icon and its words.
pub(crate) const BAR_ICON_GAP: f32 = 6.0;
/// The room the arrow takes in a button that opens a menu.
pub(crate) const OPENS_ROOM: f32 = 16.0;
/// Between the menus and the tabs.
pub(crate) const BAR_PART_GAP: f32 = 18.0;
/// Between the file's name and what is either side of it, at least.
pub(crate) const FILE_GAP: f32 = 12.0;
/// How far the file's two lines reach above and below the row's buttons.
pub(crate) const BAR_GAP: f32 = 4.0;
/// The widest the folder under the file's name is before it is shortened.
pub(crate) const FOLDER_WIDEST: f32 = 200.0;
/// The size (radius) of the dot before the name of a file with changes not saved, and of the
/// dot on the assistant's icon.
pub(crate) const UNSAVED_DOT: f32 = 2.5;
/// The room for that dot, kept on both sides so that the name stays centred.
pub(crate) const UNSAVED_ROOM: f32 = 12.0;
/// Between the bottom of a button in the top bar and what it opens: clear of the bar.
pub(crate) const MENU_GAP: f32 = PAD + 6.0;
/// How wide a menu's rows are, at least.
pub(crate) const MENU_WIDTH: f32 = 220.0;
/// How wide Search is as a field.
pub(crate) const SEARCH_FIELD: f32 = 200.0;
/// How wide the list under Search is.
pub(crate) const SEARCH_WIDTH: f32 = 280.0;
/// How far from the pointer a menu or a box opens, so that it is not under it.
pub(crate) const BESIDE_POINTER: egui::Vec2 = egui::vec2(12.0, 12.0);

// How wide the boxes that are typed in are.

/// A value beside the pointer, as the gumball's.
pub(crate) const VALUE_BOX: f32 = 90.0;
/// A font's name.
pub(crate) const FONT_BOX: f32 = 110.0;
/// A name in a list, as a block's or a level's.
pub(crate) const NAME_BOX: f32 = 120.0;
/// A longer name or a value in Properties.
pub(crate) const LONG_BOX: f32 = 140.0;
/// Text edited in place in the model.
pub(crate) const TEXT_BOX: f32 = 260.0;

// Inside single panels.

/// The Layers table's columns, in points, in the order of `layout::Column`: Name, Detail, On, Lock,
/// Colour, Linetype, Print colour, Print width, Section style and New detail on.
pub(crate) const LAYER_COLUMN_WIDTH: [f32; 10] =
    [150.0, 44.0, 28.0, 30.0, 44.0, 88.0, 74.0, 72.0, 92.0, 80.0];
/// The least each can be made.
pub(crate) const LAYER_COLUMN_LEAST: [f32; 10] =
    [80.0, 36.0, 26.0, 26.0, 28.0, 56.0, 46.0, 52.0, 60.0, 30.0];
/// The most of the table its names take while the other columns scroll.
pub(crate) const LAYER_NAME_SHARE: f32 = 0.6;
/// The bar that scrolls columns sideways.
pub(crate) const SIDE_SCROLL: f32 = 8.0;
/// The shade where a table's columns go on past its side.
pub(crate) const SIDE_SHADE: f32 = 18.0;
/// The corners of a small colour.
pub(crate) const SWATCH_RADIUS: u8 = 5;
/// The sample line beside a linetype's or print width's name.
pub(crate) const LINE_SAMPLE: f32 = 44.0;
/// How far each level of sublayers is indented in the Layers panel.
pub(crate) const LAYER_INDENT: f32 = 10.0;
/// The width of a layer's expand triangle.
pub(crate) const LAYER_ARROW: f32 = 12.0;
/// The width of a folder's triangle in the Layouts panel.
pub(crate) const SHEET_ARROW: f32 = 14.0;
/// The width of a layout's drag grip.
pub(crate) const SHEET_GRIP: f32 = 12.0;
/// The width of the box a layout's number is typed in.
pub(crate) const SHEET_NUMBER_WIDTH: f32 = 52.0;
/// The size of a view in the unfolded box.
pub(crate) const VIEW_PICKER_CELL: egui::Vec2 = egui::vec2(58.0, 46.0);
/// The tallest the page preview is drawn.
pub(crate) const MOST_PREVIEW_HEIGHT: f32 = 260.0;
/// The tallest the list of styles grows before it scrolls, so the editing page shows below it.
pub(crate) const STYLE_LIST_HEIGHT: f32 = 170.0;

// In the viewports.

/// The band at the top of a viewport that holds its title.
pub(crate) const VIEW_TITLE_HEIGHT: f32 = 22.0;
/// Between one viewport and the next.
pub(crate) const PANE_GAP: f32 = 2.0;
/// How wide the strip is that drags a divider, the bar in it to hold, and the point where two
/// cross.
pub(crate) const DIVIDER_REACH: f32 = 12.0;
pub(crate) const DIVIDER_GRIP: egui::Vec2 = egui::vec2(5.0, 40.0);
pub(crate) const POINT_GRIP: f32 = 4.5;
/// How near half way a divider holds there.
pub(crate) const DIVIDER_HOLD: f32 = 8.0;
/// The least part of the width and of the height a view keeps beside a divider.
pub(crate) const LEAST_ACROSS: f32 = 0.15;
pub(crate) const LEAST_DOWN: f32 = 0.18;
/// From a divider to the name of the view beside it.
pub(crate) const HEAD_GAP: f32 = 14.0;
/// How far a left press must travel to draw a selection box and not be a click.
pub(crate) const BOX_MIN_DRAG: f32 = 6.0;
/// The size of the mark on a snap point.
pub(crate) const SNAP_MARKER_SIZE: f32 = 10.0;
/// How far the pointer moves between the points Sketch takes while drawing.
pub(crate) const SKETCH_STEP: f32 = 4.0;

/// The size of a dimension's numbers, in points.
pub(crate) const DIMENSION_FONT: f32 = 13.0;

/// The offset of a dimension's line from its object, in pixels.
pub(crate) const DIMENSION_OFFSET: f32 = 24.0;
/// The length of a dimension's oblique tick, in pixels.
pub(crate) const DIMENSION_TICK: f32 = 4.0;
/// Below this size on screen an object's handles and dimensions are hidden, in pixels.
pub(crate) const HANDLES_MIN: f32 = 80.0;
/// A segment shorter than this on screen cannot hold its number between its marks, so the number
/// moves out from the line; in pixels.
pub(crate) const DIMENSION_LABEL_FIT: f32 = 40.0;
/// How far a number that does not fit moves out from its line, in pixels.
pub(crate) const DIMENSION_LABEL_OUT: f32 = 16.0;

/// A grip's side, in points (the square or the ring of a handle).
pub(crate) const GRIP_SIDE: f32 = 9.0;
/// How near the pointer must be to a grip before it reacts, in points.
pub(crate) const REACH_PX: f32 = 16.0;
/// The clear space kept around the gumball, in points.
pub(crate) const GUMBALL_CLEAR_PX: f32 = 24.0;
/// The clear space an arrow keeps from the points it must not cover, in points.
pub(crate) const ARROW_CLEAR: f32 = 10.0;
/// How far an arrow steps when it moves aside, in points.
pub(crate) const ARROW_STEP: f32 = 14.0;

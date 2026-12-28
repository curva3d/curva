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
pub(crate) const FIELD: f32 = ROW;
/// Room at both ends of what stands in such a row.
pub(crate) const FIELD_PAD: f32 = 10.0;
/// Room at both ends of a kind of object in a selection of several.
pub(crate) const KIND_PAD: f32 = 11.0;
/// The name over the objects something is made from, and how big their icons are.
pub(crate) const LINKED_NAME: f32 = 22.0;
pub(crate) const LINKED_ICON: f32 = 14.0;
/// The row with what the Properties panel is about.
pub(crate) const TITLE_FIELD: f32 = 30.0;
/// The buttons at a panel's foot, and the gap between them.
pub(crate) const FOOT_BUTTON: f32 = 28.0;
pub(crate) const FOOT_GAP: f32 = 6.0;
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
/// The size of a small square icon button, as in a panel's toolbar, and of the icon in it.
pub(crate) const TOOL_BUTTON: f32 = 28.0;
pub(crate) const TOOL_ICON: f32 = 16.0;
/// The search box of a panel, and the room at both ends of its words.
pub(crate) const PANEL_SEARCH: f32 = 28.0;
pub(crate) const PANEL_SEARCH_PAD: f32 = 12.0;
/// The narrowest a command's button on the bar is, and how wide it is without its name.
pub(crate) const BAR_BUTTON: f32 = 40.0;
/// The corners of such a button, and the room at both ends of its name.
pub(crate) const COMMAND_RADIUS: u8 = 9;
pub(crate) const COMMAND_NAME_PAD: f32 = 4.0;
/// How wide the button is while the names are left out, and the dots after a group.
pub(crate) const BARE_BUTTON: f32 = 28.0;
/// Room inside the command bar, on all four sides.
pub(crate) const COMMAND_PAD: f32 = 6.0;
/// How tall a command's button on the bar is: its icon and its name.
pub(crate) const BAR_BUTTON_HEIGHT: f32 = 34.0;
/// The size of a command's icon on the bar.
pub(crate) const COMMAND_ICON: f32 = 16.0;
/// The size of a command's icon in the sheet of all of them.
pub(crate) const SHEET_ICON: f32 = 15.0;
/// How wide a column of the sheet is, at least, and the room between two.
pub(crate) const SHEET_COLUMN: f32 = 164.0;
pub(crate) const SHEET_COLUMN_GAP: f32 = 4.0;
/// How tall a command's row in the sheet is, and the room at both its ends and after its icon.
pub(crate) const SHEET_ROW: f32 = 28.0;
pub(crate) const SHEET_ROW_PAD: f32 = 8.0;
/// How tall the name over a group's commands is.
pub(crate) const SHEET_NAME: f32 = 24.0;
/// The sheet's top and bottom rows, and the room at the sides of the top one, of the commands and
/// before the words of the bottom one.
pub(crate) const SHEET_HEAD: f32 = 44.0;
pub(crate) const SHEET_FOOT: f32 = 38.0;
pub(crate) const SHEET_SIDE: f32 = 12.0;
pub(crate) const SHEET_FOOT_PAD: f32 = 18.0;
/// The pin and the cross in the sheet's top row.
pub(crate) const SHEET_BUTTON: f32 = 28.0;
/// The tallest the sheet is before it scrolls, so that the command line stays in view.
pub(crate) const SHEET_TALLEST: f32 = 620.0;
/// How wide the sheet's search is.
pub(crate) const SHEET_FIELD: f32 = 210.0;
/// The room between the command bar's groups.
pub(crate) const DIVIDER_ROOM: f32 = 8.0;
/// The width of a line: edges, outlines.
pub(crate) const LINE: f32 = 1.0;
/// The width of drawn marks: chevrons, crosses, glows.
pub(crate) const MARK: f32 = 1.5;
/// How much of a dragged command shows where letting go would not put it on the bar.
pub(crate) const FAINT: f32 = 0.5;
/// Between fine upright lines and what they part, and how tall the lines are.
pub(crate) const PART_LINE: egui::Vec2 = egui::vec2(15.0, 14.0);
/// The least height of a row in a group of settings, and room at both its ends.
pub(crate) const SETTING_ROW: f32 = 40.0;
pub(crate) const SETTING_PAD: f32 = 12.0;
/// The field of a project's detail, such as its name.
pub(crate) const PROJECT_FIELD: f32 = 240.0;
/// The corners of a group of settings, and the room above its name, before it and under it.
pub(crate) const SETTING_RADIUS: u8 = 12;
pub(crate) const SETTING_TITLE: egui::Vec2 = egui::vec2(2.0, 6.0);
pub(crate) const SETTING_TITLE_ABOVE: f32 = 10.0;
/// The names of the pages down the left of Settings: how wide the column is, the room inside it, a
/// name's height, the room before it and between its icon and its words, and the narrowest panel
/// that has them there rather than above.
pub(crate) const SIDE_NAMES: f32 = 168.0;
pub(crate) const SIDE_NAMES_PAD: egui::Vec2 = egui::vec2(8.0, 12.0);
pub(crate) const SIDE_NAME: f32 = 30.0;
pub(crate) const SIDE_NAME_PAD: f32 = 10.0;
pub(crate) const SIDE_NAME_GAP: f32 = 9.0;
pub(crate) const SIDE_NAMES_LEAST: f32 = 480.0;
/// Room inside a dialog, on all four sides.
pub(crate) const DIALOG_PAD: i8 = 18;
/// The head of a dialog as big as Settings: how tall it is, the room either side of its page, under
/// that, and beside its cross, whose button is this big.
pub(crate) const DIALOG_HEAD: f32 = 46.0;
pub(crate) const PAGE_PAD: egui::Vec2 = egui::vec2(20.0, 18.0);
pub(crate) const DIALOG_CROSS: f32 = 28.0;
pub(crate) const DIALOG_CROSS_PAD: f32 = 10.0;
/// A dialog's title, the room under it, and between its buttons.
pub(crate) const DIALOG_TITLE: f32 = 14.0;
pub(crate) const DIALOG_TITLE_GAP: f32 = 12.0;
pub(crate) const DIALOG_BUTTON: f32 = 28.0;
pub(crate) const DIALOG_BUTTON_PAD: f32 = 16.0;
pub(crate) const DIALOG_BUTTON_GAP: f32 = 6.0;
/// Between what a dialog says and its buttons.
pub(crate) const DIALOG_FOOT_GAP: f32 = 14.0;
/// A row to tick, its box's corners and line, and the tick's icon.
pub(crate) const TICK_ROW: f32 = 28.0;
/// Between a sheet's number and its name in such a row.
pub(crate) const NUMBER_GAP: f32 = 9.0;
/// The corners of a page shown before it is printed.
pub(crate) const PAGE_RADIUS: u8 = 4;
pub(crate) const TICK_RADIUS: u8 = 5;
pub(crate) const TICK_LINE: f32 = 1.3;
/// A switch, and the knob that slides across it (also how big a tick's box is).
pub(crate) const SWITCH: egui::Vec2 = egui::vec2(36.0, 22.0);
pub(crate) const SWITCH_KNOB: f32 = 16.0;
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
/// How tall those parts are.
pub(crate) const SEGMENT: f32 = 24.0;
/// The corners of a segmented control's parts.
pub(crate) const SEGMENT_RADIUS: u8 = inside(CONTROL_RADIUS, SEGMENT_INSET);
/// The corners of the command bar.
pub(crate) const COMMAND_BAR_RADIUS: u8 = 22;
/// The corners of what the pointer rests on is said in.
pub(crate) const TIP_RADIUS: u8 = 10;
/// The widest that is.
pub(crate) const TIP_WIDEST: f32 = 240.0;
/// The corners of menus and lists that open.
pub(crate) const MENU_RADIUS: u8 = 16;
/// How tall a menu's rows are, at least, and the room at both their ends.
pub(crate) const MENU_ROW: f32 = 28.0;
pub(crate) const MENU_ROW_PAD: f32 = 12.0;
/// Between the parts of a menu's row, and how wide the room for its tick and the tick are.
pub(crate) const MENU_ROW_GAP: f32 = 8.0;
pub(crate) const MENU_TICK_ROOM: f32 = 14.0;
pub(crate) const MENU_TICK: f32 = 13.0;
/// Over and under the line between two parts of a menu, and at both its ends.
pub(crate) const MENU_LINE_ROOM: f32 = 5.0;
pub(crate) const MENU_LINE_SIDE: f32 = 8.0;
/// How tall the label of a dimension over the model is, and the room at both its ends.
pub(crate) const PILL_LABEL: f32 = 22.0;
pub(crate) const PILL_LABEL_PAD: f32 = 9.0;
/// How strongly its edge is drawn, of its words.
pub(crate) const PILL_LABEL_EDGE: f32 = 0.35;
/// Where the label beside the pointer stands from it.
pub(crate) const POINTER_LABEL: egui::Vec2 = egui::vec2(12.0, 11.0);
/// Between a dropdown's value in a row and its triangle.
pub(crate) const DROP_MARK_GAP: f32 = 3.0;
/// The triangle at the end of a dropdown.
pub(crate) const DROP_MARK: egui::Vec2 = egui::vec2(6.5, 5.0);
/// Room inside a menu, on all four sides, so that its rows' corners run beside its own.
pub(crate) const MENU_PAD: i8 = 6;

/// How far a coordinate's number starts from its letter.
pub(crate) const NUMBER_AT: f32 = 10.0;
/// How much of the ink the line under a description's name has, and the keys beside it.
pub(crate) const LINE_INK: f32 = 0.78;
pub(crate) const KEYS_INK: f32 = 0.7;
/// The box the drawings' icons are made in, and how wide their lines are in it.
pub(crate) const ICON_BOX: f32 = 24.0;
pub(crate) const ICON_LINE: f32 = 1.6;
/// The height of the command bar's contents: its buttons and the groups' names under them.
pub(crate) const COMMAND_ROOM: f32 = COMMAND_TABS_HEIGHT - 2.0 * COMMAND_PAD;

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
pub(crate) const COMMAND_TABS_HEIGHT: f32 = 64.0;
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
pub(crate) const PAST_TEXT_AT: f32 = 94.0;
/// The room at both ends of such a button's name, and of what is searched for.
pub(crate) const OPTION_PAD: f32 = 10.0;
/// A command's option as a button, and one row of them with the gap under it.
pub(crate) const OPTION_HEIGHT: f32 = ROW;
pub(crate) const OPTION_ROW: f32 = OPTION_HEIGHT + CHIP_GAP;
/// How wide the command line is in the standard arrangement, and the least it goes down to
/// beside the bars at its ends.
pub(crate) const COMMAND_WIDTH: f32 = 560.0;
pub(crate) const COMMAND_LEAST: f32 = 330.0;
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
pub(crate) const COORDINATE_WIDTH: f32 = 48.0;
/// The bar of drawing aids until it has been measured.
pub(crate) const AIDS_WIDTH: f32 = 370.0;
/// The room of the chevron after a name that opens a list.
pub(crate) const CHEVRON_ROOM: f32 = 17.0;
/// The square in a layer's colour before its name, its corners, and the room it takes.
pub(crate) const LAYER_SWATCH: f32 = 9.0;
pub(crate) const LAYER_SWATCH_RADIUS: u8 = 3;
pub(crate) const LAYER_SWATCH_ROOM: f32 = LAYER_SWATCH + 7.0;
/// The buttons of the bar at the bottom right: how tall they are and the room at both ends of
/// their names.
pub(crate) const CORNER_BUTTON: f32 = 30.0;
pub(crate) const CORNER_BUTTON_PAD: f32 = 12.0;
/// Room inside that bar.
pub(crate) const CORNER_PAD: f32 = (BAR_HEIGHT - CORNER_BUTTON) / 2.0;
/// The drawing aids' chips: the room at both ends of their names, and between them.
pub(crate) const AID_PAD: f32 = 7.0;
/// The bar at the bottom right until it has been measured.
pub(crate) const CORNER_WIDTH: f32 = 250.0;
/// The view's buttons over that bar: how tall and wide theirs is, and the gap under it.
pub(crate) const NAVIGATION_HEIGHT: f32 = CORNER_BUTTON + 2.0 * NAVIGATION_PAD;
pub(crate) const NAVIGATION_WIDTH: f32 = 4.0 * VIEW_BUTTON + 3.0 * TIGHT_GAP + 2.0 * NAVIGATION_PAD;
pub(crate) const NAVIGATION_PAD: f32 = 4.0;
pub(crate) const VIEW_BUTTON: f32 = 30.0;
pub(crate) const CORNER_GAP: f32 = 8.0;
/// The row of the open views' tabs over the command line: how tall it is, the room inside it and
/// the gap under it.
pub(crate) const VIEW_TABS_HEIGHT: f32 = ROW + 2.0 * VIEW_TABS_PAD;
pub(crate) const VIEW_TABS_PAD: f32 = 3.0;
pub(crate) const VIEW_TABS_GAP: f32 = 10.0;
/// The most of a view's name its tab shows, and the room the cross on the one in use takes.
pub(crate) const VIEW_TAB_NAME: f32 = 160.0;
pub(crate) const VIEW_TAB_CLOSE: f32 = 16.0;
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
pub(crate) const SIDE_WIDTH: f32 = 360.0;
/// How wide the Layouts panel stands at the left in the Documentation workspace.
pub(crate) const LAYOUTS_WIDTH: f32 = 228.0;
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
pub(crate) const SETTINGS_SIZE: egui::Vec2 = egui::vec2(660.0, 520.0);
pub(crate) const PRINT_SIZE: egui::Vec2 = egui::vec2(720.0, 428.0);
/// The size Levels opens at: a level's name, its height and what deletes it, and a few levels.
pub(crate) const LEVELS_SIZE: egui::Vec2 = egui::vec2(SIDE_WIDTH, 260.0);
/// The lowest a panel opens, however little room the others leave: its title and a few rows.
pub(crate) const OPENING_LEAST: f32 = 2.0 * COMMAND_TABS_HEIGHT;
/// How far down a dialog opens, as a part of the room over and under it: a little above the middle.
pub(crate) const DIALOG_ABOVE: f32 = 0.4;
/// How wide the column of sheets is in Print, and the narrowest panel that has it at the left.
pub(crate) const PRINT_SIDE: f32 = 300.0;
pub(crate) const PRINT_SIDES_APART: f32 = 18.0;
pub(crate) const PRINT_SIDE_LEAST: f32 = 600.0;
/// How wide the card on an empty model is, and how far above the middle of the free room it stands, as
/// a part of its height.
pub(crate) const START_CARD: f32 = 420.0;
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
/// Between what the command bar's two islands hold: their margins, and the gap between panels.
pub(crate) const ISLANDS_APART: f32 = 2.0 * COMMAND_PAD + GAP;
/// The least room between the side panels for the command bar to stand there.
pub(crate) const LEAST_BAR: f32 = 560.0;
/// Between a panel's title row and what it holds.
pub(crate) const TITLE_GAP: f32 = 6.0;
/// Room either side of a tab's name, in the top bar, a panel's title and the open views.
pub(crate) const TAB_PAD: f32 = 11.0;
/// The dots at a title row's end that say it is a grip.
pub(crate) const TITLE_GRIP: f32 = 24.0;
/// How wide the hide and close buttons of a title row are.
pub(crate) const TITLE_BUTTON: f32 = 24.0;
/// How near a panel's edge the pointer turns into a resize arrow.
pub(crate) const RESIZE_REACH: f32 = 6.0;
/// Room left around a panel for its shadow, beyond which nothing it holds is drawn.
pub(crate) const SHADOW_ROOM: f32 = 52.0;
/// The height of the top bar.
pub(crate) const TOP_BAR_HEIGHT: f32 = ROW + 2.0 * TOP_PAD;
/// Room inside the top bar, and its corners, round at its ends.
pub(crate) const TOP_PAD: f32 = 6.0;
pub(crate) const TOP_RADIUS: u8 = round_ends(TOP_BAR_HEIGHT);
/// The corners of the bars along the bottom, round at their ends; what is [`PAD`] inside is round
/// too.
pub(crate) const BAR_RADIUS: u8 = round_ends(BAR_HEIGHT);
/// The size of Curva's mark in the top bar.
pub(crate) const BRAND_MARK: f32 = 25.0;
pub(crate) const BRAND_ROOM: f32 = 26.0;
/// And on the About page.
pub(crate) const ABOUT_MARK: f32 = 64.0;
/// The size of an icon alone or in a button.
pub(crate) const BAR_ICON: f32 = 16.0;
/// Between a button's icon and its words.
pub(crate) const BAR_ICON_GAP: f32 = 6.0;
/// The size of an icon before words in the top bar and of a chevron, and of one in a tab.
pub(crate) const WORD_ICON: f32 = 12.0;
pub(crate) const TAB_ICON: f32 = 13.0;
/// The size of an icon in the strip a folded side leaves.
pub(crate) const STRIP_ICON: f32 = 17.0;
/// Between the buttons at the right of the top bar, and between its tabs.
pub(crate) const TOP_GAP: f32 = 6.0;
/// Between the menus and the tabs.
pub(crate) const BAR_PART_GAP: f32 = 22.0;
/// Room at both ends of a menu's name in the top bar.
pub(crate) const MENU_NAME_PAD: f32 = 9.0;
/// Between the file's name and what is either side of it, at least.
pub(crate) const FILE_GAP: f32 = 12.0;
/// How far the file's two lines reach above and below the row's buttons.
pub(crate) const BAR_GAP: f32 = 4.0;
/// The widest the folder under the file's name is before it is shortened.
pub(crate) const FOLDER_WIDEST: f32 = 200.0;
/// The size (radius) of the dot before the name of a file with changes not saved.
pub(crate) const UNSAVED_DOT: f32 = 2.5;
/// The dot on the assistant's icon while an agent works.
pub(crate) const LIVE_DOT: f32 = 4.0;
/// The room for that dot, kept on both sides so that the name stays centred.
pub(crate) const UNSAVED_ROOM: f32 = 12.0;
/// Between the bottom of a button in the top bar and what it opens: clear of the bar.
pub(crate) const MENU_GAP: f32 = PAD + 6.0;
/// How wide a menu's rows are, at least.
pub(crate) const MENU_WIDTH: f32 = 220.0;
/// How wide the menu of an object is, and where its corner stands from the pointer.
pub(crate) const OBJECT_MENU: f32 = 236.0;
pub(crate) const OBJECT_MENU_AT: egui::Vec2 = egui::vec2(2.0, 2.0);
/// How far the pointer goes with the button held before letting go chooses what it is over.
pub(crate) const MENU_SLIDE: f32 = 8.0;
/// How wide Search is as a field.
pub(crate) const SEARCH_FIELD: f32 = 180.0;
/// How wide what opens under Search is inside, how tall the box in it is, and the room under it.
pub(crate) const SEARCH_WIDTH: f32 = 328.0;
pub(crate) const SEARCH_BOX: f32 = 32.0;
pub(crate) const SEARCH_BOX_GAP: f32 = 4.0;
/// How wide the list over the command line is inside.
pub(crate) const MATCHES_WIDTH: f32 = 318.0;
/// How far from the pointer a menu or a box opens, so that it is not under it.
pub(crate) const BESIDE_POINTER: egui::Vec2 = egui::vec2(12.0, 12.0);

// How wide the boxes that are typed in are.

/// A value beside the pointer, as the gumball's.
pub(crate) const VALUE_BOX: f32 = 90.0;
/// Text edited in place in the model.
pub(crate) const TEXT_BOX: f32 = 260.0;
/// A parameter's value, typed in Properties.
pub(crate) const PARAMETER_BOX: f32 = 120.0;

// Inside single panels.

/// The Layers table's columns, in points, in the order of `layout::Column`: Name, Detail, On, Lock,
/// Colour, Linetype, Print colour, Print width, Section style and New detail on.
pub(crate) const LAYER_COLUMN_WIDTH: [f32; 10] =
    [134.0, 66.0, 30.0, 34.0, 46.0, 92.0, 88.0, 80.0, 104.0, 84.0];
/// The standard widths of the Layers table's columns in 0.2.0: name, on, lock, colour, linetype and
/// print width. A saved width that differs from these was chosen, and is kept.
pub(crate) const COLUMNS_IN_0_2_0: [f32; 6] = [120.0, 22.0, 26.0, 32.0, 72.0, 64.0];
/// The least each can be made.
pub(crate) const LAYER_COLUMN_LEAST: [f32; 10] =
    [80.0, 36.0, 26.0, 26.0, 28.0, 56.0, 46.0, 52.0, 60.0, 30.0];
/// The most of the table its names take while the other columns scroll.
pub(crate) const LAYER_NAME_SHARE: f32 = 0.6;
/// The bar that scrolls columns sideways.
pub(crate) const SIDE_SCROLL: f32 = 8.0;
/// The shade where a table's columns go on past its side.
pub(crate) const SIDE_SHADE: f32 = 9.0;
/// The corners of a small colour.
pub(crate) const SWATCH_RADIUS: u8 = 5;
/// The sample line beside a linetype's or print width's name.
pub(crate) const LINE_SAMPLE: f32 = 44.0;
/// A layer's row, and the row of headings above them.
pub(crate) const LAYER_ROW: f32 = 28.0;
pub(crate) const LAYER_HEADINGS: f32 = 24.0;
/// The room before a layer's arrow and at both ends of its cells, and how far each level of
/// sublayers is indented.
pub(crate) const LAYER_PAD: f32 = 6.0;
/// Over the Layers panel's buttons, and between its table and the panel's sides.
pub(crate) const LAYER_TOOLS_ABOVE: f32 = 4.0;
pub(crate) const TABLE_SIDE: f32 = 6.0;
pub(crate) const LAYER_INDENT: f32 = 12.0;
/// The width of a layer's arrow, the arrow in it, and the gap between it, the ring and the name.
pub(crate) const LAYER_ARROW: f32 = 12.0;
pub(crate) const LAYER_CHEVRON: f32 = 11.0;
pub(crate) const LAYER_GAP: f32 = 5.0;
/// The ring that makes a layer current: how wide it is, its line, and its line once it is.
pub(crate) const LAYER_RING: f32 = 13.0;
pub(crate) const LAYER_RING_LINE: f32 = 1.3;
pub(crate) const LAYER_RING_LIT: f32 = 4.0;
/// The mark in a cell, as an eye or a lock, its icon and its corners.
pub(crate) const CELL_MARK: f32 = 24.0;
pub(crate) const CELL_ICON: f32 = 15.0;
pub(crate) const CELL_RADIUS: u8 = 8;
/// A layer's colour in its cell, and its corners.
pub(crate) const CELL_COLOUR: f32 = 14.0;
pub(crate) const CELL_COLOUR_RADIUS: u8 = 4;
/// The arrow of a cell that opens a list.
pub(crate) const CELL_CHEVRON: f32 = 9.0;
/// The width of a folder's triangle in the Layouts panel.
pub(crate) const SHEET_ARROW: f32 = 14.0;
/// The width of a layout's drag grip.
pub(crate) const SHEET_GRIP: f32 = 12.0;
/// The width of the box a layout's number is typed in.
pub(crate) const SHEET_NUMBER_WIDTH: f32 = 52.0;
/// The size of a view in the unfolded box.
pub(crate) const VIEW_PICKER_CELL: egui::Vec2 = egui::vec2(58.0, 46.0);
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

/// How far, in pixels, the gumball moves when a grip sits at its centre: right and up on the
/// screen, the same at any zoom.
pub(crate) const GUMBALL_SHIFT: f32 = 70.0;

/// How near, in pixels, a grip's place must be to a point for the grip to count there.
pub(crate) const GRIP_NEAR: f32 = 12.0;

/// The height of a sheet's picture in a row of the Layouts panel, in points.
pub(crate) const PICTURE_HEIGHT: f32 = 34.0;
/// The height of a row that holds a sheet's picture.
pub(crate) const PICTURE_ROW: f32 = 40.0;
/// The narrowest a sheet's picture is in a row, whatever the sheet's proportions.
pub(crate) const PICTURE_NARROWEST: f32 = 14.0;
/// The widest a sheet's picture is in a row, whatever the sheet's proportions.
pub(crate) const PICTURE_WIDEST: f32 = 60.0;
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

/// How far an arrow stands beyond its curtain wall end on screen, in pixels.
pub(crate) const ARROW_OUT: f32 = 36.0;

/// How far the rotate handle stands from the insertion point on screen, in pixels.
pub(crate) const ROTATE_RADIUS: f32 = 90.0;

/// How far a movable handle steps at a time, in pixels.
pub(crate) const HANDLE_STEP: f32 = 4.0;

/// The least screen distance, in pixels, between a wall's handle and any other handle of the wall.
pub(crate) const WALL_HANDLE_GAP: f32 = 24.0;

/// The round rotate handle's radius, in pixels: 14 px across.
pub(crate) const ROTATE_HANDLE_RADIUS: f32 = 7.0;

/// How far a rotate handle keeps from the edges of the view, in pixels.
pub(crate) const ROTATE_EDGE: f32 = 40.0;

/// The band under the top of the view where a rotate handle is never placed, in pixels: the command bar.
pub(crate) const ROTATE_BELOW_TOP: f32 = 140.0;

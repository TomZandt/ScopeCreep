//! The style system's tokens (spec #113, ADR 0026): every colour and size the Window's chrome (the menu, labels,
//! scale numbers, the status line, the borders and gaps) uses, named by role and not by value. Dark and neutral
//! only, so nothing in the chrome tints the colourist's eye. Chrome code draws only through these; the style check
//! (`tests/style_check.rs`) fails on a raw colour or size literal there.
//!
//! Measurement colours (false colour bands, heatmap palette, skin tints, trace colours, a legend's bars) are data,
//! not style. They live with their displays, under that named exemption, and are never listed here.
//!
//! Colours are rgb in 0 to 1 for rectangles and rgb in 0 to 255 for text. Sizes are logical pixels.

/// Red, green and blue, 0 to 1.
pub type Rgb = [f32; 3];

// Surfaces.
/// The Window's background, behind the Panels.
pub const SURFACE_WINDOW: Rgb = [0.071, 0.071, 0.071];
/// A popover or menu's fill.
pub const SURFACE_MENU: Rgb = [0.11, 0.11, 0.11];

// Lines.
/// A menu's (or any frame's) border.
pub const LINE_BORDER: Rgb = [0.30, 0.30, 0.30];

// States.
/// The row under the cursor.
pub const STATE_HOVER: Rgb = [0.20, 0.20, 0.20];
/// An on control under the pointer: a lighter grey, never the accent (hover must not read as on).
pub const STATE_ON_HOVER: Rgb = [0.227, 0.227, 0.227];
/// The mark of a choice that is on.
pub const STATE_ON: Rgb = [0.86, 0.86, 0.86];

// Text, rgb 0 to 255.
/// Notices and menu choices: the brightest chrome text.
pub const TEXT_PRIMARY: [u8; 3] = [200, 200, 200];
/// Text of a control under the pointer (and the brightest chrome text).
pub const TEXT_HIGH: [u8; 3] = [232, 232, 232];
/// Labels, the status line and menu headings.
pub const TEXT_SECONDARY: [u8; 3] = [170, 170, 170];
/// Scale numbers and tags: about 5:1 against the Window (#226; it was #707070, about 3.9:1).
pub const TEXT_MUTED: [u8; 3] = [150, 150, 150];

// The type scale (size, then line height as a multiple of it).
pub const TYPE_NOTICE: f32 = 15.0;
pub const TYPE_NOTICE_LINE: f32 = 1.5;
/// Labels, the status line and the menu.
pub const TYPE_LABEL: f32 = 13.0;
pub const TYPE_LABEL_LINE: f32 = 1.4;
/// The numbers on a display's scale.
/// Text is 13 with a floor of 12 (#226).
pub const TYPE_SCALE: f32 = 12.0;
pub const TYPE_SCALE_LINE: f32 = 1.3;
/// The smaller scale text: the colour delta E beside a grey patch's stops on the chart (#329).
pub const TYPE_SCALE_SMALL: f32 = 10.0;
/// An icon's glyph: 16 at rest (never smaller, so an arrow inside a 20 x 24 hit area reads), one line tall.
pub const TYPE_ICON: f32 = 16.0;
pub const TYPE_ICON_LINE: f32 = 1.0;
/// The wordmark and display headings (Anton).
pub const TYPE_WORDMARK: f32 = 18.0;
pub const TYPE_WORDMARK_LINE: f32 = 1.2;
/// The wordmark's tracking, as a share of its size (CSS letter-spacing, the trial's .06 em).
pub const WORDMARK_TRACKING: f32 = 0.06;

// Fonts (#238, ADR 0045). Everything is bundled: DM Mono is the interface font (all text, Regular, with Medium for
// emphasis) and Anton is the wordmark and display headings only. They load from `app/assets/fonts/` (see
// `fonts.rs`), so nothing depends on what the machine has installed.
/// The family name of the interface font.
pub const FONT_INTERFACE: &str = "DM Mono";
/// The family name of the wordmark font (the About popover's title, the wordmark, the Stylesheet; never small chrome).
pub const FONT_WORDMARK: &str = "Anton";
/// The family name of the icon font: Lucide, subset to the glyphs the app draws (ADR 0046).
pub const FONT_ICON: &str = "lucide";
/// The weight of emphasis in the interface font (CSS numbering): the focused Panel name and headings.
pub const FONT_EMPHASIS_WEIGHT: u16 = 500;

/// Which font a piece of chrome text is set in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FontRole {
    /// DM Mono Regular: labels, values, menus, tags, tooltips, Panel names, chips.
    #[default]
    Interface,
    /// DM Mono Medium: emphasis.
    Emphasis,
    /// Anton: the wordmark and display headings.
    Wordmark,
    /// Lucide: the icons, one glyph each (`components::Icon`).
    Icon,
}

impl FontRole {
    pub fn family(self) -> &'static str {
        match self {
            FontRole::Interface | FontRole::Emphasis => FONT_INTERFACE,
            FontRole::Wordmark => FONT_WORDMARK,
            FontRole::Icon => FONT_ICON,
        }
    }
    /// The weight in CSS numbering.
    pub fn weight(self) -> u16 {
        match self {
            FontRole::Emphasis => FONT_EMPHASIS_WEIGHT,
            _ => 400,
        }
    }
}

// Spacing.
/// Around the Window's edge and between the Panels.
pub const SPACE_MARGIN: f32 = 8.0;
/// The gutter for a scale's numbers.
pub const SPACE_GUTTER: f32 = 44.0;
/// A Panel's title bar, for one line of label.
pub const SPACE_TITLE_BAR: f32 = 34.0;
/// The title bar's text: room left of it.
pub const SPACE_TITLE_PAD: f32 = 8.0;
/// One row of the status line.
pub const SPACE_STATUS_ROW: f32 = 26.0;
/// How far from a Panel border's gap a click still grabs it.
pub const SPACE_GRAB: f32 = 3.0;
/// How far a pressed title must move before it is a drag and not a click (logical pixels).
pub const SPACE_DRAG_START: f32 = 4.0;
/// The share of a tab group, from each edge, where a dropped Panel docks on that edge.
pub const SPACE_DOCK_EDGE: f32 = 0.25;
/// The least height a display keeps under the title bar, the least width of a Panel, and the least height of a
/// Panel (the display, the title bar and the border's three lines).
pub const SPACE_MIN_DISPLAY: f32 = 80.0;
pub const SPACE_MIN_PANEL_WIDTH: f32 = 255.0;
pub const SPACE_MIN_PANEL_HEIGHT: f32 = 117.0;
/// The window the saved border positions are checked against: the default window's Panel area and gap.
pub const SPACE_REFERENCE_AREA: [f32; 2] = [1424.0, 738.0];
pub const SPACE_REFERENCE_GAP: f32 = 8.0;
/// The menu: width, row height, padding.
pub const SPACE_MENU_WIDTH: f32 = 230.0;
pub const SPACE_MENU_ROW: f32 = 30.0;
pub const SPACE_MENU_PAD: f32 = 6.0;
/// The About popover (#232): its width, the room round its content, the gap between its lines and its close control.
pub const SPACE_ABOUT_WIDTH: f32 = 400.0;
pub const SPACE_ABOUT_PAD: f32 = 24.0;
pub const SPACE_ABOUT_GAP: f32 = 12.0;
pub const SPACE_ABOUT_CLOSE: f32 = 28.0;
/// The room under the wordmark, under the version line and above the links.
pub const SPACE_ABOUT_AFTER_WORDMARK: f32 = 24.0;
pub const SPACE_ABOUT_AFTER_VERSION: f32 = 6.0;
pub const SPACE_ABOUT_BEFORE_LINKS: f32 = 18.0;
/// The Update dialog (#246): its width, the room round its content and the gap between its lines.
pub const SPACE_UPDATE_WIDTH: f32 = 400.0;
pub const SPACE_UPDATE_PAD: f32 = 24.0;
pub const SPACE_UPDATE_GAP: f32 = 12.0;
/// The quiet strip after a crash (#278).
pub const SPACE_CRASH_PAD: f32 = 8.0;
pub const SPACE_CRASH_GAP: f32 = 12.0;
/// The Report a problem preview (#275): its width, the room round its content, the gap between its parts, how many
/// lines of the report show at once and how long the user's sentence may be.
pub const SPACE_REPORT_WIDTH: f32 = 640.0;
pub const SPACE_REPORT_PAD: f32 = 24.0;
pub const SPACE_REPORT_GAP: f32 = 12.0;
pub const REPORT_VISIBLE_LINES: usize = 16;
pub const REPORT_SENTENCE_LIMIT: usize = 280;
/// The tallest a menu's column grows; a longer list flows into a second column (the Hotkeys panel).
pub const SPACE_MENU_MAX_HEIGHT: f32 = 720.0;
/// Inside a menu row: the on-mark's left edge and side, the text's left edge (the heading's is nearer), and the
/// room the text gives up on the right.
pub const SPACE_MENU_MARK_LEFT: f32 = 12.0;
pub const SPACE_MENU_MARK: f32 = 6.0;
pub const SPACE_MENU_TEXT_LEFT: f32 = 26.0;
pub const SPACE_MENU_HEADING_LEFT: f32 = 10.0;
pub const SPACE_MENU_TEXT_RIGHT: f32 = 34.0;

// Line weights and corners.
/// A border's weight (the frame is drawn this much outside its fill).
pub const LINE_WEIGHT: f32 = 1.0;
/// Corner radius: square, as every rectangle the app draws is flat.
pub const RADIUS: f32 = 0.0;

// Components (#115). Surfaces, states, accents and status.
/// A Panel's frame fill, between the Window and a menu.
pub const SURFACE_PANEL: Rgb = [0.09, 0.09, 0.09];
/// A control that is off: a chip, a segment, a slider's track.
pub const SURFACE_CONTROL: Rgb = [0.15, 0.15, 0.15];
/// A control under a press.
pub const STATE_PRESSED: Rgb = [0.27, 0.27, 0.27];
/// The app accent (ADR 0044): the one colour in the chrome, as thin lines and text that mark state. It is the
/// user's choice (`accent.rs`, default #d2ff00), so it is read here and not a constant.
pub fn accent() -> Rgb {
    crate::accent::current().rgb()
}
/// The accent as text colour.
pub fn accent_text() -> [u8; 3] {
    crate::accent::current().text()
}
/// The accent under a press, derived from it.
pub fn accent_pressed() -> Rgb {
    crate::accent::current().pressed()
}
/// How much of the accent's brightness the pressed accent keeps.
pub const ACCENT_PRESSED_SHARE: f32 = 0.65;
/// The fill of a chip that is on: a slightly lighter grey than an off one (the accent is the text and the line).
pub const SURFACE_CONTROL_ON: Rgb = [0.18, 0.18, 0.18];
/// A chip under a press: darker than at rest.
pub const SURFACE_CONTROL_PRESSED: Rgb = [0.11, 0.11, 0.11];
/// The rule between a title bar's own chips and the view block (a grey, never the accent).
pub const LINE_RULE: Rgb = [0.36, 0.36, 0.36];
/// The wash over a dock target (the accent is its dashed outline).
pub const SURFACE_DOCK_WASH: Rgb = [0.5, 0.5, 0.5];
pub const DOCK_WASH_ALPHA: f32 = 0.14;
/// The ring round the control that holds the keyboard focus.
pub const STATE_FOCUS: Rgb = [0.55, 0.55, 0.55];
/// How much brighter an "on" control is under the pointer.
pub const STATE_ON_HOVER_LIFT: f32 = 0.08;
/// Text on an accent fill.
pub const TEXT_ON_ACCENT: [u8; 3] = [24, 24, 24];
/// Text of a control that cannot be used.
pub const TEXT_DISABLED: [u8; 3] = [78, 78, 78];

// The channel colours of the R G B Y chips when on: the one place chrome is not neutral, so a chip tells which
// channel it shows. Muted, so they stay quieter than the picture.
pub const CHANNEL_R: Rgb = [0.86, 0.34, 0.34];
pub const CHANNEL_G: Rgb = [0.34, 0.74, 0.40];
pub const CHANNEL_B: Rgb = [0.40, 0.54, 0.92];
/// Luma shows as grey.
pub const CHANNEL_Y: Rgb = [0.78, 0.78, 0.78];

// Status.
pub const STATUS_WARNING: Rgb = [0.86, 0.66, 0.26];
/// The warning colour as text (the same colour, for the glyph renderer).
pub const STATUS_WARNING_TEXT: [u8; 3] = [219, 168, 66];
/// Red, for what Chart mode finds out of tolerance (a box, a number, the exposure words); in tolerance is the accent
/// or the usual text. Never the only sign: a flagged patch also has a heavier outline or a bar.
pub const STATUS_ERROR: Rgb = [0.86, 0.36, 0.30];
/// The same red as text, for the glyph renderer.
pub const STATUS_ERROR_TEXT: [u8; 3] = [219, 92, 77];

// Component sizes, logical pixels.
/// A chip: height, least width, side padding, the gap between chips, and the width one character of its text is
/// laid out at (the pure layout cannot shape text).
pub const SPACE_CHIP_HEIGHT: f32 = 24.0;
pub const SPACE_CHIP_MIN_WIDTH: f32 = 24.0;
pub const SPACE_CHIP_PAD: f32 = 9.0;
pub const SPACE_CHIP_GAP: f32 = 2.0;
/// The gap between two groups of chips on a title bar: at least twice the gap within a group (ADR 0040).
pub const SPACE_CHIP_GROUP_GAP: f32 = 8.0;
/// The air on each side of the title bar's rule between the Panel's own chips and the view block (ADR 0042, 0044), and
/// the rule's width.
pub const SPACE_DIVIDER_GAP: f32 = 20.0;
pub const SPACE_RULE_WIDTH: f32 = 2.0;
/// The gap between Fit, the readout and Link inside the view block.
pub const SPACE_VIEW_GAP: f32 = 4.0;
pub const SPACE_CHAR_WIDTH: f32 = 7.9;
/// A segmented control: height and side padding of a segment.
pub const SPACE_SEGMENT_HEIGHT: f32 = 22.0;
pub const SPACE_SEGMENT_PAD: f32 = 12.0;
/// A slider: its row, the track's length and thickness, the thumb, and the room for its number.
pub const SPACE_SLIDER_HEIGHT: f32 = 34.0;
pub const SPACE_SLIDER_TRACK: f32 = 72.0;
pub const SPACE_SLIDER_TRACK_THICKNESS: f32 = 2.0;
pub const SPACE_SLIDER_THUMB: f32 = 8.0;
/// The thumb's height (a grey bar across the 2 px track).
pub const SPACE_SLIDER_THUMB_HEIGHT: f32 = 16.0;
/// The value box beside a slider (#225): the box's whole width, the arrows' column at its right, and the circular
/// reset icon after it.
pub const SPACE_VALUE_BOX: f32 = 84.0;
pub const SPACE_VALUE_ARROWS: f32 = 22.0;
/// The gap from a slider's track to its value box and from the box to its reset icon (#237).
pub const SPACE_SLIDER_BOX_GAP: f32 = 10.0;
pub const SPACE_RESET_GAP: f32 = 8.0;
/// The reset icon's button (#237). The arrows and the reset are Lucide icons at `TYPE_ICON` (#238, ADR 0046).
pub const SPACE_RESET_ICON: f32 = 24.0;
/// The Panel settings popover (#225): its width, the height of a choice row, the extra room above a group's
/// heading, the room round the popover, and the label column in front of a slider.
pub const SPACE_POPOVER_WIDTH: f32 = 400.0;
pub const SPACE_POPOVER_ROW: f32 = 34.0;
pub const SPACE_POPOVER_GROUP_GAP: f32 = 10.0;
pub const SPACE_POPOVER_PAD: f32 = 8.0;
pub const SPACE_POPOVER_LABEL: f32 = 128.0;
/// A tooltip's padding and its gap from what it names.
pub const SPACE_TOOLTIP_PAD: f32 = 6.0;
pub const SPACE_TOOLTIP_GAP: f32 = 6.0;
/// The chart overlay on the Channel Viewer (#328): the corner handle's square,
/// how near a press must be to take a handle (a radius), the shortest drag that draws a chart, the weight of the
/// chart's outline, and the dark halo either side of every line so it reads on a bright patch and a dark one.
pub const SPACE_CHART_HANDLE: f32 = 12.0;
pub const SPACE_CHART_HIT: f32 = 16.0;
pub const SPACE_CHART_MIN_DRAG: f32 = 16.0;
pub const CHART_OUTLINE_WEIGHT: f32 = 2.0;
pub const CHART_HALO: f32 = 1.0;
/// The Waveform's target boxes in Chart mode (#331) are drawn in the app accent (a colour no trace or graticule
/// line has), and in the warning colour beyond the tolerance. How far a target box reaches past its patch's columns each side, how far the centre tick reaches past the box,
/// and the least height a box is drawn with so a tight band on a tall scale is still a box.
pub const CHART_BOX_MARGIN: f32 = 4.0;
pub const CHART_BOX_TICK: f32 = 4.0;
pub const CHART_BOX_MIN_HEIGHT: f32 = 6.0;
/// How many pixels thicker, either way, the six greys' traces are drawn in Chart mode so they read against the boxes.
pub const CHART_TRACE_THICKEN: f32 = 1.0;
/// The swatch inside each sample window on the Channel Viewer and the number under it (#329, #331): the padding
/// inside the window and round the label, the smallest swatch, the bar under a flagged patch, and the padding above
/// and below the prompt shown while no chart is drawn. The label's width is the cell's, so its room is measured,
/// not a constant.
pub const SPACE_CHART_CELL_PAD: f32 = 2.0;
pub const SPACE_CHART_SWATCH_MIN: f32 = 12.0;
pub const SPACE_CHART_FLAG_BAR: f32 = 2.0;
/// The room the Waveform's middle grey label keeps from its box beyond a cell's padding (#337).
/// How wide a monospaced glyph is, as a share of its type size (the face's advance), for what a label covers.
pub const CHART_GLYPH_ADVANCE: f32 = 0.6;
pub const SPACE_CHART_LABEL_GAP: f32 = 3.0;
/// A chart label's row is this many times its type size tall (tighter than a line of running text, so two rows fit
/// the margin of a patch about 110 px across, the size a small chart has when the user zooms in on it, #333).
pub const CHART_LABEL_LINE: f32 = 1.15;
pub const SPACE_CHART_PROMPT_PAD: f32 = 8.0;
/// The smallest half side a target box is drawn with, so a tight tolerance on a small plot is still a box.
pub const SPACE_CHART_MIN_BOX: f32 = 2.5;
/// The Vectorscope - White Balance plot (#335): a cloud dot's side, the picker's cloud colour (a measurement
/// colour: the plot's dots are data), the tolerance boxes' line, the hue letters' size and how far out they sit as a
/// share of the plot's radius, and the smallest plot side worth drawing.
pub const SPACE_WB_DOT: f32 = 2.0;
/// How opaque a point's halo is (its core is solid), so a cloud fades at the edge and overlap reads as density.
pub const WB_HALO_ALPHA: f32 = 0.3;
pub const WB_CLOUD: Rgb = [0.74, 0.74, 0.74];
pub const WB_BOX: Rgb = [0.5, 0.5, 0.5];
pub const SPACE_WB_LETTER: f32 = 11.0;
/// The width the tolerance label beside the White Balance circle is given, logical pixels.
pub const SPACE_WB_TOLERANCE_LABEL: f32 = 80.0;
/// The WB Picker label above the picker box: its width, and the gap over the box.
pub const SPACE_PICKER_LABEL: f32 = 80.0;
pub const SPACE_PICKER_LABEL_GAP: f32 = 4.0;
pub const WB_LETTER_REACH: f32 = 0.9;
pub const SPACE_WB_MIN_PLOT: f32 = 64.0;
/// A grey patch's cloud is drawn in its own grey, lifted this far towards white so the black patch's still shows on
/// the plot's dark ground.
pub const WB_GREY_LIFT: f32 = 0.35;
/// The top bar and the bars' side padding (the title bar is SPACE_TITLE_BAR above).
pub const SPACE_TOP_BAR: f32 = 32.0;
pub const SPACE_BAR_PAD: f32 = 12.0;
/// The menu bar above the top bar (#147): its height, a title's side padding, a separator row's height in a menu,
/// and the least gap between an entry's name and its hotkey.
pub const SPACE_MENU_BAR: f32 = 32.0;
pub const SPACE_MENU_BAR_ITEM_PAD: f32 = 10.0;
pub const SPACE_MENU_SEPARATOR: f32 = 9.0;
pub const SPACE_MENU_HOTKEY_GAP: f32 = 28.0;
/// The settings button on a title bar (square), and the gap between a name and its tags.
pub const SPACE_SETTINGS_BUTTON: f32 = 28.0;
pub const SPACE_SETTINGS_GAP: f32 = 8.0;
pub const SPACE_TAG_GAP: f32 = 10.0;
/// The least gap between the name and the chips (or the block) after it, and the room the name keeps at the least
/// Panel width (about four characters and an ellipsis).
pub const SPACE_NAME_GAP: f32 = 12.0;
pub const SPACE_NAME_MIN: f32 = 44.0;
/// The Page bar under the Colour Setup line (ADR 0041): its height. Its tabs, "+" and Add panel button are chips.
pub const SPACE_PAGE_BAR: f32 = 36.0;
/// A tab in a tab group's title bar (#211): side padding, least and greatest width, the gap between tabs, the
/// active tab's underline, and the overflow chip's width when the tabs do not all fit.
pub const SPACE_TAB_PAD: f32 = 8.0;
pub const SPACE_TAB_MIN_WIDTH: f32 = 34.0;
pub const SPACE_TAB_MAX_WIDTH: f32 = 160.0;
pub const SPACE_TAB_GAP: f32 = 2.0;
pub const SPACE_TAB_UNDERLINE: f32 = 2.0;
/// The accent's thin marks: the focus line along a title bar's top, the bar at a hovered menu row's left, the dashed
/// dock outline's dash and gap, and the square that marks a chosen row.
pub const SPACE_ACCENT_LINE: f32 = 2.0;
pub const SPACE_DASH: f32 = 6.0;
pub const SPACE_DASH_GAP: f32 = 4.0;
/// Appearance: a swatch's side and the gap between swatches.
pub const SPACE_SWATCH: f32 = 22.0;
pub const SPACE_SWATCH_GAP: f32 = 8.0;
pub const SPACE_TAB_OVERFLOW_WIDTH: f32 = 28.0;
/// The empty page's Add panel button: width and height.
pub const SPACE_ADD_BUTTON_WIDTH: f32 = 200.0;
pub const SPACE_ADD_BUTTON_HEIGHT: f32 = 48.0;
/// The edge + on a hovered Panel: its square, and how far it sits in from the Panel's edge (clear of the dividers'
/// grab zone).
pub const SPACE_EDGE_PLUS: f32 = 24.0;
pub const SPACE_EDGE_PLUS_INSET: f32 = 5.0;
/// A legend strip: the colour bar's height and the whole strip's (bar, then labels beneath).
pub const SPACE_LEGEND_BAR: f32 = 8.0;
pub const SPACE_LEGEND_HEIGHT: f32 = 26.0;
/// The development showcase sheet (logical pixels): the row-label column, a state column, a row, the sheet's
/// height, the wide and narrow sample Panels and their height and row step, and the tooltip anchor's offset.
pub const SPACE_SHOWCASE_LABEL: f32 = 140.0;
pub const SPACE_SHOWCASE_COLUMN: f32 = 264.0;
pub const SPACE_SHOWCASE_ROW: f32 = 36.0;
pub const SPACE_SHOWCASE_SHEET_HEIGHT: f32 = 4000.0;
pub const SPACE_SHOWCASE_PANEL_WIDE: f32 = 560.0;
pub const SPACE_SHOWCASE_PANEL_NARROW: f32 = 340.0;
pub const SPACE_SHOWCASE_PANEL_HEIGHT: f32 = 110.0;
pub const SPACE_SHOWCASE_PANEL_STEP: f32 = 130.0;
pub const SPACE_SHOWCASE_ANCHOR_OFFSET: f32 = 40.0;

/// A text colour (rgb 0 to 255) as a rectangle colour (rgb 0 to 1).
pub fn rgb(c: [u8; 3]) -> Rgb {
    c.map(|v| v as f32 / 255.0)
}

/// A colour as rgba for the flat rectangles.
pub fn rgba(c: Rgb) -> [f32; 4] {
    [c[0], c[1], c[2], 1.0]
}

/// A colour as the clear colour of a render pass.
pub fn clear(c: Rgb) -> wgpu::Color {
    wgpu::Color {
        r: c[0] as f64,
        g: c[1] as f64,
        b: c[2] as f64,
        a: 1.0,
    }
}

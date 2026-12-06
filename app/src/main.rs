//! The scopecreep app: one window holding a grid of Panels, one per display (ADR 0011): the Picture View of the
//! latest Feed frame and the luma waveform for now, each with a quiet label under it, and a quiet status line
//! along the bottom (Resolve's playback rate, dropped frames, the Sender driving the Feed). The borders between
//! Panels can be dragged and are remembered. Every display shows the Feed after Output Conversion, in the Output
//! Colour Space, whenever the Colour Setup has one (`output_conversion.rs`). Right-click a Panel for its settings,
//! which are remembered per Panel (`~/.config/scopecreep/panel-settings`). The menu bar along the very top holds
//! the app's own commands (the Layout menu, `menu_bar.rs`).
//!
//!   scopecreep [--feed <path>] [--no-scripting]
//!
//!   --feed           default: $SCOPECREEP_FEED, else the platform's Feed (on Linux /dev/shm/scopecreep-feed,
//!                    on Windows the named mapping Local\scopecreep-feed, on macOS the shared-memory object
//!                    /scopecreep-feed)
//!   --no-scripting   never read the project by Resolve scripting (the Colour Setup then comes only from the
//!                    Sender node's manual override). Resolve's Python: $SCOPECREEP_RESOLVE_PYTHON, else
//!                    on Linux /opt/resolve/bin/ResolvePython, on Windows the first found of Resolve's own
//!                    ResolvePython.exe, the Python launcher (py.exe) and python.exe on PATH, on macOS /usr/bin/python3.
//!
//! Two threads. The Feed thread polls the Feed every millisecond (the ring is short and the Sender never waits),
//! puts the frames to show on the GPU once, converts them once, hands that one frame to every display, and wakes
//! the window. The window thread only draws.
// No console window on Windows: the app is a window, and a console would sit behind it.
#![cfg_attr(windows, windows_subsystem = "windows")]
use glyphon::{
    Attrs, Buffer, Cache, Color, ColorMode, Family, FontSystem, Metrics, Resolution, Shaping,
    SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport,
};
use scopecreep::accent::{self, Accent};
use scopecreep::appearance_panel::AppearancePanel;
use scopecreep::auto_resize;
use scopecreep::build_info::Build;
use scopecreep::commands::{Command, Hotkey, Hotkeys, Key};
use scopecreep::components::{
    self, AboutHit, AboutPopover, Align, MenuBar, Prim, State, Tooltip, UpdateDialog, UpdateHit,
};
use scopecreep::crash::{CrashStrip, StripHit};
use scopecreep::display::{DisplaySet, Pointer};
use scopecreep::dock::{self, Zone};
use scopecreep::feed_loop::{FeedLoop, Texts};
use scopecreep::flat_rects::FlatRects;
use scopecreep::gpu_frame::FrameUploader;
use scopecreep::hotkeys_panel::HotkeysPanel;
use scopecreep::layout::MARGIN;
use scopecreep::layout_tree::{Border, Dir, Edge, LayoutTree, Press};
use scopecreep::links;
use scopecreep::menu_bar::{
    self, AddEntry, AllPagesAction, BarState, LayoutMode, MenuAction, SaveAs, SaveNameAction,
    Template,
};
use scopecreep::monitor::Monitor;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::page_bar::{self, BarPart, PageBar, PageDrag};
use scopecreep::page_edit::{self, Room};
use scopecreep::page_templates;
use scopecreep::pages::{self, PageRename, Pages};
use scopecreep::panel_grid::{self, PanelLayout, min_panel_size};
use scopecreep::previous_set::{Replacing, keep_copy_first};
use scopecreep::report_preview::{ReportHit, ReportPreview};
use scopecreep::resolve_helper::ScriptHelper;
use scopecreep::saved_list::{SaveRefused, SavedList};
use scopecreep::scopecreep_file;
use scopecreep::settings::{
    Amount, EditKey, Menu, MenuRow, NameFor, PanelAction, PanelSettings, Return,
};
use scopecreep::style;
use scopecreep::tab_strip;
use scopecreep::toolbar::{ChipAction, Toolbar};
use scopecreep::updates::{self, Platform, UpdatePrefs, Updates};
use scopecreep::view_block::{self, BlockPart, ViewBlock};
use scopecreep::window_text;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as LogicalKey, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorIcon, Window, WindowId};

/// Neutral, dark, and the same on every channel: nothing around the picture may tint the eye.
/// Chrome colours and sizes come from the style tokens (ADR 0026); this gives text colours to glyphon.
fn text_colour(c: [u8; 3]) -> Color {
    Color::rgb(c[0], c[1], c[2])
}

struct Wake;

/// What the pointer rests on that shows a hover: a Panel's title bar, or the status line.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hover {
    Title(usize),
    /// Chip `.1` of Panel `.0`'s toolbar.
    Chip(usize, usize),
    /// Panel `.0`'s settings button.
    SettingsButton(usize),
    /// Fit or Link in Panel `.0`'s view block.
    View(usize, BlockPart),
    /// The Colour Setup line in the menu bar row (its full text is the hover).
    ColourSetup,
    Status,
}

/// What of a title bar's toolbar the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ToolbarHit {
    Chip(usize, usize),
    Settings(usize),
    /// Fit or Link in Panel `.0`'s view block.
    View(usize, BlockPart),
}

/// The Panel keys as the grid and the saved layouts take them. A layout names Panels by key, which is the display's
/// name for the first instance of a display, so a layout saved before instances still recalls (ADR 0039).
fn as_strs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

/// Where the border positions are remembered: `panel-grid` in the settings folder (on Linux
/// `$XDG_CONFIG_HOME/scopecreep`, else `~/.config/scopecreep`).
fn grid_file() -> Option<PathBuf> {
    scopecreep::platform::settings_folder().map(|folder| folder.join("panel-grid"))
}

/// Where the pages are remembered (ADR 0041): the layout of every page and which is shown. `panel-grid` and
/// `layouts` (the nine named layouts) are only read, once, to make the first pages.
fn pages_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("pages"))
}

/// Remember the pages.
fn write_pages(pages: &Pages, keys: &[String]) {
    if let Some(path) = pages_file()
        && let Err(e) = scopecreep::settings::save(&path, &pages.to_text(&as_strs(keys)))
    {
        tracing::warn!("cannot remember the pages: {e}");
    }
}

/// Where the Panels' settings are remembered, next to the border positions.
fn settings_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("panel-settings"))
}

/// Where the named layouts are remembered, next to the border positions.
fn layouts_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("layouts"))
}

/// Where the hotkeys the user changed are remembered, next to the layouts (ADR 0036).
fn hotkeys_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("hotkeys"))
}

/// Where the update preferences are remembered (#245), next to the hotkeys: their own file.
fn updates_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("updates"))
}

/// Where the folder the file dialog last opened in is remembered (#351), so the next one opens there.
fn last_folder_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("last-folder"))
}

/// The saved list of whole sets of pages (#354), in the settings folder (ADR 0068 addendum).
fn all_pages_list() -> Option<SavedList> {
    scopecreep::platform::settings_folder().map(|folder| SavedList::all_pages(&folder))
}

/// Panel settings' saved list (#352) for the display called `display`, in the settings folder (ADR 0068 addendum).
fn saved_list(display: &str) -> Option<SavedList> {
    scopecreep::platform::settings_folder().map(|folder| SavedList::panel(&folder, display))
}

/// The name Save all pages suggests, in the field and in the file dialog (#354).
const ALL_PAGES_NAME: &str = "All pages";

/// The saved pages (#353), in the settings folder (ADR 0068 addendum).
fn saved_pages() -> Option<SavedList> {
    scopecreep::platform::settings_folder().map(|folder| SavedList::pages(&folder))
}

/// The names in the saved pages, A to Z (#353).
fn saved_page_names() -> Vec<String> {
    saved_pages().map(|l| l.names()).unwrap_or_default()
}

/// The Window's displays as a page file is saved from and loaded into (#353).
struct DisplayInstances<'a>(&'a DisplaySet);

impl scopecreep_file::Instances for DisplayInstances<'_> {
    fn keys(&self) -> Vec<String> {
        self.0.keys()
    }
    fn names(&self) -> Vec<String> {
        self.0.names().iter().map(|n| n.to_string()).collect()
    }
    fn defs(&self, display: &str) -> Option<&'static [scopecreep::settings::SettingDef]> {
        let at = self.0.names().iter().position(|n| *n == display)?;
        Some(self.0.setting_defs(at))
    }
    fn make(&mut self, display: &str) -> Option<usize> {
        self.0.make_named(display)
    }
}

/// What to do with the file the system's file dialog gives back (#351).
enum FileJob {
    /// Write this ScopeCreep file, saved from Panel settings of the display called so.
    SaveCopy { text: String, display: &'static str },
    /// Load the file onto the Panel with this key.
    LoadPanel { key: String },
    /// Write this ScopeCreep file, saved from the page called so (#353).
    SavePageCopy { text: String, page: String },
    /// Load the file as a new page (#353).
    LoadPage,
    /// Write this ScopeCreep file of all pages (#354).
    SaveAllCopy { text: String },
    /// Read the file as all pages and ask whether it replaces the set (#354).
    LoadAllPages,
}

/// What the Layout menu shows in its place for Save all pages and Load all pages (#354).
enum AllPagesStep {
    /// Save all pages: the name being typed, or Replace? when it is in the saved list.
    Naming(SaveAs),
    /// Load all pages: the saved sets, each a name and what it holds, A to Z.
    List(Vec<(String, String)>),
    /// Load all pages asks first: the file read, what the notice calls it, and where it came from when it is not in
    /// the saved list (Browse...), so it joins the list once loaded.
    Confirm {
        file: scopecreep_file::AllPages,
        name: String,
        from: Option<(PathBuf, String)>,
    },
}

/// Where the app accent colour is remembered, next to the hotkeys (ADR 0044): its own file.
fn accent_file() -> Option<PathBuf> {
    grid_file().map(|p| p.with_file_name("accent"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut feed = scopecreep_feed::default_path();
    let mut scripting = true;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--feed" => feed = args.next().ok_or("--feed needs a path")?.into(),
            "--no-scripting" => scripting = false,
            "--version" => {
                println!("{}", Build::current().line());
                return Ok(());
            }
            _ => {
                return Err(format!(
                    "unknown argument {arg}. Usage: scopecreep [--feed <path>] [--no-scripting]"
                )
                .into());
            }
        }
    }
    // The log (#275): always on, local, about 3 MB in the platform's data folder. The app runs without it.
    if let Some(dir) = scopecreep::platform::log_folder() {
        scopecreep::log::init(&dir);
        // A panic also leaves a Crash report, for the strip at the next launch (#278).
        if let Some(root) = scopecreep::platform::settings_folder() {
            scopecreep::crash::install_hook(root, dir);
        }
    }
    tracing::info!("{} starting", Build::current().line());
    let event_loop = EventLoop::<Wake>::with_user_event().build()?;
    let mut app = App {
        feed,
        scripting,
        proxy: event_loop.create_proxy(),
        window: None,
        _app_menu: None,
    };
    event_loop.run_app(&mut app)?;
    Ok(())
}

struct App {
    feed: PathBuf,
    scripting: bool,
    proxy: EventLoopProxy<Wake>,
    window: Option<AppWindow>,
    /// The system menu bar's app menu (a Mac's About and Quit), kept alive while the app runs.
    _app_menu: Option<scopecreep::platform::AppMenu>,
}

/// How a piece of text is set: everything besides the words and the room that changes how it is shaped.
#[derive(Clone, Copy, PartialEq)]
struct TextStyle {
    /// Logical pixels.
    size: f32,
    /// Line height as a multiple of `size`.
    line: f32,
    align: Option<glyphon::cosmic_text::Align>,
    wrap: bool,
    /// The font role (#238): the system sans, the number font or the wordmark font.
    font: style::FontRole,
}

impl TextStyle {
    /// The quiet labels, the status line and the menu.
    const LABEL: TextStyle = TextStyle {
        size: style::TYPE_LABEL,
        line: style::TYPE_LABEL_LINE,
        align: None,
        wrap: true,
        font: style::FontRole::Interface,
    };
    /// A notice on its own over the Panel.
    const NOTICE: TextStyle = TextStyle {
        size: style::TYPE_NOTICE,
        line: style::TYPE_NOTICE_LINE,
        align: Some(glyphon::cosmic_text::Align::Center),
        wrap: true,
        font: style::FontRole::Interface,
    };
}

/// A piece of text kept shaped until what it says, how it is set, or the room it has, changes.
struct Text {
    buffer: Buffer,
    key: Option<(String, u32, u32, TextStyle)>,
}

impl Text {
    fn new(font_system: &mut FontSystem) -> Text {
        Text {
            buffer: Buffer::new(
                font_system,
                Metrics::new(
                    style::TYPE_LABEL,
                    style::TYPE_LABEL * style::TYPE_LABEL_LINE,
                ),
            ),
            key: None,
        }
    }

    /// Shape `text` in `style` (at `scale`) in `width` device pixels, unless it already is.
    fn set(
        &mut self,
        font_system: &mut FontSystem,
        text: &str,
        style: TextStyle,
        scale: f32,
        width: f32,
    ) {
        let width = width.round() as u32;
        if self.key.as_ref().is_some_and(|(t, w, s, st)| {
            t == text && *w == width && *s == scale.to_bits() && *st == style
        }) {
            return;
        }
        let attrs = Attrs::new()
            .family(Family::Name(style::FontRole::family(style.font)))
            .weight(glyphon::Weight(style.font.weight()));
        self.buffer.set_metrics(Metrics::new(
            style.size * scale,
            style.size * scale * style.line,
        ));
        self.buffer.set_size(Some((width as f32).max(1.0)), None);
        self.buffer.set_wrap(if style.wrap {
            glyphon::cosmic_text::Wrap::WordOrGlyph
        } else {
            glyphon::cosmic_text::Wrap::None
        });
        self.buffer
            .set_text(text, &attrs, Shaping::Advanced, style.align);
        self.buffer.shape_until_scroll(font_system, false);
        self.key = Some((text.to_string(), width, scale.to_bits(), style));
    }
}

/// What a Panel's text is made of: its label (one line, in the title bar), and the numbers on its display's scale.
struct PanelText {
    label: Text,
    tags: Text,
    scale: Vec<Text>,
}

struct AppWindow {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    displays: DisplaySet,
    /// The pages: each its own layout tree, focus and undo (ADR 0041).
    pages: Pages,
    /// The page tab last clicked and when, for a double-click to rename it.
    last_tab_click: Option<(usize, std::time::Instant)>,
    /// A press on a page's tab that may become a drag along the Page bar (#336).
    page_drag: Option<PageDrag>,
    /// The button (device pixels) a bar menu drops from instead of its title, while the menu was opened from it: the
    /// Page bar's **+** or Add panel, an edge **+**, or the empty page's button.
    bar_anchor: Option<[f32; 4]>,
    /// Every Panel's settings, shared with the Feed thread (which gives them to the displays).
    settings: Arc<Mutex<PanelSettings>>,
    /// The right-click menu, while open, with where it opened.
    menu: Option<(Menu, [f32; 2])>,
    /// The menu bar (#147): which of its menus is open, the title under the pointer, and what the Layout menu
    /// shows. A bar menu and a Panel's popover are never open together.
    bar: BarState,
    bar_hover: Option<usize>,
    layout_mode: LayoutMode,
    /// The About popover, while open (#232): centred in the Window, over everything.
    about: Option<AboutPopover>,
    /// The Update dialog, while open (#246): centred in the Window, over everything, never blocking the Feed.
    update_dialog: Option<(UpdateDialog, updates::Offer)>,
    /// The Report a problem preview, while open (#275): centred in the Window, over everything.
    report: Option<ReportPreview>,
    /// Save a frame was clicked: the next draw leaves the preview out and writes the Window as a still (#279).
    still_pending: bool,
    /// The quiet strip after a crash (#278): offered once, never modal.
    crash_strip: Option<CrashStrip>,
    /// The GPU wgpu chose, for the report's Diagnostics.
    gpu: wgpu::AdapterInfo,
    /// The Hotkeys panel, while it shows in place of the Settings menu (#148).
    hotkeys_panel: Option<HotkeysPanel>,
    /// The Appearance panel, when open in place of the Settings menu, and the accent it edits.
    appearance_panel: Option<AppearancePanel>,
    accent: Accent,
    /// The Settings menu is asking whether to reset every Panel's settings (#228).
    confirm_reset: bool,
    /// The Layout menu is asking whether to Reset all (#349).
    confirm_reset_all: bool,
    /// Save all pages or Load all pages, in the Layout menu's place (#354).
    all_pages: Option<AllPagesStep>,
    /// The Layout menu was opened by a right-click on a page's tab: it has no Reset all (#349).
    from_tab: bool,
    /// Save page... is asking the name to save page `.0` under, in the Layout menu's place (#353).
    saving_page: Option<(usize, SaveAs)>,
    /// The left button is down (a menu entry under it shows pressed).
    left_down: bool,
    /// The Panel filling the Window (Ctrl+F, #180), if any. Display state: never saved.
    full: Option<usize>,
    /// The hotkey of each command (ADR 0036).
    hotkeys: Hotkeys,
    /// A page's name being typed in its tab.
    renaming: Option<PageRename>,
    modifiers: ModifiersState,
    flat: FlatRects,
    menu_renderer: TextRenderer,
    menu_texts: Vec<Text>,
    /// Where each Panel was last drawn (device pixels), for a right-click to find its Panel in.
    cells: Vec<[f32; 4]>,
    /// Where each Panel's display was last drawn (device pixels), for the pointer to hand to displays that use it.
    contents: Vec<[f32; 4]>,
    /// The Panel whose display holds the pointer (a Loupe being dragged), if any.
    pointer_panel: Option<usize>,
    /// The Panel a middle-button press went down on, which gets the movement until the button is let go.
    middle_panel: Option<usize>,
    /// A notice from the layout (an add with no room), shown until the next click or key.
    layout_notice: Option<String>,
    /// Where the empty page's Add panel button was last drawn (device pixels), while the page is empty.
    add_button: Option<[f32; 4]>,
    /// The side of a Panel whose edge + opened the Add list: the display picked goes there, not beside the focus.
    edge_add: Option<(usize, Edge)>,
    /// The border being dragged, if any.
    drag: Option<Border>,
    /// The Panel being dragged by its title bar, to swap with the one it is let go on.
    panel_drag: Option<usize>,
    /// Where the title press behind `panel_drag` began, and whether the pointer has moved far enough since for it to
    /// be a drag (a press that never does is a click and changes nothing).
    panel_drag_start: [f32; 2],
    panel_drag_live: bool,
    /// The press behind `panel_drag` was on a tab: a click that is no drag shows that tab (#211).
    panel_drag_tab: bool,
    /// The tab strip of each Panel that is the shown one of a tab group with more than one Panel, and where it is
    /// (device pixels), for the pointer. None for every other Panel.
    tab_strips: Vec<Option<(tab_strip::TabStrip, [f32; 4])>>,
    /// Remembered display state (a Loupe's position) changed and is not written yet.
    state_unsaved: bool,
    cursor: [f32; 2],
    /// Where the grid and its gaps were last drawn (device pixels), for the pointer to find borders in.
    grid_area: [f32; 4],
    grid_gap: f32,
    scale: f32,
    texts: Arc<Mutex<Texts>>,
    /// The rows Report a problem adds to its Diagnostics, kept by the Feed loop.
    diagnostics: Arc<Mutex<Vec<(String, String)>>>,
    font_system: FontSystem,
    swash_cache: SwashCache,
    viewport: Viewport,
    atlas: TextAtlas,
    text_renderer: TextRenderer,
    panel_texts: Vec<PanelText>,
    status: Text,
    notice: Text,
    /// What the pointer rests on that shows a hover (#99).
    hover: Option<Hover>,
    /// Each Panel's title bar and the status line as last drawn (device pixels), and the text a hover shows for each.
    title_bars: Vec<[f32; 4]>,
    title_hovers: Vec<String>,
    /// Each Panel's toolbar and where its chips and settings button were last drawn (device pixels).
    toolbars: Vec<Toolbar>,
    title_layouts: Vec<components::TitleLayout>,
    /// Each Panel's view block as last drawn (ADR 0042): what its buttons hit.
    view_blocks: Vec<ViewBlock>,
    /// The Colour Setup line in the menu bar row as last drawn, and its full text for the hover.
    colour_setup: window_text::ColourSetupLine,
    colour_setup_full: String,
    status_bar: [f32; 4],
    status_hover: String,
    stop: Arc<AtomicBool>,
    /// The Update check (#245): what it found, and the Window's wake-up for a check on its own thread.
    updates: Updates,
    /// An in-place update on its own thread (#259): its answer, the Release page to open if it failed, and the
    /// version being downloaded (the status line says so while it runs).
    installing: Option<(
        std::sync::mpsc::Receiver<Result<(), updates::InstallError>>,
        String,
        String,
    )>,
    /// The system's file dialog while it is open (#351): its answer comes from another thread, with what to do
    /// with the file chosen.
    file_dialog: Option<std::sync::mpsc::Receiver<(FileJob, Option<PathBuf>)>>,
    proxy: EventLoopProxy<Wake>,
    feed_thread: Option<std::thread::JoinHandle<()>>,
    // Last, so it outlives the surface made from it.
    window: Arc<Window>,
}

impl AppWindow {
    fn new(
        window: Arc<Window>,
        event_loop: &ActiveEventLoop,
        feed: PathBuf,
        scripting: bool,
        proxy: EventLoopProxy<Wake>,
    ) -> Result<AppWindow, Box<dyn std::error::Error>> {
        // The platform's graphics backend; WGPU_BACKEND and friends are honoured, for trying another.
        let descriptor =
            scopecreep::platform::graphics(wgpu::InstanceDescriptor::new_with_display_handle(
                Box::new(event_loop.owned_display_handle()),
            ));
        let instance = wgpu::Instance::new(descriptor.with_env());
        let surface = instance
            .create_surface(window.clone())
            .map_err(|e| format!("no drawing surface: {e}"))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|e| format!("no usable GPU: {e}"))?;
        let filterable = adapter
            .features()
            .contains(wgpu::Features::FLOAT32_FILTERABLE);
        let info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("scopecreep"),
            required_features: if filterable {
                wgpu::Features::FLOAT32_FILTERABLE
            } else {
                wgpu::Features::empty()
            },
            // Resolve fills most of the graphics memory (Stage 0: 7.7 of 8 GB): take only what is used.
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| {
            format!(
                "{} ({:?}) would not give a device: {e}",
                info.name, info.backend
            )
        })?;
        scopecreep::log::watch_device(&device);
        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        // Not an sRGB surface: the Feed's values are shown as they are, with no extra encoding.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("the window surface is not supported by the GPU")?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        // Read back for Save a frame, where the surface allows it.
        if caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        surface.configure(&device, &config);

        let displays = DisplaySet::standard(&device, &queue, format, filterable);
        // The Window can't be made smaller than the default layout and every menu need (#172).
        let [min_w, min_h] = scopecreep::layout::min_window(
            &LayoutTree::default_for(&as_strs(&displays.keys())),
            &menu_bar::largest_menus(),
        );
        window.set_min_inner_size(Some(LogicalSize::new(min_w, min_h)));
        let read = |path: Option<PathBuf>| path.and_then(|p| std::fs::read_to_string(p).ok());
        let (pages_text, layouts_text, grid_text, settings_text) = (
            read(pages_file()),
            read(layouts_file()),
            read(grid_file()),
            read(settings_file()),
        );
        let saved = pages::Saved {
            pages: pages_text.as_deref(),
            layouts: layouts_text.as_deref(),
            grid: grid_text.as_deref(),
            settings: settings_text.as_deref(),
        };
        // Further instances ("Channel Viewer 2") that the pages to read name are made again before they are read; every
        // page has Panels of its own, Default on the first instances (where the saved settings are kept); what no page
        // holds is swept.
        let (pages, settings) = pages::open(&displays, &saved);
        let settings = Arc::new(Mutex::new(settings));
        write_pages(&pages, &displays.keys());
        let mut font_system = scopecreep::fonts::font_system();
        let cache = Cache::new(&device);
        let viewport = Viewport::new(&device, &cache);
        let mut atlas = TextAtlas::with_color_mode(
            &device,
            &queue,
            &cache,
            format,
            if format.is_srgb() {
                ColorMode::Accurate
            } else {
                ColorMode::Web
            },
        );
        let text_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let menu_renderer =
            TextRenderer::new(&mut atlas, &device, wgpu::MultisampleState::default(), None);
        let flat = FlatRects::new(&device, &queue, format);
        let status = Text::new(&mut font_system);
        let notice = Text::new(&mut font_system);
        let panel_texts = (0..displays.len())
            .map(|_| PanelText {
                label: Text::new(&mut font_system),
                tags: Text::new(&mut font_system),
                scale: Vec::new(),
            })
            .collect();

        let mut feed_loop = FeedLoop::new(
            displays.clone(),
            settings.clone(),
            OutputConversion::new(&device, &queue),
        );
        let texts = feed_loop.texts();
        let diagnostics = feed_loop.diagnostics();
        // The one start-up check, on its own thread (unless the setting is off); the Window is woken to take it in.
        let mut updates = Updates::new(
            updates_file().map_or_else(UpdatePrefs::default, |p| UpdatePrefs::load(&p)),
            &Build::current().version,
            Platform::current(),
        );
        // Folders an earlier in-place update left in the temp folder (its Installer has long closed): swept off the
        // Window's thread.
        std::thread::spawn(|| {
            updates::sweep_stale_downloads(&std::env::temp_dir(), std::process::id());
        });
        let update_proxy = proxy.clone();
        updates.start_up(
            || updates::fetch_releases(&Build::current().version),
            move || {
                let _ = update_proxy.send_event(Wake);
            },
        );
        let window_proxy = proxy.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let feed_thread = {
            let stop = stop.clone();
            let mut uploader = FrameUploader::new(&device, &queue);
            std::thread::Builder::new().name("feed".into()).spawn(move || {
                // The Resolve scripting helper is owned by this thread's Monitor: it is killed when the app quits.
                let mut monitor = if scripting { Monitor::with_project_reader(&feed, Box::new(ScriptHelper::from_env())) } else { Monitor::new(&feed) };
                // SCOPECREEP_FRAME_LOG=<file>: one line per Feed frame read and shown, with the Sender's timing (diagnostics).
                if let Some(path) = std::env::var_os("SCOPECREEP_FRAME_LOG").filter(|p| !p.is_empty()) {
                    match std::fs::File::create(&path) {
                        Ok(f) => monitor.set_trace(Box::new(std::io::LineWriter::new(f))),
                        Err(e) => tracing::warn!("cannot write the frame log: {e}"),
                    }
                }
                // SCOPECREEP_STATUS_LOG=1: one line a second on stderr with what the app made of the Feed (diagnostics).
                let status_log = std::env::var_os("SCOPECREEP_STATUS_LOG").is_some_and(|v| v != "0");
                let mut next_log = scopecreep_feed::now_ns();
                while !stop.load(Ordering::Relaxed) {
                    if status_log && scopecreep_feed::now_ns() >= next_log {
                        next_log += 1_000_000_000;
                        let s = monitor.status();
                        let fed = s.feed_stats.map_or(0, |f| f.frames_published);
                        tracing::info!(
                            "status feed={:?} fed={} viewer_frames={} scope_frames={} repeats={} cache_ignored={} dropped={} frame={:?} project={:?} timeline={:?} colour={:?} project_state={:?} reads={} rate={} line={:?} notice={:?}",
                            s.feed,
                            fed,
                            s.viewer_frames,
                            feed_loop.scope_frames,
                            s.repeat_renders,
                            s.cache_renders_ignored,
                            s.dropped,
                            s.picture.as_ref().map(|p| p.frame_time),
                            s.project.as_ref().map(|p| p.project.as_str()),
                            s.project.as_ref().and_then(|p| p.timeline.as_deref()),
                            s.colour_setup().map(|c| c.label()),
                            s.project_state,
                            s.project_reads,
                            s.playback_rate.map_or("-".to_string(), |r| format!("{r:.3}")),
                            s.status_line(),
                            s.notice()
                        );
                    }
                    if feed_loop.step(&mut monitor, &mut uploader, scopecreep_feed::now_ns()).any() && proxy.send_event(Wake).is_err() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                // `monitor` is dropped here: the app detaches from the Feed and the Sender stops copying.
            })?
        };
        // A panic from here on writes its Crash report with the whole Diagnostics table.
        scopecreep::crash::set_machine(scopecreep::machine::describe(&info, "unknown"));
        Ok(AppWindow {
            device,
            queue,
            surface,
            config,
            displays,
            pages,
            last_tab_click: None,
            page_drag: None,
            bar_anchor: None,
            settings,
            menu: None,
            bar: BarState::default(),
            bar_hover: None,
            layout_mode: LayoutMode::Show,
            about: None,
            update_dialog: None,
            report: None,
            still_pending: false,
            crash_strip: scopecreep::platform::settings_folder()
                .and_then(|root| scopecreep::crash::take_unseen(&root))
                .map(CrashStrip::new),
            gpu: info,
            hotkeys_panel: None,
            appearance_panel: None,
            accent: {
                let accent = accent_file().map_or_else(Accent::default, |p| accent::load(&p));
                accent::set_current(accent);
                accent
            },
            confirm_reset: false,
            confirm_reset_all: false,
            all_pages: None,
            from_tab: false,
            saving_page: None,
            left_down: false,
            full: None,
            hotkeys: hotkeys_file()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .map_or_else(Hotkeys::default, |text| Hotkeys::from_text(&text)),
            renaming: None,
            modifiers: ModifiersState::empty(),
            flat,
            menu_renderer,
            menu_texts: Vec::new(),
            cells: Vec::new(),
            contents: Vec::new(),
            pointer_panel: None,
            middle_panel: None,
            layout_notice: None,
            add_button: None,
            edge_add: None,
            drag: None,
            panel_drag: None,
            panel_drag_start: [0.0; 2],
            panel_drag_live: false,
            panel_drag_tab: false,
            tab_strips: Vec::new(),
            state_unsaved: false,
            cursor: [0.0, 0.0],
            grid_area: [0.0; 4],
            grid_gap: 0.0,
            scale: 1.0,
            texts,
            diagnostics,
            font_system,
            swash_cache: SwashCache::new(),
            viewport,
            atlas,
            text_renderer,
            panel_texts,
            status,
            notice,
            hover: None,
            title_bars: Vec::new(),
            title_hovers: Vec::new(),
            toolbars: Vec::new(),
            title_layouts: Vec::new(),
            view_blocks: Vec::new(),
            colour_setup: window_text::colour_setup_line("", 0.0, 1.0),
            colour_setup_full: String::new(),
            status_bar: [0.0; 4],
            status_hover: String::new(),
            stop,
            updates,
            installing: None,
            file_dialog: None,
            proxy: window_proxy,
            feed_thread: Some(feed_thread),
            window,
        })
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.max(1);
        self.config.height = height.max(1);
        self.surface.configure(&self.device, &self.config);
        self.window.request_redraw();
    }

    /// What a press at the pointer would start: a border drag or a Panel drag.
    /// The tab or overflow chip under the pointer: the Panel shown by its tab group, and what was hit. A tab is
    /// named by its Panel.
    fn tab_hit(&self) -> Option<(usize, tab_strip::TabHit)> {
        self.tab_strips.iter().enumerate().find_map(|(shown, s)| {
            let (strip, area) = s.as_ref()?;
            let group = self.pages.tree().tab_group(shown)?;
            Some((
                shown,
                match strip.hit(*area, self.cursor, self.scale)? {
                    tab_strip::TabHit::Tab(n) => tab_strip::TabHit::Tab(*group.tabs.get(n)?),
                    tab_strip::TabHit::Overflow => tab_strip::TabHit::Overflow,
                },
            ))
        })
    }

    fn press_under_pointer(&self) -> Option<Press> {
        // A Panel filling the Window has no borders to drag and nothing to swap with.
        if self.full.is_some() {
            return None;
        }
        self.pages.tree().press_at(
            self.grid_area,
            self.grid_gap,
            self.cursor,
            style::SPACE_GRAB * self.scale,
            self.scale,
        )
    }

    /// Remember the pages.
    fn save_grid(&self) {
        write_pages(&self.pages, &self.displays.keys());
    }

    /// Rest the hover on what is under the pointer: a Panel's title bar or the status line (never while a drag or
    /// a Loupe holds the pointer).
    fn update_hover(&mut self) {
        let busy = self.pointer_panel.is_some()
            || self.middle_panel.is_some()
            || self.drag.is_some()
            || self.panel_drag.is_some();
        let hover = if busy {
            None
        } else if components::contains(self.status_bar, self.cursor) {
            Some(Hover::Status)
        } else if components::contains(self.colour_setup.rect, self.cursor)
            && !self.colour_setup_full.is_empty()
        {
            Some(Hover::ColourSetup)
        } else {
            match self.toolbar_hit() {
                Some(ToolbarHit::View(panel, part)) => Some(Hover::View(panel, part)),
                Some(ToolbarHit::Chip(panel, chip)) => Some(Hover::Chip(panel, chip)),
                Some(ToolbarHit::Settings(panel)) => Some(Hover::SettingsButton(panel)),
                None => self
                    .title_bars
                    .iter()
                    .position(|t| components::contains(*t, self.cursor))
                    .map(Hover::Title),
            }
        };
        if hover != self.hover {
            self.hover = hover;
            self.window.request_redraw();
        }
    }

    /// The chip or settings button of a title bar under the pointer.
    fn toolbar_hit(&self) -> Option<ToolbarHit> {
        self.title_layouts
            .iter()
            .enumerate()
            .find_map(|(panel, l)| {
                if let (Some(view), Some(block)) = (&l.view, self.view_blocks.get(panel))
                    && let Some(part) = block.hit(view, self.cursor)
                {
                    return Some(ToolbarHit::View(panel, part));
                }
                if let Some(chip) = l
                    .chips
                    .iter()
                    .position(|c| components::contains(*c, self.cursor))
                {
                    return Some(ToolbarHit::Chip(panel, chip));
                }
                l.settings
                    .filter(|b| components::contains(*b, self.cursor))
                    .map(|_| ToolbarHit::Settings(panel))
            })
    }

    /// Open Panel `panel`'s popover at `at` (none when every setting of the Panel is a chip, or it has none).
    fn open_popover(&mut self, panel: usize, at: [f32; 2]) {
        let current = self
            .displays
            .popover_settings(panel, &self.settings.lock().unwrap());
        let defs = match self.toolbars.get(panel) {
            Some(toolbar) => self.displays.popover_for(panel, toolbar),
            None => self.displays.popover_defs(panel),
        };
        self.menu = Some((Menu::for_panel(panel, &defs, &current), at));
    }

    /// Panel `panel`'s Fit button: that Panel back to Fit, and every picture Panel with it while Link is on. Zoom
    /// is display state: it is never put in the settings or saved.
    fn fit_panel(&mut self, panel: usize) {
        if let Some(area) = self.contents.get(panel) {
            self.displays.fit_panel(panel, *area, self.scale);
        }
        self.window.request_redraw();
    }

    /// Switch the shown page's Link from Panel `panel`'s block (turning it on takes that Panel's view) and remember
    /// it with the page's picture Panels; zoom and pan are not remembered.
    fn set_link(&mut self, on: bool, panel: usize) {
        self.displays.set_link(on, panel);
        let keys = self.displays.link_keys();
        let changed =
            scopecreep::zoom::remember_page_link(&mut self.settings.lock().unwrap(), &keys, on);
        if changed {
            self.save_settings();
        }
        self.window.request_redraw();
    }

    /// Set a Panel's setting from the popover or a chip, remembering it if it changed.
    fn choose(&mut self, panel: usize, key: &str, value: &str) {
        let changed = {
            let mut settings = self.settings.lock().unwrap();
            let before = settings.version();
            self.displays.choose(panel, &mut settings, key, value);
            settings.version() != before
        };
        if changed {
            self.save_settings();
        }
        self.window.request_redraw();
    }

    /// An amount the popover changed: remember it as the Panel's setting and show the settings again.
    fn apply_change(&mut self, panel: usize, change: scopecreep::settings::Change) {
        self.choose(panel, change.key, &Amount::store(change.value));
        self.refresh_menu();
    }

    /// The open popover reads the Panel's settings again (a value changed, or the Panel was reset).
    fn refresh_menu(&mut self) {
        let Some((menu, _)) = self.menu.as_ref() else {
            return;
        };
        let panel = menu.panel;
        let (current, at_default) = {
            let settings = self.settings.lock().unwrap();
            (
                self.displays.popover_settings(panel, &settings),
                self.displays.at_default(panel, &settings),
            )
        };
        if let Some((menu, _)) = self.menu.as_mut() {
            menu.sync(&current);
            menu.panel_at_default = at_default;
        }
        self.window.request_redraw();
    }

    fn pointer_moved(&mut self, x: f32, y: f32) {
        self.cursor = [x, y];
        if self.menu.as_ref().is_some_and(|(m, _)| m.dragging()) {
            // A slider being dragged follows the pointer on every move: its value, the popover's readout and
            // the Panel's setting.
            let (rect, scale) = (self.menu_rect(), self.scale);
            if let (Some(rect), Some((menu, _))) = (rect, self.menu.as_mut()) {
                let panel = menu.panel;
                if let Some(change) = menu.drag_to(rect, x, scale) {
                    self.apply_change(panel, change);
                }
            }
            return;
        }
        // A tab being dragged along the Page bar: the marker follows the pointer, nothing else lights.
        if let Some(drag) = self.page_drag.as_mut() {
            drag.moved(self.cursor, self.scale);
            self.window.request_redraw();
            return;
        }
        let over_title = self.bar_title_at_pointer();
        if over_title != self.bar_hover {
            self.bar_hover = over_title;
            self.window.request_redraw();
        }
        if self.bar.open.is_some() {
            // A middle-button drag that began before the menu opened still follows the pointer.
            if let Some(panel) = self.middle_panel {
                self.display_pointer(panel, Pointer::Move(self.cursor));
            }
            if let Some(title) = over_title.filter(|t| self.bar.open != Some(*t)) {
                self.bar.hover_title(title);
                self.reset_bar_menus();
            }
            // The entry under the pointer lights.
            self.window.request_redraw();
            return;
        }
        self.update_hover();
        if let Some(panel) = self.pointer_panel.or(self.middle_panel) {
            self.display_pointer(panel, Pointer::Move(self.cursor));
        } else if let Some(border) = &self.drag {
            self.pages.tree_mut().drag(
                border,
                self.cursor,
                self.grid_area,
                self.grid_gap,
                min_panel_size(self.scale),
            );
            self.window.request_redraw();
        } else if self.panel_drag.is_some() {
            if !self.panel_drag_live {
                self.panel_drag_live =
                    dock::is_drag(self.panel_drag_start, self.cursor, self.scale);
            }
            self.window.request_redraw();
        } else {
            // The edge + signs show and light with the pointer.
            self.window.request_redraw();
            self.window.set_cursor(match self.press_under_pointer() {
                Some(Press::Border(Border { dir: Dir::Row, .. })) => CursorIcon::ColResize,
                Some(Press::Border(Border { dir: Dir::Col, .. })) => CursorIcon::RowResize,
                Some(Press::Panel(_)) => CursorIcon::Grab,
                None => CursorIcon::Default,
            });
        }
    }

    /// Right button: on a page's tab, the Layout menu's entries; else open the menu of the Panel under the pointer (none for a Panel without settings, or off a
    /// Panel), or close the one that is open. A menu of the menu bar just closes.
    fn right_click(&mut self) {
        // A page's tab: the Layout menu's entries for that page, dropping from the tab (#224, ADR 0042).
        if let Some((page, anchor)) = self.page_bar().right_click(
            page_bar::top(self.scale),
            self.config.width as f32,
            self.cursor,
            self.scale,
        ) {
            self.menu = None;
            self.hover = None;
            self.finish_rename(true);
            self.go_to_page(page);
            self.bar.open = Some(menu_bar::LAYOUT);
            self.reset_bar_menus();
            self.bar_anchor = Some(anchor);
            self.from_tab = true;
            self.window.request_redraw();
            return;
        }
        if self.bar.open.is_some() {
            self.close_bar();
            return;
        }
        // A saved file of a Load list: its menu, in the popover's place (#352).
        if let (Some((menu, at)), Some(rect)) = (self.menu.as_ref(), self.menu_rect())
            && let Some(PanelAction::Saved { name, .. }) =
                menu.panel_action_at(rect, self.cursor, self.scale)
        {
            self.menu = Some((Menu::saved_file(menu.panel, &name), *at));
            self.window.request_redraw();
            return;
        }
        let was_open = self.menu.take().is_some();
        let hit = self
            .cells
            .iter()
            .position(|c| Menu::contains(*c, self.cursor));
        if let Some(panel) = hit {
            self.open_popover(panel, self.cursor);
        }
        if was_open || self.menu.is_some() {
            self.window.request_redraw();
        }
    }

    /// The open bar menu, as it is now.
    fn bar_menu(&self) -> Option<menu_bar::Menu> {
        match self.bar.open? {
            menu_bar::LAYOUT if self.confirm_reset_all => Some(menu_bar::reset_all_confirm_menu()),
            menu_bar::LAYOUT if self.saving_page.is_some() => {
                self.saving_page.as_ref().map(|(_, save)| save.menu())
            }
            menu_bar::LAYOUT if self.all_pages.is_some() => {
                Some(match self.all_pages.as_ref()? {
                    AllPagesStep::Naming(save) => save.menu(),
                    AllPagesStep::List(files) => menu_bar::load_all_menu(files),
                    AllPagesStep::Confirm { file, .. } => {
                        menu_bar::load_all_confirm_menu(self.pages.len(), &file.names())
                    }
                })
            }
            menu_bar::LAYOUT if self.layout_mode == LayoutMode::Add => {
                Some(menu_bar::add_menu(&self.add_entries()))
            }
            menu_bar::LAYOUT if self.layout_mode == LayoutMode::NewFrom => Some(
                menu_bar::new_page_menu_with(&self.pages.names(), &saved_page_names()),
            ),
            menu_bar::LAYOUT if self.from_tab && self.layout_mode == LayoutMode::Show => {
                Some(menu_bar::tab_menu(
                    &self.pages.names(),
                    self.pages.current(),
                    &self.hotkeys,
                    self.pages.can_undo(),
                ))
            }
            menu_bar::LAYOUT => Some(menu_bar::layout_menu_with_undo(
                &self.pages.names(),
                self.pages.current(),
                &self.hotkeys,
                self.layout_mode,
                self.pages.can_undo(),
            )),
            menu_bar::VIEW => Some(menu_bar::view_menu(
                &self.hotkeys,
                self.displays.legends_on(&self.settings.lock().unwrap()),
            )),
            menu_bar::SETTINGS if self.confirm_reset => Some(menu_bar::reset_confirm_menu()),
            menu_bar::SETTINGS => Some(match (&self.hotkeys_panel, &self.appearance_panel) {
                (Some(panel), _) => panel.menu(&self.hotkeys),
                (None, Some(panel)) => panel.menu(self.accent),
                (None, None) => menu_bar::settings_menu_with(self.updates.prefs().check_at_startup),
            }),
            menu_bar::HELP => Some(menu_bar::help_menu_with(
                &self.hotkeys,
                self.updates
                    .offer()
                    .map(|_| self.updates.help_label())
                    .as_deref(),
            )),
            _ => None,
        }
    }

    /// Where the open bar menu drops, under its title.
    fn bar_menu_rect(&self, menu: &menu_bar::Menu) -> Option<[f32; 4]> {
        let window = [self.config.width as f32, self.config.height as f32];
        Some(match self.bar_anchor {
            Some(anchor) => menu.drop.rect_near(anchor, window, self.scale),
            None => {
                let title = *menu_bar::bar()
                    .title_rects(0.0, 0.0, self.scale)
                    .get(self.bar.open?)?;
                menu.drop.rect(title, window, self.scale)
            }
        })
    }

    /// The menu bar's title under the pointer.
    fn bar_title_at_pointer(&self) -> Option<usize> {
        menu_bar::bar().hit(0.0, 0.0, self.cursor, self.scale)
    }

    /// Close the bar's menu (a name being typed is kept, as a click elsewhere does in any desktop menu).
    fn close_bar(&mut self) {
        self.bar.close();
        self.reset_bar_menus();
    }

    /// A bar menu closed or another opened: a name being typed is kept, a hotkey being captured dropped, and each
    /// menu opens as it first shows.
    fn reset_bar_menus(&mut self) {
        self.edge_add = None;
        self.bar_anchor = None;
        self.finish_rename(true);
        self.layout_mode = LayoutMode::Show;
        self.hotkeys_panel = None;
        self.appearance_panel = None;
        self.confirm_reset = false;
        self.confirm_reset_all = false;
        self.all_pages = None;
        self.from_tab = false;
        self.saving_page = None;
        self.window.request_redraw();
    }

    /// Ask whether to Reset all: the Layout menu opens on its confirm row (#349).
    fn ask_reset_all(&mut self) {
        self.menu = None;
        self.hover = None;
        self.bar.open = Some(menu_bar::LAYOUT);
        self.reset_bar_menus();
        self.confirm_reset_all = true;
    }

    /// Open the Layout menu on a step of Save all pages or Load all pages (#354).
    fn ask_all_pages(&mut self, step: AllPagesStep) {
        self.menu = None;
        self.hover = None;
        self.bar.open = Some(menu_bar::LAYOUT);
        self.reset_bar_menus();
        self.all_pages = Some(step);
    }

    /// Load all pages: the saved sets, A to Z, with what each holds.
    fn load_all_step() -> AllPagesStep {
        let files = all_pages_list()
            .map(|list| {
                list.names()
                    .into_iter()
                    .map(|name| {
                        let summary = list.all_pages_summary(&name);
                        (name, summary)
                    })
                    .collect()
            })
            .unwrap_or_default();
        AllPagesStep::List(files)
    }

    /// A click in Save all pages or Load all pages, or Enter on its name (#354).
    fn all_pages_action(&mut self, action: AllPagesAction) {
        match action {
            AllPagesAction::SaveCopy => {
                self.close_bar();
                self.save_all_copy();
            }
            AllPagesAction::Load(i) => {
                let Some(AllPagesStep::List(files)) = &self.all_pages else {
                    return;
                };
                let Some(name) = files.get(i).map(|(n, _)| n.clone()) else {
                    return;
                };
                let text = all_pages_list().and_then(|l| l.read(&name).ok());
                self.confirm_load_all(&text.unwrap_or_default(), &name, None);
            }
            AllPagesAction::Browse => {
                self.close_bar();
                if self.file_dialog.is_none() {
                    let chosen = self.file_dialog_for().pick_file();
                    self.await_dialog(FileJob::LoadAllPages, chosen);
                }
            }
            AllPagesAction::ConfirmLoad => {
                if let Some(AllPagesStep::Confirm { file, name, from }) = self.all_pages.take() {
                    self.load_all_pages(&file, &name, from);
                }
                self.close_bar();
            }
            AllPagesAction::Cancel => self.close_bar(),
        }
        self.window.request_redraw();
    }

    /// A click (or Enter) in the name Save all pages asks for (#354), as Save page's (#353): the set into the saved
    /// list under the name typed; a name in the list asks Replace? first.
    fn save_all_named(&mut self, action: SaveNameAction) {
        let Some(AllPagesStep::Naming(save)) = &self.all_pages else {
            return;
        };
        if action == SaveNameAction::Cancel {
            self.close_bar();
            return;
        }
        let name = scopecreep::saved_list::clean_name(&save.text);
        let Some(list) = all_pages_list() else {
            return;
        };
        let notice = match list.save(
            &name,
            &self.all_pages_text(),
            action == SaveNameAction::Replace,
        ) {
            Ok(()) => format!("Saved all pages as '{name}'"),
            Err(SaveRefused::Empty) => return,
            Err(SaveRefused::Exists) => {
                let own = list
                    .names()
                    .into_iter()
                    .find(|n| n.to_lowercase() == name.to_lowercase())
                    .unwrap_or(name);
                if let Some(AllPagesStep::Naming(save)) = self.all_pages.as_mut() {
                    save.replacing = Some(own);
                }
                self.window.request_redraw();
                return;
            }
            Err(e) => {
                tracing::warn!("cannot save all pages as {name}: {e:?}");
                format!("Cannot save '{name}'. Nothing was saved")
            }
        };
        self.layout_notice = Some(notice);
        self.close_bar();
    }

    /// Save all pages' name, the set's suggested name typed.
    fn save_all_step() -> AllPagesStep {
        AllPagesStep::Naming(SaveAs::new(menu_bar::SAVE_ALL_HEADING, ALL_PAGES_NAME))
    }

    /// The pages as they are now, as a ScopeCreep file of all pages.
    fn all_pages_text(&self) -> String {
        let keys = self.displays.keys();
        scopecreep_file::save_all_pages(
            &self.pages.to_text(&as_strs(&keys)),
            &self.settings.lock().unwrap(),
        )
    }

    /// Save a copy of all pages to... (#354): the system's file dialog names the file.
    fn save_all_copy(&mut self) {
        if self.file_dialog.is_some() {
            return;
        }
        let text = self.all_pages_text();
        let chosen = self
            .file_dialog_for()
            .set_file_name(format!("{ALL_PAGES_NAME}.{}", scopecreep_file::EXTENSION))
            .save_file();
        self.await_dialog(FileJob::SaveAllCopy { text }, chosen);
    }

    /// Read `text` (the ScopeCreep file called `name`, from `from` when it is not in the saved list) as all pages:
    /// the Layout menu asks whether it replaces the set, or the notice says why it cannot, nothing changed.
    fn confirm_load_all(&mut self, text: &str, name: &str, from: Option<(PathBuf, String)>) {
        match scopecreep_file::read_all_pages(text) {
            Ok(file) => self.ask_all_pages(AllPagesStep::Confirm {
                file,
                name: name.to_string(),
                from,
            }),
            Err(refused) => {
                self.layout_notice = Some(refused.message());
                self.close_bar();
            }
        }
    }

    /// Load all pages, after the confirm row said so (#354): the user's set is kept as `previous-pages.scopecreep`,
    /// then the file's pages and Panel settings take its place as Reset all's shipped set does. A file from
    /// elsewhere joins the saved list. Nothing changes when the copy cannot be kept.
    fn load_all_pages(
        &mut self,
        file: &scopecreep_file::AllPages,
        name: &str,
        from: Option<(PathBuf, String)>,
    ) {
        if let Err(e) = self.keep_copy_first(Replacing::LoadAllPages) {
            tracing::warn!("cannot keep a copy before Load all pages: {e}");
            self.layout_notice = Some(format!(
                "Cannot keep a copy of your pages as {}. Nothing changed",
                scopecreep::previous_set::PREVIOUS_PAGES
            ));
            return;
        }
        self.replace_set(&file.saved());
        tracing::info!("loaded all pages from {name}");
        let keys = self.displays.keys();
        let notice = file.notice(name, &as_strs(&keys));
        self.layout_notice = Some(match (from, all_pages_list()) {
            (Some((path, text)), Some(list)) => {
                let stem = path
                    .file_stem()
                    .map_or_else(|| name.to_string(), |s| s.to_string_lossy().into_owned());
                match list.add(&scopecreep::saved_list::clean_name(&stem), &text) {
                    Ok(added) if added.new => {
                        format!("{notice}. Added to your saved list as '{}'", added.name)
                    }
                    Ok(added) => {
                        format!("{notice}. It is in your saved list as '{}'", added.name)
                    }
                    Err(e) => {
                        tracing::warn!("cannot add {name} to the saved list: {e}");
                        notice
                    }
                }
            }
            _ => notice,
        });
    }

    /// Reset all, after the confirm row said so (ADR 0041 addendum, #349): the user's pages and Panel settings are
    /// kept as `pages.before-reset` and `panel-settings.before-reset`, then the shipped pages and their settings take
    /// their place as a fresh install has them, page 1 shown, nothing to undo on any page. Hotkeys, accent, update
    /// preferences and the Window size are not touched.
    fn reset_all(&mut self) {
        if let Err(e) = self.keep_copy_first(Replacing::ResetAll) {
            tracing::warn!("cannot keep a copy before Reset all: {e}");
        }
        self.replace_set(&pages::Saved::default());
    }

    /// Keep the user's pages and Panel settings as they are now, before `replacing` replaces them (spec #350): the
    /// one function Reset all and Load all pages both keep their copy with.
    fn keep_copy_first(&self, replacing: Replacing) -> std::io::Result<()> {
        let folder = scopecreep::platform::settings_folder()
            .ok_or_else(|| std::io::Error::other("no settings folder"))?;
        let keys = self.displays.keys();
        keep_copy_first(
            &folder,
            replacing,
            &self.pages.to_text(&as_strs(&keys)),
            &self.settings.lock().unwrap(),
        )
    }

    /// The pages and Panel settings of `saved` in place of the user's, as start-up reads them (#349, #354): page 1
    /// shown, nothing to undo on any page, a drawn chart gone with the old pages.
    fn replace_set(&mut self, saved: &pages::Saved) {
        self.finish_rename(false);
        let (pages, settings) = pages::replace_all(&self.displays, saved);
        self.pages = pages;
        *self.settings.lock().unwrap() = settings;
        self.state_unsaved = false;
        self.menu = None;
        self.full = None;
        self.layout_notice = None;
        self.last_tab_click = None;
        self.page_drag = None;
        self.panels_changed();
    }

    /// Ask whether to reset every Panel's settings: the Settings menu opens on its confirm row (#228).
    fn ask_reset_all_panels(&mut self) {
        self.edge_add = None;
        self.menu = None;
        self.hover = None;
        self.finish_rename(true);
        self.hotkeys_panel = None;
        self.appearance_panel = None;
        self.bar_anchor = None;
        self.layout_mode = LayoutMode::Show;
        self.bar.open = Some(menu_bar::SETTINGS);
        self.confirm_reset = true;
        self.window.request_redraw();
    }

    /// Reset every Panel's settings, on every page, after the confirm row said so (#228). The arrangement, zoom,
    /// Link and the app's preferences are not touched.
    fn reset_all_panels(&mut self) {
        self.settings.lock().unwrap().reset_all_settings();
        self.save_settings();
        self.refresh_menu();
        self.window.request_redraw();
    }

    /// Remember the accent, and draw with it from now on.
    fn save_accent(&self) {
        accent::set_current(self.accent);
        if let Some(path) = accent_file()
            && let Err(e) = accent::save(&path, self.accent)
        {
            tracing::warn!("cannot remember the accent colour: {e}");
        }
    }

    /// Remember the hotkeys.
    fn save_hotkeys(&self) {
        if let Some(path) = hotkeys_file()
            && let Err(e) = scopecreep::settings::save(&path, &self.hotkeys.to_text())
        {
            tracing::warn!("cannot remember the hotkeys: {e}");
        }
    }

    /// Left button with a bar menu open: a click on a title opens or closes its menu, on an entry does what it
    /// says, on the menu's padding, a heading or a greyed entry nothing; anywhere else closes the menu.
    fn bar_click(&mut self) {
        if let Some(title) = self.bar_title_at_pointer() {
            self.bar.click_title(title);
            self.reset_bar_menus();
            return;
        }
        let Some(menu) = self.bar_menu() else {
            return self.close_bar();
        };
        let Some(rect) = self.bar_menu_rect(&menu) else {
            return self.close_bar();
        };
        if !components::contains(rect, self.cursor) {
            return self.close_bar();
        }
        // A click on a swatch of the Appearance panel takes that accent.
        if let Some(panel) = self.appearance_panel.as_mut()
            && let Some((_, n)) = menu.drop.swatch_at(rect, self.cursor, self.scale)
        {
            if panel.click(
                scopecreep::appearance_panel::AppearanceAction::Swatch(n),
                &mut self.accent,
            ) {
                self.save_accent();
            }
            self.window.request_redraw();
            return;
        }
        let action = menu
            .drop
            .hit(rect, self.cursor, self.scale)
            .and_then(|entry| menu.action(entry));
        // Any click in the menu ends a name being typed, keeping it.
        self.finish_rename(true);
        match action {
            Some(MenuAction::Run(Command::AddPanel)) => {
                self.edge_add = None;
                self.layout_mode = LayoutMode::Add;
            }
            Some(MenuAction::Run(Command::ResetAllPanels)) => self.confirm_reset = true,
            Some(MenuAction::Run(Command::ResetAll)) => self.confirm_reset_all = true,
            Some(MenuAction::Run(Command::SaveAllPages)) => {
                self.all_pages = Some(Self::save_all_step());
            }
            Some(MenuAction::Run(Command::LoadAllPages)) => {
                self.all_pages = Some(Self::load_all_step());
            }
            Some(MenuAction::AllPages(action)) => {
                self.all_pages_action(action);
                return;
            }
            Some(MenuAction::ConfirmResetAll) => {
                self.reset_all();
                self.close_bar();
            }
            Some(MenuAction::ConfirmReset) => {
                self.reset_all_panels();
                self.close_bar();
            }
            Some(MenuAction::CancelReset) => self.close_bar(),
            Some(MenuAction::ToggleUpdateCheck) => {
                let on = !self.updates.prefs().check_at_startup;
                self.updates.set_check_at_startup(on);
                if let Some(path) = updates_file()
                    && let Err(e) = self.updates.prefs().save(&path)
                {
                    tracing::warn!("cannot remember the update setting: {e}");
                }
                self.close_bar();
            }
            Some(MenuAction::Run(command)) => {
                self.run(command);
                self.close_bar();
            }
            Some(MenuAction::Add(offered)) => {
                let (panel, made) = self.instance_to_add(offered);
                self.add_panel(panel);
                if made {
                    self.panels_changed();
                }
                self.close_bar();
            }
            Some(MenuAction::Mode(mode)) => {
                self.all_pages = None;
                self.layout_mode = mode;
            }
            Some(MenuAction::Page(page)) => {
                self.close_bar();
                self.go_to_page(page);
            }
            Some(MenuAction::NewPage(template)) => {
                self.close_bar();
                self.new_page(template);
            }
            Some(MenuAction::RenamePage) => {
                self.close_bar();
                self.renaming = PageRename::start(&self.pages, self.pages.current());
            }
            Some(MenuAction::SavePage) => {
                let page = self.pages.current();
                let name = self.pages.name(page).unwrap_or_default().to_string();
                self.saving_page = Some((page, SaveAs::new("Save page as", &name)));
            }
            Some(MenuAction::SavePageCopy) => {
                self.close_bar();
                self.save_page_copy(self.pages.current());
            }
            Some(MenuAction::SaveName(action)) if self.all_pages.is_some() => {
                self.save_all_named(action);
            }
            Some(MenuAction::SaveName(action)) => self.save_page_named(action),
            Some(MenuAction::OpenHotkeys) => self.hotkeys_panel = Some(HotkeysPanel::default()),
            Some(MenuAction::OpenAppearance) => {
                self.appearance_panel = Some(AppearancePanel::default());
            }
            Some(MenuAction::Appearance(action)) => {
                if let Some(panel) = self.appearance_panel.as_mut()
                    && panel.click(action, &mut self.accent)
                {
                    self.save_accent();
                }
            }
            Some(MenuAction::Hotkeys(action)) => {
                if let Some(panel) = self.hotkeys_panel.as_mut()
                    && panel.click(action, &mut self.hotkeys)
                {
                    self.save_hotkeys();
                }
            }
            None => {}
        }
        self.window.request_redraw();
    }

    fn close_menu(&mut self) {
        self.menu = None;
        self.window.request_redraw();
    }

    /// End a rename being typed: keep the name (`accept`) or drop it.
    fn finish_rename(&mut self, accept: bool) {
        if let Some(rename) = self.renaming.take()
            && accept
            && rename.accept(&mut self.pages)
        {
            self.save_grid();
        }
    }

    /// Show page `page` (its number key, a tab or the Layout menu): its own tree, focus and undo; only its Panels
    /// measure and draw.
    fn go_to_page(&mut self, page: usize) {
        if self.pages.go(page) {
            self.full = None;
            self.panels_changed();
        }
    }

    /// Which Panels a page other than the shown one holds, by Panel.
    fn held_elsewhere(&self) -> Vec<bool> {
        (0..self.displays.len())
            .map(|p| self.pages.holds_elsewhere(p))
            .collect()
    }

    /// The default layout's Panels, each its own: a first instance another page holds is not shared, a new
    /// instance of that display is made for this page.
    fn default_tree(&self) -> LayoutTree {
        let held = self.held_elsewhere();
        pages::default_tree(&self.displays, |p| held.get(p).copied().unwrap_or(false))
    }

    /// A new page from a template, shown (ADR 0041). Past the limit nothing is made and a notice says so.
    fn new_page(&mut self, template: Template) {
        // Past the limit, before any display is made for the page: a refused page leaves nothing behind.
        if self.pages.is_full() {
            self.layout_notice = Some(format!(
                "A Window holds at most {} pages.",
                pages::MAX_PAGES
            ));
            self.window.request_redraw();
            return;
        }
        let made = match template {
            Template::Empty => self.pages.new_empty(self.displays.len()),
            Template::AllPanels => {
                // Each Panel its own: the display's first instance unless another page holds it, then a new one.
                let keys = self.displays.keys();
                let names = self.displays.names();
                let panels: Vec<usize> = page_templates::all_panels_displays(&names)
                    .iter()
                    .filter_map(|d| {
                        let first = (0..keys.len()).find(|&i| keys[i] == *d && names[i] == *d)?;
                        if self.pages.holds_elsewhere(first) {
                            self.displays.make_named(d).or(Some(first))
                        } else {
                            Some(first)
                        }
                    })
                    .collect();
                let items = self.displays.items();
                let aspect = auto_resize::aspect_of(self.texts.lock().unwrap().frame);
                let (area, gap, scale) = (self.grid_area, self.grid_gap, self.scale);
                let tree =
                    page_templates::all_panels_tree(&panels, &items, aspect, area, gap, scale);
                self.pages.new_named(page_templates::ALL_PANELS, tree)
            }
            Template::Saved(i) => {
                let names = saved_page_names();
                let notice = match (saved_pages(), names.get(i)) {
                    (Some(list), Some(name)) => match list.read(name) {
                        Ok(text) => self.load_page_text(&text, name).0,
                        Err(_) => format!("Cannot read '{name}'. Nothing changed"),
                    },
                    _ => "That saved page is gone. Nothing changed".to_string(),
                };
                self.layout_notice = Some(notice);
                self.window.request_redraw();
                return;
            }
            Template::Browse => {
                self.browse_page_file();
                return;
            }
            Template::Page(page) => {
                // The Duplicate page operation on page `page`: each Panel and its settings copied (Chart mode
                // and Link are remembered per Panel, so they come with them).
                let mut settings = self.settings.lock().unwrap();
                let displays = &self.displays;
                self.pages.copy_page(page, |panel| {
                    let Some(copy) = displays.duplicate(panel) else {
                        return panel;
                    };
                    settings.copy_panel(&displays.key(panel), &displays.key(copy));
                    copy
                })
            }
        };
        if made {
            self.full = None;
            self.layout_notice = None;
            self.panels_changed();
        } else {
            self.layout_notice = Some(format!(
                "A Window holds at most {} pages.",
                pages::MAX_PAGES
            ));
            self.window.request_redraw();
        }
    }

    /// Move page `from` to index `to` in the Page bar (a drag dropped, or Move page left and right): the shown page
    /// stays the shown page and the order is remembered. Not a step of any page's layout undo (ADR 0041 has undo
    /// per page layout only).
    fn move_page(&mut self, from: usize, to: usize) {
        if self.pages.move_page(from, to) {
            self.last_tab_click = None;
            self.save_grid();
            self.window.request_redraw();
        }
    }

    /// Delete the current page (never the last); the Panels only it held are forgotten.
    fn delete_page(&mut self) {
        if self.pages.delete(self.pages.current()) {
            self.full = None;
            self.panels_changed();
        }
    }

    /// The Page bar as it reads now.
    fn page_bar(&self) -> PageBar {
        PageBar {
            names: self.pages.names(),
            current: self.pages.current(),
            rename: self.renaming.clone(),
        }
    }

    /// The Page bar's part under the pointer.
    fn page_bar_hit(&self) -> Option<BarPart> {
        self.page_bar().hit(
            page_bar::top(self.scale),
            self.config.width as f32,
            self.cursor,
            self.scale,
        )
    }

    /// Where the menu a click on `part` opens drops from.
    fn bar_anchor_of(&self, part: BarPart) -> Option<[f32; 4]> {
        self.page_bar().anchor(
            part,
            page_bar::top(self.scale),
            self.config.width as f32,
            self.scale,
        )
    }

    /// A click on the Page bar: a tab goes to its page (a second click on it soon after renames it in place), **+**
    /// offers New page from, Add panel opens the Add list.
    fn page_bar_click(&mut self, part: BarPart) {
        self.menu = None;
        self.hover = None;
        match part {
            BarPart::Tab(page) => {
                let double = self.last_tab_click.is_some_and(|(p, at)| {
                    p == page && at.elapsed() < std::time::Duration::from_millis(400)
                });
                if double {
                    self.last_tab_click = None;
                    self.go_to_page(page);
                    self.renaming = PageRename::start(&self.pages, page);
                } else {
                    self.last_tab_click = Some((page, std::time::Instant::now()));
                    self.go_to_page(page);
                    self.page_drag = Some(PageDrag::new(page, self.cursor));
                }
            }
            BarPart::Plus => {
                self.bar.open = Some(menu_bar::LAYOUT);
                self.reset_bar_menus();
                self.layout_mode = LayoutMode::NewFrom;
                self.bar_anchor = self.bar_anchor_of(part);
            }
            BarPart::AddPanel => {
                self.open_add_list();
                self.bar_anchor = self.bar_anchor_of(part);
            }
            BarPart::AutoResize => self.run(Command::AutoResize),
            BarPart::AutoLayout => self.run(Command::AutoLayout),
        }
        self.window.request_redraw();
    }

    /// A key: a hotkey does its command (the defaults are in `commands.rs`, such as the keys 1 to 9 going to a page);
    /// while a name is being typed, the keys type it. winit gives keys
    /// only to the focused window, so the app never takes keys from Resolve.
    fn key(&mut self, event: &winit::event::KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let pressed = match event.physical_key {
            PhysicalKey::Code(code) => Key::from_code(code).and_then(|key| {
                Hotkey::from_held(key, self.modifiers, scopecreep::platform::PRIMARY_IS_CMD)
            }),
            _ => None,
        };
        // The Report a problem preview takes every key while it is open: Escape closes it, the keys type the
        // sentence.
        if let Some(report) = self.report.as_mut() {
            match &event.logical_key {
                LogicalKey::Named(NamedKey::Escape) => self.report = None,
                LogicalKey::Named(NamedKey::Backspace) => report.backspace(),
                _ => {
                    if let Some(text) = event.text.as_ref() {
                        report.type_text(text);
                    }
                }
            }
            self.window.request_redraw();
            return;
        }
        // The Update dialog takes every key while it is open: Escape is Later.
        if let Some((dialog, _)) = &self.update_dialog {
            if dialog.key(event.logical_key == LogicalKey::Named(NamedKey::Escape)) {
                self.update_dialog = None;
                self.window.request_redraw();
            }
            return;
        }
        // The About popover takes every key while it is open: Escape closes it, nothing reaches the app behind it.
        if let Some(about) = &self.about {
            if about.key(event.logical_key == LogicalKey::Named(NamedKey::Escape)) {
                self.about = None;
                self.window.request_redraw();
            }
            return;
        }
        // The Hotkeys panel's key-capture field takes every combination (a modifier alone waits for its key).
        if let Some(panel) = self.hotkeys_panel.as_mut().filter(|p| p.takes_keys()) {
            if let Some(pressed) = pressed {
                if panel.key(pressed, &mut self.hotkeys) {
                    self.save_hotkeys();
                }
                self.window.request_redraw();
            }
            return;
        }
        // The Appearance panel's hex box takes the keys while a hex is typed.
        if self
            .appearance_panel
            .as_ref()
            .is_some_and(AppearancePanel::takes_keys)
        {
            let mut changed = false;
            if let Some(panel) = self.appearance_panel.as_mut() {
                match &event.logical_key {
                    LogicalKey::Named(NamedKey::Enter) => changed = panel.accept(&mut self.accent),
                    LogicalKey::Named(NamedKey::Escape) => panel.cancel(),
                    LogicalKey::Named(NamedKey::Backspace) => panel.backspace(),
                    _ => {
                        if let Some(text) = event.text.as_ref() {
                            panel.type_text(text);
                        }
                    }
                }
            }
            if changed {
                self.save_accent();
            }
            self.window.request_redraw();
            return;
        }
        // Save all pages' name takes the keys as Save page's does (#354): Enter saves (or, at Replace?, cancels).
        if let Some(AllPagesStep::Naming(save)) = self.all_pages.as_mut() {
            match &event.logical_key {
                LogicalKey::Named(NamedKey::Enter) => {
                    let action = save.enter_takes();
                    self.save_all_named(action);
                }
                LogicalKey::Named(NamedKey::Escape) => self.close_bar(),
                LogicalKey::Named(NamedKey::Backspace) => save.backspace(),
                _ => {
                    if let Some(text) = event.text.as_ref() {
                        save.type_text(text);
                    }
                }
            }
            self.window.request_redraw();
            return;
        }
        // The name Save page... asks for takes the keys (#353): Enter saves (or, at Replace?, cancels).
        if let Some((_, save)) = self.saving_page.as_mut() {
            match &event.logical_key {
                LogicalKey::Named(NamedKey::Enter) => {
                    let action = save.enter_takes();
                    self.save_page_named(action);
                }
                LogicalKey::Named(NamedKey::Escape) => self.close_bar(),
                LogicalKey::Named(NamedKey::Backspace) => save.backspace(),
                _ => {
                    if let Some(text) = event.text.as_ref() {
                        save.type_text(text);
                    }
                }
            }
            self.window.request_redraw();
            return;
        }
        if self.renaming.is_some() {
            match &event.logical_key {
                LogicalKey::Named(NamedKey::Enter) => self.finish_rename(true),
                LogicalKey::Named(NamedKey::Escape) => self.renaming = None,
                LogicalKey::Named(NamedKey::Backspace) => {
                    if let Some(r) = self.renaming.as_mut() {
                        r.backspace();
                    }
                }
                _ => {
                    if let (Some(r), Some(text)) = (self.renaming.as_mut(), event.text.as_ref()) {
                        r.type_text(text);
                    }
                }
            }
            self.window.request_redraw();
            return;
        }
        // A name being typed in the popover takes the keys (#352): Enter takes it, Escape drops it.
        if self
            .menu
            .as_ref()
            .is_some_and(|(m, _)| m.naming().is_some())
        {
            match &event.logical_key {
                LogicalKey::Named(NamedKey::Enter) => self.finish_naming(),
                LogicalKey::Named(NamedKey::Escape) => self.drop_naming(),
                LogicalKey::Named(NamedKey::Backspace) => {
                    if let Some((menu, _)) = self.menu.as_mut() {
                        menu.name_backspace();
                    }
                }
                _ => {
                    if let (Some((menu, _)), Some(text)) = (self.menu.as_mut(), event.text.as_ref())
                    {
                        menu.type_name(text);
                    }
                }
            }
            self.window.request_redraw();
            return;
        }
        // A popover's confirm row has the focus on Cancel: Enter takes it (#352).
        if event.logical_key == LogicalKey::Named(NamedKey::Enter)
            && let Some(cancel) = self.menu.as_ref().and_then(|(m, _)| m.enter_takes())
        {
            let panel = self.menu.as_ref().map_or(0, |(m, _)| m.panel);
            self.panel_action(panel, cancel);
            return;
        }
        // A value box being typed into takes the keys (Escape cancels it, it does not close the popover).
        if self
            .menu
            .as_ref()
            .is_some_and(|(m, _)| m.editing().is_some())
        {
            let big = self.modifiers.shift_key();
            let key = match &event.logical_key {
                LogicalKey::Named(NamedKey::Enter) => Some(EditKey::Enter),
                LogicalKey::Named(NamedKey::Escape) => Some(EditKey::Escape),
                LogicalKey::Named(NamedKey::Backspace) => Some(EditKey::Backspace),
                LogicalKey::Named(NamedKey::ArrowUp) => Some(EditKey::Up(big)),
                LogicalKey::Named(NamedKey::ArrowDown) => Some(EditKey::Down(big)),
                _ => None,
            };
            let typed: Vec<EditKey> = match key {
                Some(k) => vec![k],
                None => event
                    .text
                    .as_ref()
                    .map(|t| t.chars().map(EditKey::Char).collect())
                    .unwrap_or_default(),
            };
            for k in typed {
                let change = self.menu.as_mut().and_then(|(m, _)| m.key(k));
                if let Some(change) = change {
                    let panel = self.menu.as_ref().map_or(0, |(m, _)| m.panel);
                    self.apply_change(panel, change);
                }
            }
            self.window.request_redraw();
            return;
        }
        // A confirm row's focus is on Cancel: Enter takes it (#228, #349).
        if (self.confirm_reset
            || self.confirm_reset_all
            || matches!(self.all_pages, Some(AllPagesStep::Confirm { .. })))
            && event.logical_key == LogicalKey::Named(NamedKey::Enter)
        {
            self.close_bar();
            return;
        }
        if event.logical_key == LogicalKey::Named(NamedKey::Escape) {
            if self.page_drag.take().is_some_and(|d| d.is_live()) {
                // Escape cancels a tab being dragged: the pages are as they were.
                self.window.request_redraw();
            } else if self.panel_drag.take().is_some() {
                // Escape cancels a drag: the layout is as it was.
                self.panel_drag_live = false;
                self.window.set_cursor(CursorIcon::Default);
                self.window.request_redraw();
            } else if self.bar.open.is_some() {
                self.close_bar();
            } else if self.menu.is_some() {
                self.close_menu();
            } else if self.full.take().is_some() {
                self.window.request_redraw();
            }
            return;
        }
        if let Some(command) = pressed.and_then(|h| self.hotkeys.command_for(h)) {
            self.run(command);
        }
    }

    /// The Update dialog is due (a check found a newer Release, or the Help entry asked): open it.
    fn show_update_dialog(&mut self) {
        if let Some(offer) = self.updates.take_dialog() {
            // Nothing stays live behind the dialog: close the bar menu, the Panel's popover and a name being typed.
            self.bar.open = None;
            self.menu = None;
            self.hover = None;
            self.finish_rename(false);
            self.reset_bar_menus();
            let dialog = UpdateDialog::new(&offer.version, self.updates.running());
            self.update_dialog = Some((dialog, offer));
            self.window.request_redraw();
        }
    }

    /// Help > Report a problem…: open the preview, built from this machine and the log so far. Nothing live stays
    /// behind it, as with the Update dialog.
    fn open_report(&mut self) {
        let (machine, log) = self.report_inputs();
        self.show_report(ReportPreview::new(Build::current(), machine, log));
    }

    /// Open the preview over the Window, with every menu and popover behind it closed.
    fn show_report(&mut self, preview: ReportPreview) {
        self.report = Some(preview);
        self.bar.open = None;
        self.menu = None;
        self.hover = None;
        self.finish_rename(false);
        self.reset_bar_menus();
        self.window.request_redraw();
    }

    /// A click on the crash strip: Report opens the preview with the backtrace, Dismiss closes the strip. Returns
    /// whether the click was the strip's (off it, the Window behind takes it).
    fn crash_strip_click(&mut self) -> bool {
        let Some(strip) = self.crash_strip.as_ref() else {
            return false;
        };
        let scale = self.window.scale_factor() as f32;
        let size = self.window.inner_size();
        let window = [size.width as f32, size.height as f32];
        let Some(hit) = strip.hit(window, self.cursor, scale) else {
            return false;
        };
        match hit {
            StripHit::Report => {
                let crash = strip.crash.clone();
                self.crash_strip = None;
                let (machine, log) = self.report_inputs();
                self.show_report(ReportPreview::for_crash(
                    Build::current(),
                    machine,
                    log,
                    &crash,
                ));
            }
            StripHit::Dismiss => self.crash_strip = None,
            StripHit::Inside => {}
        }
        self.window.request_redraw();
        true
    }

    /// The machine and the log so far, for a report.
    fn report_inputs(&self) -> (scopecreep::report::Machine, String) {
        let sender = self.texts.lock().unwrap().sender.clone();
        let mut machine = scopecreep::machine::describe(
            &self.gpu,
            if sender.is_empty() {
                "not connected"
            } else {
                &sender
            },
        );
        machine
            .extra
            .extend(self.diagnostics.lock().unwrap().iter().cloned());
        machine
            .extra
            .push(("Update check".to_string(), self.updates.status()));
        let (mut log, sender_log) = scopecreep::platform::log_folder()
            .map(|dir| {
                (
                    scopecreep::log::read(&dir),
                    scopecreep::sender_log::read(&dir),
                )
            })
            .unwrap_or_default();
        machine
            .extra
            .extend(scopecreep::sender_log::rows(&sender_log));
        log.push_str(&sender_log);
        (machine, log)
    }

    /// A click with the Report a problem preview open: Open on GitHub opens the filled-in issue (the whole text
    /// goes on the clipboard first when it is too long for a link), Copy text copies it, and Close or a click
    /// outside closes it.
    fn report_click(&mut self) {
        let Some(preview) = self.report.as_mut() else {
            return;
        };
        let size = self.window.inner_size();
        let window = [size.width as f32, size.height as f32];
        let scale = self.window.scale_factor() as f32;
        match preview.hit(window, self.cursor, scale) {
            ReportHit::OpenOnGithub => {
                let report = preview.report();
                match &report.clipboard {
                    Some(text) => {
                        preview.notice = Some(
                            match scopecreep::platform::copy_to_clipboard(text) {
                                Ok(()) => {
                                    "The whole text is on the clipboard: paste it into the issue."
                                        .to_string()
                                }
                                Err(e) => {
                                    tracing::warn!("cannot copy the report: {e}");
                                    "The clipboard is not available here. Use Copy text from a terminal, or write the details in the issue.".to_string()
                                }
                            },
                        );
                    }
                    None => preview.notice = None,
                }
                links::open_in_browser(&report.url);
            }
            ReportHit::CopyText => {
                let text = preview.report().text;
                preview.notice = Some(match scopecreep::platform::copy_to_clipboard(&text) {
                    Ok(()) => "Copied to the clipboard.".to_string(),
                    Err(e) => {
                        tracing::warn!("cannot copy the report: {e}");
                        "The clipboard is not available here.".to_string()
                    }
                });
            }
            ReportHit::SaveFrame => {
                // The next draw leaves the preview out, writes the still and puts the preview back.
                self.still_pending = true;
            }
            ReportHit::ShowLogFolder => {
                preview.notice = Some(match scopecreep::platform::log_folder() {
                    Some(dir) if scopecreep::platform::reveal(&dir) => {
                        "Opened the log folder.".to_string()
                    }
                    _ => "The log folder could not be opened.".to_string(),
                });
            }
            ReportHit::Close | ReportHit::Outside => self.report = None,
            ReportHit::Inside => {}
        }
        self.window.request_redraw();
    }

    /// A click with the Update dialog open: What's new and Update open the Release's page. Update installs in place
    /// where the platform can (Windows and macOS; the app quits once the Installer is open) and opens the page elsewhere. Skip remembers the version, and Later or a click outside closes it.
    fn update_dialog_click(&mut self) {
        let Some((dialog, offer)) = self.update_dialog.as_ref() else {
            return;
        };
        let scale = self.window.scale_factor() as f32;
        let size = self.window.inner_size();
        let window = [size.width as f32, size.height as f32];
        let hit = dialog.hit(window, self.cursor, scale);
        let page = offer.release_url.clone();
        match hit {
            UpdateHit::WhatsNew => links::open_in_browser(&page),
            UpdateHit::Update => {
                let platform = Platform::current();
                if !platform.installs_in_place() {
                    links::open_in_browser(&page);
                } else if let Some((_, _, version)) = &self.installing {
                    self.layout_notice =
                        Some(format!("ScopeCreep {version} is already downloading."));
                } else {
                    // Download, check and open the Installer on a thread of its own: the Window and the Feed go
                    // on. The answer arrives as a Wake (see `user_event`).
                    let (offer, running) = (offer.clone(), self.updates.running().to_string());
                    let version = offer.version.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(updates::install_for_real(&offer, platform, &running));
                        let _ = proxy.send_event(Wake);
                    });
                    self.installing = Some((rx, page, version));
                }
                self.update_dialog = None;
            }
            UpdateHit::Skip => {
                self.updates.skip();
                if let Some(path) = updates_file()
                    && let Err(e) = self.updates.prefs().save(&path)
                {
                    tracing::warn!("cannot remember the skipped version: {e}");
                }
                self.update_dialog = None;
            }
            UpdateHit::Later => self.update_dialog = None,
            UpdateHit::Inside => {}
        }
        self.window.request_redraw();
    }

    /// A click with the About popover open: a link runs its Command, the close control or a click outside closes
    /// it, a click on the popover itself stays in it.
    fn about_click(&mut self) {
        let Some(about) = self.about.as_ref() else {
            return;
        };
        let window = [self.config.width as f32, self.config.height as f32];
        let scale = self.scale;
        match about.hit(window, self.cursor, scale) {
            AboutHit::Link(command) => self.run(command),
            AboutHit::Close | AboutHit::Outside => self.about = None,
            AboutHit::Inside => {}
        }
        self.window.request_redraw();
    }

    /// Do a command, from its hotkey or its menu entry.
    fn run(&mut self, command: Command) {
        // Showing a page, the default layout or an undone one brings the grid back.
        if matches!(
            command,
            Command::DefaultLayout | Command::GoToPage(_) | Command::UndoLayout
        ) {
            self.full = None;
        }
        self.layout_notice = None;
        // The update entry opens the newer Release's page, or checks first and then opens a page (#245).
        if command == Command::CheckForUpdates {
            let wake = self.proxy.clone();
            let url = self.updates.help_click(
                || updates::fetch_releases(&Build::current().version),
                move || {
                    let _ = wake.send_event(Wake);
                },
            );
            if let Some(url) = url {
                links::open_in_browser(&url);
            }
            self.show_update_dialog();
            return;
        }
        // A link is a page in the browser: nothing in the Window changes, and a failure to open only logs.
        if let Some(url) = links::address(command) {
            links::open_in_browser(&url);
            return;
        }
        match command {
            Command::AddPanel => {
                self.open_add_list();
                return;
            }
            Command::ResetAllPanels => {
                self.ask_reset_all_panels();
                return;
            }
            Command::ResetAll => {
                self.ask_reset_all();
                return;
            }
            Command::SaveAllPages => {
                self.ask_all_pages(Self::save_all_step());
                return;
            }
            Command::LoadAllPages => {
                self.ask_all_pages(Self::load_all_step());
                return;
            }
            Command::ClosePanel => {
                if let Some(panel) = self.pages.tree().focused() {
                    self.close_panel(panel);
                }
                return;
            }
            Command::FillWindow => {
                self.full = match self.full {
                    Some(_) => None,
                    None => self
                        .cells
                        .iter()
                        .position(|c| Menu::contains(*c, self.cursor)),
                };
                self.window.request_redraw();
                return;
            }
            Command::DefaultLayout => {
                let tree = self.default_tree();
                self.pages.change(|g| *g = tree);
            }
            Command::GoToPage(page) => {
                self.go_to_page(page);
                return;
            }
            Command::NewPage => {
                self.new_page(Template::Empty);
                return;
            }
            Command::DuplicatePage => {
                self.new_page(Template::Page(self.pages.current()));
                return;
            }
            Command::DeletePage => {
                self.delete_page();
                return;
            }
            Command::MovePageLeft | Command::MovePageRight => {
                let current = self.pages.current();
                let to = if command == Command::MovePageLeft {
                    current.checked_sub(1)
                } else {
                    Some(current + 1)
                };
                if let Some(to) = to {
                    self.move_page(current, to);
                }
                return;
            }
            Command::UndoLayout => {
                self.pages.undo();
            }
            Command::AutoLayout => {
                // The current page only, once, for the footage on screen (16:9 with no Feed): one undo step. With
                // no arrangement that fits, the page stays as it was and a notice names the least size.
                let items = self.displays.items();
                let aspect = auto_resize::aspect_of(self.texts.lock().unwrap().frame);
                let (area, gap, scale) = (self.grid_area, self.grid_gap, self.scale);
                let mut result = Ok(());
                self.pages
                    .change(|g| result = g.auto_layout(&items, aspect, area, gap, scale));
                self.layout_notice = result.err().map(|no_fit| no_fit.notice());
            }
            Command::AutoResize => {
                // The current page only, once, for the footage on screen (16:9 with no Feed): one undo step.
                let shapes = self.displays.shapes();
                let aspect = auto_resize::aspect_of(self.texts.lock().unwrap().frame);
                let (area, gap, scale) = (self.grid_area, self.grid_gap, self.scale);
                self.pages
                    .change(|g| g.auto_resize(&shapes, aspect, area, gap, scale));
            }
            Command::ZoomFit => {
                // The Panel under the pointer; over a Scope, or off the Panels, nothing.
                if let Some(panel) = self
                    .contents
                    .iter()
                    .position(|c| Menu::contains(*c, self.cursor))
                    && self
                        .displays
                        .toggle_fit(panel, self.contents[panel], self.scale)
                {
                    self.window.request_redraw();
                }
                return;
            }
            Command::About => {
                self.about = Some(AboutPopover::new(Build::current()));
                self.window.request_redraw();
                return;
            }
            Command::ReportProblem => {
                self.open_report();
                return;
            }
            // The links went to the browser above.
            Command::Licence
            | Command::Changelog
            | Command::Website
            | Command::CheckForUpdates
            | Command::BuyMeACoffee => return,
            Command::ToggleLegends => {
                self.displays
                    .toggle_legends(&mut self.settings.lock().unwrap());
                self.save_settings();
                self.window.request_redraw();
                return;
            }
        }
        self.panels_changed();
    }

    /// What the Add list offers: each display once, whatever instances there are (ADR 0038, #206).
    fn add_entries(&self) -> Vec<AddEntry> {
        let names = self.displays.names();
        pages::add_offers(&names)
            .into_iter()
            .map(|panel| AddEntry {
                panel,
                name: names[panel].to_string(),
                enabled: true,
            })
            .collect()
    }

    /// The instance an Add of the display `offered` stands for puts on the page: one no page holds, else a new one.
    /// Returns it and whether it was made now.
    fn instance_to_add(&self, offered: usize) -> (usize, bool) {
        let names = self.displays.names();
        match pages::instance_to_add(&names, offered, |i| self.pages.holds(i)) {
            Some(i) => (i, false),
            None => (
                self.displays.make_named(names[offered]).unwrap_or(offered),
                true,
            ),
        }
    }

    /// Open the Add list, dropped from the Layout title.
    fn open_add_list(&mut self) {
        self.edge_add = None;
        self.menu = None;
        self.hover = None;
        self.finish_rename(true);
        self.hotkeys_panel = None;
        self.bar.open = Some(menu_bar::LAYOUT);
        self.layout_mode = LayoutMode::Add;
        self.window.request_redraw();
    }

    /// Add Panel `panel` beside the focused one, and remember the layout. With no room the layout stays as it was
    /// and a notice names the least size of a Panel.
    fn add_panel(&mut self, panel: usize) {
        self.full = None;
        let (area, gap, min) = (self.grid_area, self.grid_gap, min_panel_size(self.scale));
        let added = match self.edge_add.take() {
            Some((target, edge)) => self
                .pages
                .change(|g| g.add_at_edge(panel, target, edge, area, gap, min)),
            None => self.pages.change(|g| g.add(panel, area, gap, min)),
        };
        self.layout_notice = added.notice();
        self.save_grid();
        self.window.request_redraw();
    }

    /// Close Panel `panel`: its sibling takes the space and everything kept for it is forgotten. The layout is
    /// remembered.
    fn close_panel(&mut self, panel: usize) {
        self.full = None;
        self.layout_notice = None;
        {
            let mut settings = self.settings.lock().unwrap();
            let held = self.held_elsewhere();
            self.pages.change(|g| {
                page_edit::close(&self.displays, g, &mut settings, panel, |p| {
                    held.get(p).copied().unwrap_or(false)
                })
            });
        }
        self.panels_changed();
    }

    /// The space the Panels were last laid out in, for Duplicate's room check.
    fn room(&self) -> Room {
        Room {
            area: self.grid_area,
            gap: self.grid_gap,
            min: min_panel_size(self.scale),
        }
    }

    /// Duplicate Panel `panel` to its right or below, with a copy of its settings: one undo step. With no room the
    /// layout stays as it was and a notice names the least size of a Panel.
    fn duplicate_panel(&mut self, panel: usize, dir: Dir) {
        self.full = None;
        let room = self.room();
        let result = {
            let mut settings = self.settings.lock().unwrap();
            self.pages.change(|g| {
                page_edit::duplicate(&self.displays, g, &mut settings, panel, dir, room)
            })
        };
        match result {
            Ok(_) => {
                self.layout_notice = None;
                self.panels_changed();
            }
            Err(refused) => {
                self.layout_notice = Some(refused.notice());
                self.window.request_redraw();
            }
        }
    }

    /// Replace Panel `panel` with the display called `name`, in its place and size, on that display's defaults: one
    /// undo step.
    fn replace_panel(&mut self, panel: usize, name: &str) {
        self.full = None;
        self.layout_notice = None;
        let replaced = {
            let mut settings = self.settings.lock().unwrap();
            let held = self.held_elsewhere();
            self.pages.change(|g| {
                page_edit::replace(&self.displays, g, &mut settings, panel, name, |p| {
                    held.get(p).copied().unwrap_or(false)
                })
            })
        };
        if replaced.is_some() {
            self.panels_changed();
        }
    }

    /// Remove the further instances that are not on the page any more (closed, replaced, or left off by an undo or
    /// another layout), keeping the undo history's Panel indices right.
    fn sweep_panels(&mut self) {
        let mut settings = self.settings.lock().unwrap();
        self.pages.sweep(&self.displays, &mut settings);
        self.pages.bind_scopes(&self.displays, &mut settings);
        self.pages.show_on(&self.displays);
    }

    /// The Panels changed (made, removed or replaced): whatever the window kept by Panel index is dropped or made
    /// again for the new set, and the layout and settings are remembered.
    fn panels_changed(&mut self) {
        self.sweep_panels();
        let count = self.displays.len();
        while self.panel_texts.len() < count {
            self.panel_texts.push(PanelText {
                label: Text::new(&mut self.font_system),
                tags: Text::new(&mut self.font_system),
                scale: Vec::new(),
            });
        }
        self.panel_texts.truncate(count);
        self.pointer_panel = None;
        self.middle_panel = None;
        self.panel_drag = None;
        self.drag = None;
        self.hover = None;
        self.save_grid();
        self.save_settings();
        self.window.request_redraw();
    }

    fn menu_rect(&self) -> Option<[f32; 4]> {
        let (menu, at) = self.menu.as_ref()?;
        Some(menu.rect(
            *at,
            [self.config.width as f32, self.config.height as f32],
            self.scale,
        ))
    }

    /// Left button while a menu is open: a click on a choice picks it (and remembers it); a click on a heading or
    /// the menu's padding leaves it open; any other click closes it.
    fn menu_click(&mut self) {
        let (Some((menu, _)), Some(rect)) = (self.menu.as_ref(), self.menu_rect()) else {
            return;
        };
        let (panel, cursor, scale) = (menu.panel, self.cursor, self.scale);
        // A press on a slider takes it (the menu stays open while it is dragged), on an arrow steps, on the number
        // types, on a reset icon goes back to the default; the Panel reset puts every setting back.
        let big = self.modifiers.shift_key();
        let pressed = match self.menu.as_mut() {
            Some((menu, _)) => menu.press(rect, cursor, scale, big),
            None => return,
        };
        for change in &pressed.changes {
            self.apply_change(panel, *change);
        }
        if pressed.reset_panel {
            let name = self.displays.key(panel);
            self.settings.lock().unwrap().reset_settings(&name);
            self.save_settings();
            self.refresh_menu();
        }
        if pressed.consumed {
            self.window.request_redraw();
            return;
        }
        let Some((menu, _)) = self.menu.as_ref() else {
            return;
        };
        if menu.close_at(rect, cursor, scale) {
            self.menu = None;
            self.close_panel(panel);
            return;
        }
        // A name being typed: a click on its row stays in it, a click anywhere else drops it and writes nothing.
        if menu.naming().is_some() {
            let on_name = menu
                .row_at(rect, cursor, scale)
                .is_some_and(|r| matches!(menu.rows.get(r), Some(MenuRow::Name { .. })));
            if !on_name {
                self.drop_naming();
                if !Menu::contains(rect, cursor) {
                    self.menu = None;
                }
            }
            self.window.request_redraw();
            return;
        }
        if let Some(action) = menu.panel_action_at(rect, cursor, scale) {
            self.panel_action(panel, action);
            return;
        }
        let choice = menu.choice_at(rect, cursor, scale);
        if let Some((key, value)) = choice {
            self.choose(panel, key, value);
        }
        if choice.is_none() && Menu::contains(rect, cursor) {
            return;
        }
        self.menu = None;
        self.window.request_redraw();
    }

    /// Do what an entry of Panel `panel`'s popover says (a click on it, or Enter on a confirm row's Cancel).
    fn panel_action(&mut self, panel: usize, action: PanelAction) {
        let at = self.menu.as_ref().map_or(self.cursor, |(_, at)| *at);
        match action {
            PanelAction::ReplaceWith => {
                let names = page_edit::replace_choices(&self.displays, panel);
                self.menu = Some((Menu::replace_list(panel, &names), at));
            }
            PanelAction::Back | PanelAction::Cancel(Return::Popover) => {
                self.open_popover(panel, at)
            }
            PanelAction::Load | PanelAction::Cancel(Return::Load) => self.open_load_list(panel, at),
            PanelAction::Save => {
                let display = self.displays.name(panel);
                if let Some((menu, _)) = self.menu.as_mut() {
                    menu.start_naming(NameFor::Save, display);
                }
            }
            PanelAction::SaveCopy => {
                self.menu = None;
                self.save_panel_copy(panel);
            }
            PanelAction::Browse => {
                self.menu = None;
                self.browse_panel_file(panel);
            }
            PanelAction::Saved { name, .. } => {
                self.menu = None;
                self.layout_notice = Some(self.load_saved(panel, &name));
            }
            PanelAction::Rename(name) => {
                self.open_load_list(panel, at);
                if let Some((menu, _)) = self.menu.as_mut() {
                    menu.start_naming(NameFor::Rename(name.clone()), &name);
                }
            }
            PanelAction::Delete(name) => {
                self.menu = Some((Menu::delete_confirm(panel, &name), at));
            }
            PanelAction::ConfirmDelete(name) => {
                if let Some(list) = saved_list(self.displays.name(panel))
                    && let Err(e) = list.delete(&name)
                {
                    tracing::warn!("cannot delete {name}: {e}");
                    self.layout_notice = Some(format!("Cannot delete '{name}'. Nothing changed"));
                }
                self.open_load_list(panel, at);
            }
            PanelAction::ConfirmReplace(name) => {
                self.menu = None;
                self.layout_notice = Some(self.save_to_list(panel, &name, true));
            }
            PanelAction::ShowInFolder => {
                self.menu = None;
                match saved_list(self.displays.name(panel))
                    .map(|l| l.folder().map(Path::to_path_buf))
                {
                    Some(Ok(folder)) => links::open_in_browser(&folder.to_string_lossy()),
                    Some(Err(e)) => tracing::warn!("cannot make the saved list's folder: {e}"),
                    None => {}
                }
            }
            PanelAction::ReplaceBy(name) => {
                self.menu = None;
                self.replace_panel(panel, &name);
            }
            PanelAction::DuplicateRight => {
                self.menu = None;
                self.duplicate_panel(panel, Dir::Row);
            }
            PanelAction::DuplicateBelow => {
                self.menu = None;
                self.duplicate_panel(panel, Dir::Col);
            }
        }
        self.window.request_redraw();
    }

    /// Panel `panel`'s Load list at `at`: its display's saved list, A to Z, each with what it holds for its hover.
    fn open_load_list(&mut self, panel: usize, at: [f32; 2]) {
        let defs = self.displays.setting_defs(panel);
        let files: Vec<(String, String)> = saved_list(self.displays.name(panel))
            .map(|list| {
                list.names()
                    .into_iter()
                    .map(|name| {
                        let summary = list.summary(&name, defs);
                        (name, summary)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.menu = Some((Menu::load_list(panel, &files), at));
    }

    /// Enter on a name being typed: a save writes into the saved list (a name in it asks Replace? first), a rename
    /// renames and goes back to the Load list. No name left keeps the field open.
    fn finish_naming(&mut self) {
        let Some((menu, at)) = self.menu.as_ref() else {
            return;
        };
        let (panel, at) = (menu.panel, *at);
        let Some((purpose, typed)) = menu.naming().map(|(p, t)| (p.clone(), t.to_string())) else {
            return;
        };
        let name = scopecreep::saved_list::clean_name(&typed);
        if name.is_empty() {
            return;
        }
        let Some(list) = saved_list(self.displays.name(panel)) else {
            return;
        };
        match purpose {
            NameFor::Save => {
                // Replace? names the file as the list has it ("Client" for a typed "client").
                let existing = list
                    .names()
                    .into_iter()
                    .find(|n| n.to_lowercase() == name.to_lowercase());
                if let Some(existing) = existing {
                    self.menu = Some((Menu::replace_confirm(panel, &existing), at));
                } else {
                    self.menu = None;
                    self.layout_notice = Some(self.save_to_list(panel, &name, false));
                }
            }
            NameFor::Rename(from) => {
                match list.rename(&from, &name) {
                    Ok(_) => {}
                    Err(SaveRefused::Exists) => {
                        self.layout_notice = Some(format!(
                            "'{name}' is in your saved list already. Nothing changed"
                        ));
                    }
                    Err(e) => {
                        tracing::warn!("cannot rename {from}: {e:?}");
                        self.layout_notice =
                            Some(format!("Cannot rename '{from}'. Nothing changed"));
                    }
                }
                self.open_load_list(panel, at);
            }
        }
    }

    /// Escape on a name being typed (or a click away from it): the row it was asked from comes back, nothing is
    /// written.
    fn drop_naming(&mut self) {
        let Some((menu, at)) = self.menu.as_ref() else {
            return;
        };
        let (panel, at) = (menu.panel, *at);
        match menu.naming().map(|(p, _)| p.clone()) {
            Some(NameFor::Save) => self.open_popover(panel, at),
            Some(NameFor::Rename(_)) => self.open_load_list(panel, at),
            None => {}
        }
    }

    /// Panel `panel`'s settings as they are now into its saved list as `name` (over a file of that name when
    /// `replace`); what the notice says.
    fn save_to_list(&mut self, panel: usize, name: &str, replace: bool) -> String {
        let (key, display) = (self.displays.key(panel), self.displays.name(panel));
        let text = scopecreep_file::save_panel(
            &self.settings.lock().unwrap(),
            &scopecreep_file::PanelTarget {
                key: &key,
                display,
                defs: self.displays.setting_defs(panel),
            },
        );
        let Some(list) = saved_list(display) else {
            return format!("Cannot save '{name}'. Nothing was saved");
        };
        match list.save(name, &text, replace) {
            Ok(()) => format!("Saved {display} settings as '{name}'"),
            Err(SaveRefused::Exists) => {
                format!("'{name}' is in your saved list already. Nothing was saved")
            }
            Err(e) => {
                tracing::warn!("cannot save {name} into the saved list: {e:?}");
                format!("Cannot save '{name}'. Nothing was saved")
            }
        }
    }

    /// A click on a saved file of Panel `panel`'s Load list: its settings onto the Panel; what the notice says.
    fn load_saved(&mut self, panel: usize, name: &str) -> String {
        let key = self.displays.key(panel);
        match saved_list(self.displays.name(panel)).map(|l| l.read(name)) {
            Some(Ok(text)) => self.load_panel_text(&key, &text, name),
            _ => format!("Cannot read '{name}'. Nothing changed"),
        }
    }

    /// The system's file dialog for ScopeCreep files, over the Window, in the folder last used.
    fn file_dialog_for(&self) -> rfd::AsyncFileDialog {
        let dialog = rfd::AsyncFileDialog::new()
            .add_filter("ScopeCreep file", &[scopecreep_file::EXTENSION])
            .set_parent(&*self.window);
        let folder = last_folder_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .map(|t| PathBuf::from(t.trim()))
            .filter(|f| f.is_dir());
        match folder {
            Some(folder) => dialog.set_directory(folder),
            None => dialog,
        }
    }

    /// Wait for a file dialog on another thread, so the Window keeps drawing; its answer wakes the Window. Only one
    /// is open at a time.
    fn await_dialog(
        &mut self,
        job: FileJob,
        chosen: impl std::future::Future<Output = Option<rfd::FileHandle>> + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let path = pollster::block_on(chosen).map(|h| h.path().to_path_buf());
            let _ = tx.send((job, path));
            let _ = proxy.send_event(Wake);
        });
        self.file_dialog = Some(rx);
    }

    /// Save a copy to... (#351): Panel `panel`'s settings as they are now, to a ScopeCreep file the system's file
    /// dialog names, suggesting the display's name.
    fn save_panel_copy(&mut self, panel: usize) {
        if self.file_dialog.is_some() {
            return;
        }
        let (key, display) = (self.displays.key(panel), self.displays.name(panel));
        let text = scopecreep_file::save_panel(
            &self.settings.lock().unwrap(),
            &scopecreep_file::PanelTarget {
                key: &key,
                display,
                defs: self.displays.setting_defs(panel),
            },
        );
        let chosen = self
            .file_dialog_for()
            .set_file_name(format!("{display}.{}", scopecreep_file::EXTENSION))
            .save_file();
        self.await_dialog(FileJob::SaveCopy { text, display }, chosen);
    }

    /// Load > Browse... (#351): a ScopeCreep file the system's file dialog picks, loaded onto Panel `panel`.
    fn browse_panel_file(&mut self, panel: usize) {
        if self.file_dialog.is_some() {
            return;
        }
        let key = self.displays.key(panel);
        let chosen = self.file_dialog_for().pick_file();
        self.await_dialog(FileJob::LoadPanel { key }, chosen);
    }

    /// The file dialog's answer, once it has one: the file is saved or loaded and the notice says what happened.
    /// Cancelling it does nothing.
    fn poll_file_dialog(&mut self) {
        let Some(answer) = self.file_dialog.as_ref().map(|rx| rx.try_recv()) else {
            return;
        };
        let (job, path) = match answer {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                (FileJob::LoadPanel { key: String::new() }, None)
            }
        };
        self.file_dialog = None;
        let Some(path) = path else {
            tracing::info!("file dialog closed with no file chosen");
            return;
        };
        if let (Some(file), Some(folder)) = (last_folder_file(), path.parent())
            && let Err(e) = scopecreep::settings::save(&file, &folder.to_string_lossy())
        {
            tracing::warn!("cannot remember the file dialog's folder: {e}");
        }
        self.layout_notice = Some(match job {
            FileJob::SaveCopy { text, display } => {
                let path = scopecreep_file::with_extension(&path);
                let name = scopecreep_file::file_name(&path);
                match scopecreep::settings::save(&path, &text) {
                    Ok(()) => format!("Saved {display} settings as {name}"),
                    Err(e) => {
                        tracing::warn!("cannot save {}: {e}", path.display());
                        format!("Cannot save {name}. Nothing was saved")
                    }
                }
            }
            FileJob::LoadPanel { key } => self.load_panel_file(&key, &path),
            FileJob::SavePageCopy { text, page } => {
                let path = scopecreep_file::with_extension(&path);
                let name = scopecreep_file::file_name(&path);
                match scopecreep::settings::save(&path, &text) {
                    Ok(()) => format!("Saved the page '{page}' as {name}"),
                    Err(e) => {
                        tracing::warn!("cannot save {}: {e}", path.display());
                        format!("Cannot save {name}. Nothing was saved")
                    }
                }
            }
            FileJob::SaveAllCopy { text } => {
                let path = scopecreep_file::with_extension(&path);
                let name = scopecreep_file::file_name(&path);
                match scopecreep::settings::save(&path, &text) {
                    Ok(()) => format!("Saved all pages as {name}"),
                    Err(e) => {
                        tracing::warn!("cannot save {}: {e}", path.display());
                        format!("Cannot save {name}. Nothing was saved")
                    }
                }
            }
            FileJob::LoadPage => self.load_page_file(&path),
            FileJob::LoadAllPages => {
                let name = scopecreep_file::file_name(&path);
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        let text = String::from_utf8(bytes).unwrap_or_default();
                        self.confirm_load_all(&text, &name, Some((path.clone(), text.clone())));
                        self.window.request_redraw();
                        return;
                    }
                    Err(e) => {
                        tracing::warn!("cannot read {}: {e}", path.display());
                        format!("Cannot read {name}. Nothing changed")
                    }
                }
            }
        });
        self.window.request_redraw();
    }

    /// Load the ScopeCreep file at `path` (from Browse...) onto the Panel with key `key`, and add it to the
    /// display's saved list (#352); what the notice says.
    fn load_panel_file(&mut self, key: &str, path: &std::path::Path) -> String {
        let name = scopecreep_file::file_name(path);
        let text = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes).unwrap_or_default(),
            Err(e) => {
                tracing::warn!("cannot read {}: {e}", path.display());
                return format!("Cannot read {name}. Nothing changed");
            }
        };
        let (notice, loaded) = self.load_panel_text_as(key, &text, &name);
        if !loaded {
            return notice;
        }
        let Some(panel) = self.displays.keys().iter().position(|k| k == key) else {
            return notice;
        };
        let stem = path
            .file_stem()
            .map_or_else(|| name.clone(), |s| s.to_string_lossy().into_owned());
        let stem = scopecreep::saved_list::clean_name(&stem);
        match saved_list(self.displays.name(panel)).map(|l| l.add(&stem, &text)) {
            Some(Ok(added)) if added.new => {
                format!("{notice}. Added to your saved list as '{}'", added.name)
            }
            Some(Ok(added)) => format!("{notice}. It is in your saved list as '{}'", added.name),
            Some(Err(e)) => {
                tracing::warn!("cannot add {name} to the saved list: {e}");
                notice
            }
            None => notice,
        }
    }

    /// Load ScopeCreep file `text`, called `name` in the notice, onto the Panel with key `key`; what the notice
    /// says.
    fn load_panel_text(&mut self, key: &str, text: &str, name: &str) -> String {
        self.load_panel_text_as(key, text, name).0
    }

    /// As [`Self::load_panel_text`], with whether it loaded.
    fn load_panel_text_as(&mut self, key: &str, text: &str, name: &str) -> (String, bool) {
        let Some(panel) = self.displays.keys().iter().position(|k| k == key) else {
            return ("That Panel was closed. Nothing changed".to_string(), false);
        };
        let loaded = scopecreep_file::load_panel(
            text,
            &mut self.settings.lock().unwrap(),
            &scopecreep_file::PanelTarget {
                key,
                display: self.displays.name(panel),
                defs: self.displays.setting_defs(panel),
            },
            name,
        );
        match loaded {
            Ok(loaded) => {
                tracing::info!("loaded {name} onto {key}");
                self.save_settings();
                self.refresh_menu();
                (loaded.notice(), true)
            }
            Err(refused) => (refused.message(), false),
        }
    }

    /// Page `page` as a ScopeCreep file, with its Panels' settings as they are now (#353).
    fn page_text(&self, page: usize) -> String {
        let names: Vec<String> = self
            .displays
            .names()
            .iter()
            .map(|n| n.to_string())
            .collect();
        scopecreep_file::save_page(
            &self.pages,
            page,
            &self.displays.keys(),
            &names,
            &self.settings.lock().unwrap(),
        )
    }

    /// A click (or Enter) in the name Save page... asks for (#353): the page into the saved pages under the name typed;
    /// a name in the list asks Replace? first.
    fn save_page_named(&mut self, action: SaveNameAction) {
        let Some((page, save)) = self.saving_page.clone() else {
            return;
        };
        if action == SaveNameAction::Cancel {
            self.close_bar();
            return;
        }
        let name = scopecreep::saved_list::clean_name(&save.text);
        let Some(list) = saved_pages() else {
            return;
        };
        let text = self.page_text(page);
        let notice = match list.save(&name, &text, action == SaveNameAction::Replace) {
            Ok(()) => format!(
                "Saved the page '{}' as '{name}'",
                self.pages.name(page).unwrap_or_default()
            ),
            Err(SaveRefused::Empty) => return,
            Err(SaveRefused::Exists) => {
                let own = list
                    .names()
                    .into_iter()
                    .find(|n| n.to_lowercase() == name.to_lowercase())
                    .unwrap_or(name);
                if let Some((_, save)) = self.saving_page.as_mut() {
                    save.replacing = Some(own);
                }
                self.window.request_redraw();
                return;
            }
            Err(e) => {
                tracing::warn!("cannot save {name} into the saved pages: {e:?}");
                format!("Cannot save '{name}'. Nothing was saved")
            }
        };
        self.layout_notice = Some(notice);
        self.close_bar();
    }

    /// Save a copy of page to... (#353): page `page` to a ScopeCreep file the system's file dialog names, suggesting
    /// the page's name.
    fn save_page_copy(&mut self, page: usize) {
        if self.file_dialog.is_some() {
            return;
        }
        let text = self.page_text(page);
        let name = self.pages.name(page).unwrap_or_default().to_string();
        let file = scopecreep::saved_list::clean_name(&name);
        let chosen = self
            .file_dialog_for()
            .set_file_name(format!("{file}.{}", scopecreep_file::EXTENSION))
            .save_file();
        self.await_dialog(FileJob::SavePageCopy { text, page: name }, chosen);
    }

    /// New page from > Browse... (#353): a page file the system's file dialog picks, loaded as a new page.
    fn browse_page_file(&mut self) {
        if self.file_dialog.is_some() {
            return;
        }
        let chosen = self.file_dialog_for().pick_file();
        self.await_dialog(FileJob::LoadPage, chosen);
    }

    /// Load the page file at `path` (from Browse...) as a new page, and add it to the saved pages; what the notice
    /// says.
    fn load_page_file(&mut self, path: &std::path::Path) -> String {
        let name = scopecreep_file::file_name(path);
        let text = match std::fs::read(path) {
            Ok(bytes) => String::from_utf8(bytes).unwrap_or_default(),
            Err(e) => {
                tracing::warn!("cannot read {}: {e}", path.display());
                return format!("Cannot read {name}. Nothing changed");
            }
        };
        let (notice, loaded) = self.load_page_text(&text, &name);
        if !loaded {
            return notice;
        }
        let stem = path
            .file_stem()
            .map_or_else(|| name.clone(), |s| s.to_string_lossy().into_owned());
        let stem = scopecreep::saved_list::clean_name(&stem);
        match saved_pages().map(|l| l.add(&stem, &text)) {
            Some(Ok(added)) if added.new => {
                format!("{notice}. Added to your saved pages as '{}'", added.name)
            }
            Some(Ok(added)) => format!("{notice}. It is in your saved pages as '{}'", added.name),
            Some(Err(e)) => {
                tracing::warn!("cannot add {name} to the saved pages: {e}");
                notice
            }
            None => notice,
        }
    }

    /// Load page file `text`, called `name` in the notice, as a new page at the end, shown (#353); what the notice
    /// says, and whether it loaded.
    fn load_page_text(&mut self, text: &str, name: &str) -> (String, bool) {
        let loaded = scopecreep_file::load_page(
            text,
            &mut self.pages,
            &mut self.settings.lock().unwrap(),
            &mut DisplayInstances(&self.displays),
            name,
        );
        match loaded {
            Ok(loaded) => {
                tracing::info!("loaded page {name} as {}", loaded.page);
                self.full = None;
                self.panels_changed();
                (loaded.notice(), true)
            }
            Err(refused) => (refused.message(), false),
        }
    }

    /// Write the Panel settings to their file. The text is made under the lock and written after it is let go, so
    /// the Feed thread never waits for the disk.
    fn save_settings(&self) {
        let Some(path) = settings_file() else { return };
        let text = self.settings.lock().unwrap().to_text();
        if let Err(e) = scopecreep::settings::save(&path, &text) {
            tracing::warn!("cannot remember the Panel settings: {e}");
        }
    }

    /// Give a display the pointer: what it asks to remember is kept with the Panel settings (and written to the
    /// file once the movement is done), and the window draws again. Returns whether the display took the event.
    fn display_pointer(&mut self, panel: usize, event: Pointer) -> bool {
        let Some(area) = self.contents.get(panel).copied() else {
            return false;
        };
        let result = self.displays.pointer(panel, area, self.scale, event);
        if result.used {
            let name = self.displays.key(panel);
            {
                let mut settings = self.settings.lock().unwrap();
                for (key, value) in &result.remember {
                    self.state_unsaved |= settings.set_state(&name, key, value);
                }
            }
            // A movement is written once it is done, and only if something changed.
            if self.state_unsaved && !matches!(event, Pointer::Move(_)) {
                self.state_unsaved = false;
                self.save_settings();
            }
            self.window.request_redraw();
        }
        result.used
    }

    /// The scroll wheel: over a display that uses it (a Loupe's zoom), else nothing.
    fn wheel(&mut self, lines: f32) {
        // The Report a problem preview scrolls its text under the pointer and keeps the wheel from the app behind.
        if let Some(report) = self.report.as_mut() {
            let size = self.window.inner_size();
            let window = [size.width as f32, size.height as f32];
            let scale = self.window.scale_factor() as f32;
            if report.over_text(window, self.cursor, scale) {
                report.scroll_by(-(lines * 3.0).round() as isize, scale);
                self.window.request_redraw();
            }
            return;
        }
        if self.menu.is_some() || self.bar.open.is_some() {
            return;
        }
        let panel = self
            .contents
            .iter()
            .position(|c| Menu::contains(*c, self.cursor))
            .filter(|p| self.displays.takes_wheel(*p, self.contents[*p], self.scale));
        if let Some(panel) = panel {
            self.display_pointer(
                panel,
                Pointer::Wheel {
                    at: self.cursor,
                    lines,
                },
            );
        }
    }

    /// Middle button: the Panel under the pointer gets the press, the movement and the release, as the left button
    /// does for a display that uses it. A menu open over it takes no middle button.
    fn middle_button(&mut self, state: ElementState) {
        match state {
            ElementState::Released => {
                if let Some(panel) = self.middle_panel.take() {
                    self.display_pointer(panel, Pointer::MiddleUp);
                }
            }
            ElementState::Pressed => {
                if self.menu.is_some() || self.bar.open.is_some() {
                    return;
                }
                let panel = self
                    .contents
                    .iter()
                    .position(|c| Menu::contains(*c, self.cursor));
                if let Some(panel) = panel
                    && self.display_pointer(panel, Pointer::MiddleDown(self.cursor))
                {
                    self.middle_panel = Some(panel);
                }
            }
        }
    }

    fn button(&mut self, state: ElementState) {
        self.left_down = state == ElementState::Pressed;
        // Letting go always ends a drag, even with a menu open over it (a right click can open one meanwhile).
        if state == ElementState::Released {
            if let Some((menu, _)) = self.menu.as_mut() {
                menu.release();
            }
            if let Some(panel) = self.pointer_panel.take() {
                self.display_pointer(panel, Pointer::Up);
            }
            if self.drag.take().is_some() {
                self.pages.end_drag();
                self.save_grid();
            }
            // A tab let go: a drag over another place moves the page there, a click already showed it.
            if let Some(drag) = self.page_drag.take() {
                let to = drag.release(
                    &self.page_bar(),
                    page_bar::top(self.scale),
                    self.config.width as f32,
                    self.cursor,
                    self.scale,
                );
                if let Some(to) = to {
                    self.move_page(drag.page, to);
                }
                self.window.request_redraw();
            }
            if let Some(from) = self.panel_drag.take() {
                let live = std::mem::take(&mut self.panel_drag_live);
                // A drag let go on another Panel: Shift swaps the two, else the outer quarter of an edge docks on
                // it. Anywhere else (or a press that never became a drag) changes nothing.
                let tabs_of_from = self
                    .pages
                    .tree()
                    .tab_group(from)
                    .map_or(0, |g| g.tabs.len());
                let over = self
                    .pages
                    .tree()
                    .panel_at(self.grid_area, self.grid_gap, self.cursor)
                    // A Panel dropped on itself does nothing, unless it is a tab: dragged out to an edge it docks.
                    .filter(|to| live && (*to != from || tabs_of_from > 1));
                if !live && self.panel_drag_tab {
                    // A click on a tab shows that Panel.
                    self.layout_notice = None;
                    self.pages.tree_mut().show(from);
                }
                if let Some(to) = over {
                    self.layout_notice = None;
                    if self.modifiers.shift_key() {
                        self.pages.change(|g| g.swap(from, to));
                        self.save_grid();
                    } else {
                        match dock::zone_at(self.cells[to], self.cursor) {
                            Zone::Edge(edge) => {
                                let (area, gap, min) =
                                    (self.grid_area, self.grid_gap, min_panel_size(self.scale));
                                let placed = self
                                    .pages
                                    .change(|g| g.dock(from, to, edge, area, gap, min));
                                self.layout_notice = placed.dock_notice();
                                self.save_grid();
                            }
                            Zone::Middle => {
                                self.pages.change(|g| g.join_tab(from, to));
                                self.save_grid();
                            }
                        }
                    }
                }
                self.window.set_cursor(CursorIcon::Default);
                self.window.request_redraw();
            }
            return;
        }
        // The Report a problem preview takes every click while it is open.
        if self.report.is_some() {
            self.report_click();
            return;
        }
        // The Update dialog takes every click while it is open.
        if self.update_dialog.is_some() {
            self.update_dialog_click();
            return;
        }
        // The About popover takes every click while it is open.
        if self.about.is_some() {
            self.about_click();
            return;
        }
        // The quiet strip after a crash takes only the clicks that land on it.
        if self.crash_strip.is_some() && self.crash_strip_click() {
            return;
        }
        // The menu bar: with one of its menus open, the click is the menu's; on a title, it opens that menu (and
        // closes a Panel's popover).
        if self.bar.open.is_some() {
            self.bar_click();
            return;
        }
        // A Panel's popover pushed up over the bar keeps its own clicks.
        if self.menu.is_some()
            && self
                .menu_rect()
                .is_some_and(|r| Menu::contains(r, self.cursor))
        {
            self.menu_click();
            return;
        }
        if let Some(title) = self.bar_title_at_pointer() {
            self.menu = None;
            self.hover = None;
            self.bar.click_title(title);
            self.reset_bar_menus();
            return;
        }
        // The Page bar: a click on the tab being renamed stays in it, any other ends the rename.
        let page_part = self.page_bar_hit();
        if let (Some(BarPart::Tab(page)), Some(rename)) = (page_part, &self.renaming)
            && rename.page == page
        {
            return;
        }
        self.finish_rename(true);
        if let Some(part) = page_part {
            self.page_bar_click(part);
            return;
        }
        if self.menu.is_some() {
            self.menu_click();
            return;
        }
        match state {
            ElementState::Pressed => {
                self.layout_notice = None;
                // The empty page's one button.
                if let Some(button) = self.add_button
                    && components::contains(button, self.cursor)
                {
                    self.open_add_list();
                    self.bar_anchor = Some(button);
                    return;
                }
                // The + on a hovered Panel's edge opens the Add list for that side.
                if self.full.is_none()
                    && let Some(panel) =
                        self.pages
                            .tree()
                            .panel_at(self.grid_area, self.grid_gap, self.cursor)
                    && let Some(edge) = self
                        .cells
                        .get(panel)
                        .and_then(|c| components::edge_plus_at(*c, self.cursor, self.scale))
                {
                    self.open_add_list();
                    self.edge_add = Some((panel, edge));
                    self.bar_anchor = components::edge_plus_rects(self.cells[panel], self.scale)
                        .into_iter()
                        .find(|(e, _)| *e == edge)
                        .map(|(_, r)| r);
                    return;
                }
                // A click on any Panel focuses it.
                if let Some(panel) =
                    self.pages
                        .tree()
                        .panel_at(self.grid_area, self.grid_gap, self.cursor)
                {
                    self.pages.tree_mut().set_focus(panel);
                    self.window.request_redraw();
                }
                // A chip or the settings button on a title bar takes the press before the bar can be dragged.
                match self.toolbar_hit() {
                    Some(ToolbarHit::View(panel, part)) => {
                        self.menu = None;
                        self.hover = None;
                        match part {
                            BlockPart::Fit => self.fit_panel(panel),
                            BlockPart::Link => self.set_link(!self.displays.link_on(), panel),
                        }
                        return;
                    }
                    Some(ToolbarHit::Chip(panel, chip)) => {
                        if let Some(action) = self
                            .toolbars
                            .get(panel)
                            .and_then(|t| t.action(chip))
                            .cloned()
                        {
                            match action {
                                ChipAction::Set(key, value) => self.choose(panel, key, &value),
                                // "+N": the chips that gave way are in the Panel's settings.
                                ChipAction::More => {
                                    if let Some(r) = self
                                        .title_layouts
                                        .get(panel)
                                        .and_then(|l| l.chips.get(chip))
                                    {
                                        self.open_popover(panel, [r[0], r[1] + r[3]]);
                                        self.window.request_redraw();
                                    }
                                }
                            }
                        }
                        return;
                    }
                    Some(ToolbarHit::Settings(panel)) => {
                        if let Some(button) = self.title_layouts.get(panel).and_then(|l| l.settings)
                        {
                            self.open_popover(panel, [button[0], button[1] + button[3]]);
                            self.window.request_redraw();
                        }
                        return;
                    }
                    None => {}
                }
                // A display that uses the pointer (a Loupe) gets it first; else a border may be grabbed.
                let panel = self
                    .contents
                    .iter()
                    .position(|c| Menu::contains(*c, self.cursor))
                    .filter(|p| self.displays.takes_pointer(*p));
                if let Some(panel) = panel
                    && self.display_pointer(panel, Pointer::Down(self.cursor))
                {
                    self.pointer_panel = Some(panel);
                    return;
                }
                // A tab: a click shows it, a drag takes it out to dock elsewhere (the others stay).
                if self.full.is_none()
                    && let Some(hit) = self.tab_hit()
                {
                    match hit {
                        (_, tab_strip::TabHit::Tab(panel)) => {
                            self.panel_drag = Some(panel);
                            self.panel_drag_tab = true;
                            self.panel_drag_start = self.cursor;
                            self.panel_drag_live = false;
                            self.window.set_cursor(CursorIcon::Grabbing);
                        }
                        (shown, tab_strip::TabHit::Overflow) => {
                            if let Some(Some((strip, area))) = self.tab_strips.get(shown) {
                                let group = self.pages.tree().tab_group(shown);
                                let layout = strip.layout(*area, self.scale);
                                if let (Some(group), Some(next)) =
                                    (group, strip.next_hidden(&layout.hidden))
                                {
                                    self.pages.tree_mut().show(group.tabs[next]);
                                }
                            }
                        }
                    }
                    self.window.request_redraw();
                    return;
                }
                match self.press_under_pointer() {
                    Some(Press::Border(border)) => {
                        self.pages.begin_drag();
                        self.drag = Some(border);
                    }
                    Some(Press::Panel(panel)) => {
                        self.panel_drag = Some(panel);
                        self.panel_drag_tab = false;
                        self.panel_drag_start = self.cursor;
                        self.panel_drag_live = false;
                        self.window.set_cursor(CursorIcon::Grabbing);
                    }
                    None => {}
                }
            }
            ElementState::Released => {}
        }
    }

    fn draw(&mut self) {
        let scale = self.window.scale_factor() as f32;
        self.scale = scale;
        let (width, height) = (self.config.width as f32, self.config.height as f32);
        let margin = MARGIN * scale;
        let texts = self.texts.lock().unwrap().clone();
        // Along the bottom, under the Panels: the status line, and above it, while a picture is on screen, a
        // notice in the same quiet size (it never covers the picture).
        // An update being downloaded says so, since nothing else in the Window changes meanwhile.
        let downloading = self
            .installing
            .as_ref()
            .map(|(_, _, version)| format!("Downloading ScopeCreep {version}\u{2026}"));
        let own_notice = self.layout_notice.is_some() || downloading.is_some();
        let notice_text = self
            .layout_notice
            .clone()
            .or(downloading)
            .or_else(|| texts.notice.clone());
        let notice_in_status = notice_text.is_some() && (texts.has_picture || own_notice);
        let row = style::SPACE_STATUS_ROW * scale;
        let status_height = row * if notice_in_status { 2.0 } else { 1.0 };
        // The Panels fill the window above the status line, with a margin round them and between them.
        // The Colour Setup is said once, in the bar across the top.
        // Over it all, the thin menu bar (#147).
        let bar_height = MenuBar::height(scale);
        let page_bar_height = PageBar::height(scale);
        let area_top = bar_height + page_bar_height + margin;
        let area = [
            margin,
            area_top,
            (width - 2.0 * margin).max(1.0),
            (height - status_height - area_top).max(1.0),
        ];
        let cells = panel_grid::cells_filled(self.pages.tree(), area, margin, self.full);
        // A number shows only where the page holds two or more Panels of a display.
        let shown_names = pages::title_names(
            &self.displays.names(),
            &self.displays.keys(),
            &self.pages.tree().panels(),
        );
        self.cells = cells.clone();
        self.grid_area = area;
        self.grid_gap = margin;

        let line = style::TYPE_LABEL * scale * style::TYPE_LABEL_LINE;
        // Each Panel: a thin border, its label on one line in the title bar (clipped to it), the display under
        // the bar, and the numbers on the display's scale.
        let mut panels = Vec::new();
        // Where each name and its tags sit in the title bar (the tags go to the hover when they do not fit).
        let mut title_parts: Vec<([f32; 4], Option<[f32; 4]>)> = Vec::new();
        self.title_hovers.clear();
        let settings_now = self.settings.lock().unwrap().clone();
        let mut toolbars: Vec<Toolbar> = Vec::new();
        let mut view_blocks: Vec<ViewBlock> = Vec::new();
        let mut layouts: Vec<components::TitleLayout> = Vec::new();
        let mut tab_strips: Vec<Option<(tab_strip::TabStrip, [f32; 4])>> = Vec::new();
        // Only the shown Panel of each tab group measures and draws (ADR 0038).
        self.pages.show_on(&self.displays);
        let max_chars = ((width / (style::SPACE_CHAR_WIDTH * scale)) as usize)
            .saturating_sub(8)
            .clamp(40, 110);
        for (i, cell) in cells.iter().enumerate() {
            let mut title = texts.titles.get(i).cloned().unwrap_or_default();
            if let Some(shown) = shown_names.get(i) {
                title.name.clone_from(shown);
            }
            let panel = PanelLayout::new(*cell, scale);
            // Every Panel's title bar ends in the view block (Fit, zoom, Link), then the settings button (ADR 0042).
            // Only a picture Panel's title bar has the view block (Fit, zoom, Link), then the settings button on
            // every title bar (ADR 0044).
            let has_view = self.displays.is_picture(i);
            let block = self.displays.view_block(i, panel.content, scale);
            let mut toolbar = self.displays.toolbar(i, &settings_now);
            // A tab group of more than one Panel shows its tabs where the name would be.
            let strip_labels: Option<(Vec<String>, usize)> = self
                .pages
                .tree()
                .tab_group(i)
                .filter(|g| g.tabs.len() > 1 && panel_grid::shown(*cell) && g.tabs[g.active] == i)
                .map(|g| {
                    let labels = g
                        .tabs
                        .iter()
                        .map(|t| shown_names.get(*t).cloned().unwrap_or_default())
                        .collect();
                    (labels, g.active)
                });
            // The chips give way first, then the tag, then the tabs fold, then the name is cut: so the chips fit
            // only in what is left of the bar after the name (or tabs) and the tags at their full width.
            let left_width = match &strip_labels {
                Some((labels, active)) => tab_strip::TabStrip {
                    labels: labels.clone(),
                    active: *active,
                }
                .natural_width(scale),
                None => {
                    let tags = title.tags_text();
                    components::text_width(&title.name, scale)
                        + if tags.is_empty() {
                            0.0
                        } else {
                            style::SPACE_TAG_GAP * scale + components::text_width(&tags, scale)
                        }
                }
            };
            let view_reserve = if has_view {
                components::TitleBar::view_reserve(scale)
            } else {
                0.0
            };
            toolbar.fit_to_reserving_floor(
                panel.title[2],
                true,
                view_reserve + left_width + style::SPACE_NAME_GAP * scale,
                view_reserve + (style::SPACE_NAME_MIN + style::SPACE_NAME_GAP) * scale,
                scale,
            );
            // Every Panel's popover holds Close, so every title bar has the settings button.
            let has_popover = true;
            let (l, tags, all_shown) = window_text::lay_out_view_title(
                &title,
                &toolbar.chips,
                &toolbar.groups,
                has_popover,
                has_view,
                panel.title,
                scale,
            );
            toolbars.push(toolbar);
            view_blocks.push(block);
            let strip = strip_labels.map(|(labels, active)| {
                (
                    tab_strip::TabStrip { labels, active },
                    tab_strip::room(&l, scale),
                )
            });
            tab_strips.push(strip);
            self.panel_texts[i].label.set(
                &mut self.font_system,
                &title.name,
                TextStyle {
                    wrap: false,
                    font: if self.pages.tree().focused() == Some(i) {
                        style::FontRole::Emphasis
                    } else {
                        style::FontRole::Interface
                    },
                    ..TextStyle::LABEL
                },
                scale,
                l.name[2].max(1.0),
            );
            let tags_style = TextStyle {
                size: style::TYPE_SCALE,
                line: style::TYPE_SCALE_LINE,
                align: None,
                wrap: false,
                font: style::FontRole::Interface,
            };
            self.panel_texts[i].tags.set(
                &mut self.font_system,
                &tags,
                tags_style,
                scale,
                l.tags.map_or(1.0, |t| t[2].max(1.0)),
            );
            self.title_hovers.push(window_text::hover_text(
                &title,
                l.name_cut || !all_shown,
                max_chars,
            ));
            title_parts.push((l.name, l.tags));
            layouts.push(l);
            panels.push(panel);
        }
        self.title_bars = panels.iter().map(|p| p.title).collect();
        self.toolbars = toolbars;
        self.title_layouts = layouts;
        self.tab_strips = tab_strips;
        self.contents = panels.iter().map(|p| p.content).collect();
        self.view_blocks = view_blocks;
        let status_width = width - 2.0 * margin;
        // Playback and performance only: the longest choice that fits, whole parts only (never cut mid-word).
        let status_line = window_text::fit_status(&texts.status, status_width, scale);
        self.status.set(
            &mut self.font_system,
            status_line,
            TextStyle {
                wrap: false,
                ..TextStyle::LABEL
            },
            scale,
            status_width,
        );
        self.status_bar = [0.0, height - row, width, row];
        self.status_hover = texts.status_hover.clone();
        // The Colour Setup line at the right end of the menu bar row, cut with an ellipsis where it would meet the
        // menus; its full text is the hover. Overlay text draws over every fill, so while a menu is open over the
        // bar the line is left out.
        let colour_setup = window_text::colour_setup_line(&texts.top_bar, width, scale);
        self.colour_setup_full.clone_from(&texts.top_bar);
        let bar_covered = self.bar.open.is_some() || self.menu.is_some();
        let colour_setup_prims = if bar_covered || colour_setup.text.is_empty() {
            Vec::new()
        } else {
            vec![components::text(
                &colour_setup.text,
                colour_setup.rect,
                components::Face::Label,
                style::TEXT_PRIMARY,
                Align::Right,
            )]
        };
        self.colour_setup = colour_setup;
        let (notice_style, notice_width) = if notice_in_status {
            (TextStyle::LABEL, status_width)
        } else {
            (
                TextStyle::NOTICE,
                (panels
                    .iter()
                    .find(|p| panel_grid::shown(p.frame))
                    .map_or(1.0, |p| p.content[2])
                    - 2.0 * margin)
                    .max(1.0),
            )
        };
        self.notice.set(
            &mut self.font_system,
            notice_text.as_deref().unwrap_or(""),
            notice_style,
            scale,
            notice_width,
        );
        let notice_height: f32 = self
            .notice
            .buffer
            .layout_runs()
            .map(|run| run.line_height)
            .sum();

        let whole = TextBounds {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        let status_top = height - row + (row - line) / 2.0 - 0.25 * margin;
        let (notice_left, notice_top) = if notice_in_status {
            (margin, status_top - row)
        } else {
            let [left, top, _, height] = panels
                .iter()
                .find(|p| panel_grid::shown(p.frame))
                .map_or([margin, margin, 1.0, 1.0], |p| p.content);
            (
                left + margin,
                (top + (height - notice_height) / 2.0).max(top),
            )
        };
        // The scale's numbers, per Panel, shaped once and reused until they or the room change.
        let scale_mark_line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
        let mut marks: Vec<(usize, scopecreep::display::ScaleText)> = Vec::new();
        if texts.has_picture {
            for (i, panel) in panels.iter().enumerate() {
                if !panel_grid::shown(panel.frame) {
                    continue;
                }
                for mark in self.displays.scale_texts(i, panel.content, scale) {
                    marks.push((i, mark));
                }
            }
        }
        for (i, panel_text) in self.panel_texts.iter_mut().enumerate() {
            let wanted = marks.iter().filter(|(p, _)| *p == i).count();
            while panel_text.scale.len() < wanted {
                panel_text.scale.push(Text::new(&mut self.font_system));
            }
        }
        let mut used = vec![0usize; self.panel_texts.len()];
        let mut mark_areas = Vec::new();
        for (i, mark) in &marks {
            let n = used[*i];
            used[*i] += 1;
            let style = TextStyle {
                size: if mark.small {
                    style::TYPE_SCALE_SMALL
                } else {
                    style::TYPE_SCALE
                },
                line: style::TYPE_SCALE_LINE,
                align: if mark.centred {
                    Some(glyphon::cosmic_text::Align::Center)
                } else {
                    mark.right_aligned
                        .then_some(glyphon::cosmic_text::Align::Right)
                },
                wrap: false,
                font: style::FontRole::Interface,
            };
            self.panel_texts[*i].scale[n].set(
                &mut self.font_system,
                &mark.text,
                style,
                scale,
                mark.width,
            );
            mark_areas.push((
                *i,
                n,
                mark.left,
                mark.top
                    - if mark.small {
                        style::TYPE_SCALE_SMALL * scale * style::TYPE_SCALE_LINE
                    } else {
                        scale_mark_line
                    } / 2.0,
                mark.colour.unwrap_or(style::TEXT_MUTED),
            ));
        }

        let mut areas = vec![
            TextArea {
                buffer: &self.status.buffer,
                left: margin,
                top: status_top,
                scale: 1.0,
                bounds: whole,
                default_color: text_colour(style::TEXT_SECONDARY),
                custom_glyphs: &[],
            },
            TextArea {
                buffer: &self.notice.buffer,
                left: notice_left,
                top: notice_top,
                scale: 1.0,
                bounds: whole,
                default_color: text_colour(style::TEXT_PRIMARY),
                custom_glyphs: &[],
            },
        ];
        let tags_line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
        for (i, ((panel, text), (name, tags))) in panels
            .iter()
            .zip(&self.panel_texts)
            .zip(&title_parts)
            .enumerate()
        {
            if !panel_grid::shown(panel.frame)
                || self.tab_strips.get(i).is_some_and(Option::is_some)
            {
                continue;
            }
            let [left, top, w, h] = panel.title;
            // A label never spills out of its title bar.
            let bounds = TextBounds {
                left: left as i32,
                top: top as i32,
                right: (left + w).ceil() as i32,
                bottom: (top + h).ceil() as i32,
            };
            areas.push(TextArea {
                buffer: &text.label.buffer,
                left: name[0],
                top: top + (h - line) / 2.0,
                scale: 1.0,
                bounds,
                default_color: text_colour(style::TEXT_PRIMARY),
                custom_glyphs: &[],
            });
            if let Some(tags) = tags {
                areas.push(TextArea {
                    buffer: &text.tags.buffer,
                    left: tags[0],
                    top: top + (h - tags_line) / 2.0,
                    scale: 1.0,
                    bounds,
                    default_color: text_colour(style::TEXT_MUTED),
                    custom_glyphs: &[],
                });
            }
        }
        for (i, n, left, top, colour) in mark_areas {
            let c = panels[i].content;
            let bounds = TextBounds {
                left: c[0] as i32,
                top: c[1] as i32,
                right: (c[0] + c[2]).ceil() as i32,
                bottom: (c[1] + c[3]).ceil() as i32,
            };
            areas.push(TextArea {
                buffer: &self.panel_texts[i].scale[n].buffer,
                left,
                top,
                scale: 1.0,
                bounds,
                default_color: text_colour(colour),
                custom_glyphs: &[],
            });
        }
        self.viewport.update(
            &self.queue,
            Resolution {
                width: self.config.width,
                height: self.config.height,
            },
        );
        let prepared = self.text_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            areas,
            &mut self.swash_cache,
        );
        if let Err(e) = prepared {
            scopecreep::log::warn_once(format!("text could not be prepared: {e}"));
        }

        // The right-click menu, drawn as the popover component, over everything: its rectangles, then its own text
        // (so it sits above the Panels' text).
        let mut rects: Vec<([f32; 4], [f32; 4])> = Vec::new();
        let mut over_empty: Vec<Prim> = Vec::new();
        // Each Panel's thin border and the line under its title bar.
        for panel in panels.iter().filter(|p| panel_grid::shown(p.frame)) {
            for edge in panel.lines((style::LINE_WEIGHT * scale).max(1.0)) {
                rects.push((edge, style::rgba(style::LINE_BORDER)));
            }
        }
        // The focused Panel: a thin accent line along the top of its title bar, nothing round the picture.
        if !self.pages.tree().is_empty()
            && let Some(focused) = self.pages.tree().focused().filter(|f| *f < cells.len())
            && panel_grid::shown(cells[focused])
            && let Prim::Rect { rect, colour } =
                components::focus_line(panels[focused].title, scale)
        {
            rects.push((rect, colour));
        }
        // A page with no Panel: one large Add panel button.
        self.add_button = self
            .pages
            .tree()
            .is_empty()
            .then(|| components::add_panel_button_rect(area, scale));
        if self.add_button.is_some() {
            let state = if self.bar.open.is_none()
                && self.menu.is_none()
                && self
                    .add_button
                    .is_some_and(|b| components::contains(b, self.cursor))
            {
                State::Hover
            } else {
                State::Normal
            };
            over_empty = components::add_panel_button(area, state, scale);
        }
        // While a Panel is dragged, the drop is shown before release, quietly: with Shift the Panel it would swap
        // with is outlined, else the exact half an edge dock would give the dragged Panel.
        // The middle of a tab group is a tab: the whole Panel is outlined and says "Tab here".
        let mut drop_label: Option<(&'static str, [f32; 4])> = None;
        if let Some(outline) = self
            .panel_drag
            .filter(|_| self.panel_drag_live)
            .and_then(|from| {
                let tabs = self
                    .pages
                    .tree()
                    .tab_group(from)
                    .map_or(0, |g| g.tabs.len());
                let to = self
                    .pages
                    .tree()
                    .panel_at(area, margin, self.cursor)
                    .filter(|to| *to != from || tabs > 1)?;
                let min = min_panel_size(scale);
                let zone = dock::zone_at(cells[to], self.cursor);
                if self.modifiers.shift_key() {
                    drop_label = Some((zone.label(cells[to], margin, min, true), cells[to]));
                    return Some(cells[to]);
                }
                if zone == Zone::Middle && to == from {
                    return None;
                }
                drop_label = Some((zone.label(cells[to], margin, min, false), cells[to]));
                Some(dock::overlay(cells[to], zone, margin))
            })
        {
            for prim in components::dock_overlay(outline, scale) {
                if let Prim::Rect { rect, colour } = prim {
                    rects.push((rect, colour));
                }
            }
        }
        let mut menu_areas: Vec<(usize, f32, f32, [u8; 3])> = Vec::new();
        // The menu over the Panels, or else the hover of what the pointer rests on, over everything.
        let mut over: Vec<Prim> = over_empty;
        if let Some((label, cell)) = drop_label {
            over.push(components::text(
                label,
                cell,
                components::Face::Label,
                style::TEXT_PRIMARY,
                Align::Centre,
            ));
        }
        // Each tab group's tabs, the one under the pointer lit.
        let tab_pointer = if self.menu.is_some() || self.bar.open.is_some() {
            None
        } else {
            self.tab_hit()
        };
        for (shown, strip) in self.tab_strips.iter().enumerate() {
            if let Some((strip, at)) = strip {
                let hover = tab_pointer.and_then(|(s, h)| {
                    if s != shown {
                        return None;
                    }
                    let group = self.pages.tree().tab_group(shown)?;
                    Some(match h {
                        tab_strip::TabHit::Tab(p) => {
                            tab_strip::TabHit::Tab(group.tabs.iter().position(|t| *t == p)?)
                        }
                        tab_strip::TabHit::Overflow => tab_strip::TabHit::Overflow,
                    })
                });
                over.extend(strip.draw(*at, hover, scale));
            }
        }
        // The + on each edge of the Panel under the pointer, quiet until then.
        if self.full.is_none()
            && self.menu.is_none()
            && self.bar.open.is_none()
            && self.drag.is_none()
            && self.panel_drag.is_none()
            && let Some(hovered) = self.pages.tree().panel_at(area, margin, self.cursor)
            && let Some(frame) = cells
                .get(hovered)
                .copied()
                .filter(|c| panel_grid::shown(*c) && components::edge_plus_shown(*c, self.cursor))
        {
            let lit = components::edge_plus_at(frame, self.cursor, scale);
            over.extend(components::edge_plus_draw(frame, lit, scale));
        }
        // Each title bar's chips and settings button, lit under the pointer.
        let pointer_over = if self.menu.is_some() || self.bar.open.is_some() {
            None
        } else {
            self.toolbar_hit()
        };
        for (i, (toolbar, l)) in self.toolbars.iter().zip(&self.title_layouts).enumerate() {
            if !self.cells.get(i).is_some_and(|c| panel_grid::shown(*c)) {
                continue;
            }
            for (c, (chip, r)) in toolbar.chips.iter().zip(&l.chips).enumerate() {
                let state = if pointer_over == Some(ToolbarHit::Chip(i, c)) {
                    State::Hover
                } else {
                    State::Normal
                };
                over.extend(chip.draw([r[0], r[1]], toolbar.on[c], state, scale));
            }
            if let Some(divider) = l.divider {
                over.push(components::rect(divider, style::LINE_RULE));
            }
            if let (Some(view), Some(block)) = (&l.view, self.view_blocks.get(i)) {
                let lit = match pointer_over {
                    Some(ToolbarHit::View(p, part)) if p == i => Some(part),
                    _ => None,
                };
                over.extend(block.draw(view, lit, scale));
            }
            if let Some(button) = l.settings {
                let open = self.menu.as_ref().is_some_and(|(m, _)| m.panel == i);
                let state = if open {
                    State::Pressed
                } else if pointer_over == Some(ToolbarHit::Settings(i)) {
                    State::Hover
                } else {
                    State::Normal
                };
                over.extend(components::settings_button(button, state, scale));
            }
        }
        over.extend(menu_bar::bar().draw(0.0, 0.0, width, self.bar.open, self.bar_hover, scale));
        over.extend(colour_setup_prims);
        // The Page bar between the Colour Setup line and the Panels (ADR 0041).
        let page_bar = self.page_bar();
        let page_top = page_bar::top(scale);
        let page_hover = if self.menu.is_some() || self.bar.open.is_some() {
            None
        } else {
            page_bar.hit(page_top, width, self.cursor, scale)
        };
        let mut page_prims = page_bar.draw(page_top, width, page_hover, scale);
        // A tab being dragged: the marker where it would land (none where a drop changes nothing).
        if let Some(drag) = self.page_drag.filter(PageDrag::is_live) {
            let slot = page_bar.drop_slot(page_top, width, self.cursor[0], scale);
            if pages::slot_to_index(drag.page, slot) != drag.page {
                page_prims.extend(page_bar.draw_marker(page_top, width, slot, scale));
            }
        }
        let bar_menu = self
            .bar_menu()
            .and_then(|m| self.bar_menu_rect(&m).map(|r| (m, r)));
        // All the overlay's text is drawn after all its rectangles, so a tab's name would show through a menu
        // opened over it. Text of the Page bar under an open menu is left out.
        let covered = bar_menu
            .as_ref()
            .map(|(_, r)| *r)
            .or_else(|| self.menu_rect());
        over.extend(page_prims.into_iter().filter(|prim| match (prim, covered) {
            (Prim::Text { rect: t, .. }, Some(c)) => !rects_overlap(*t, c),
            _ => true,
        }));
        if let Some((menu, rect)) = bar_menu {
            let hover = menu.drop.hit(rect, self.cursor, scale);
            over.extend(menu.drop.draw(rect, hover, self.left_down, scale));
        } else if let (Some((menu, _)), Some(rect)) = (self.menu.as_ref(), self.menu_rect()) {
            over.extend(components::popover(menu, rect, self.cursor, scale));
            over.extend(components::popover_tooltip(
                menu,
                rect,
                self.cursor,
                [width, height],
                scale,
            ));
        } else if let Some(hover) = self.hover {
            let (anchor, text) = match hover {
                Hover::Chip(p, c) => (
                    self.title_layouts
                        .get(p)
                        .and_then(|l| l.chips.get(c))
                        .copied(),
                    self.toolbars
                        .get(p)
                        .and_then(|t| t.tooltips.get(c))
                        .cloned(),
                ),
                Hover::SettingsButton(p) => (
                    self.title_layouts.get(p).and_then(|l| l.settings),
                    Some("Settings".to_string()),
                ),
                Hover::Title(i) => (
                    self.title_bars.get(i).copied(),
                    self.title_hovers.get(i).cloned(),
                ),
                Hover::View(p, part) => {
                    let view = self.title_layouts.get(p).and_then(|l| l.view);
                    match (view, part) {
                        (Some(v), BlockPart::Fit) => {
                            (Some(v.fit), Some(view_block::FIT_TOOLTIP.to_string()))
                        }
                        (Some(v), BlockPart::Link) => {
                            (Some(v.link), Some(view_block::LINK_TOOLTIP.to_string()))
                        }
                        (None, _) => (None, None),
                    }
                }
                Hover::ColourSetup => (
                    Some(self.colour_setup.rect),
                    Some(window_text::hover_text(
                        &window_text::PanelTitle {
                            full: self.colour_setup_full.clone(),
                            ..Default::default()
                        },
                        false,
                        max_chars,
                    )),
                ),
                Hover::Status => (Some(self.status_bar), Some(self.status_hover.clone())),
            };
            if let (Some(anchor), Some(text)) = (anchor, text.filter(|t| !t.is_empty())) {
                let tip = Tooltip::new(&text);
                over.extend(tip.draw(tip.rect(anchor, [width, height], scale), scale));
            }
        }
        if let Some(about) = &self.about {
            over.extend(about.draw([width, height], self.cursor, scale));
        }
        if let Some((dialog, _)) = &self.update_dialog {
            over.extend(dialog.draw([width, height], self.cursor, scale));
        }
        if let Some(strip) = self.crash_strip.as_ref().filter(|_| !self.still_pending) {
            over.extend(strip.draw([width, height], self.cursor, scale));
        }
        if let Some(report) = self.report.as_ref().filter(|_| !self.still_pending) {
            over.extend(report.draw([width, height], self.cursor, scale));
        }
        let mut texts_used = 0;
        for prim in over {
            match prim {
                Prim::Rect { rect, colour } => rects.push((rect, colour)),
                Prim::Text {
                    text,
                    rect: at,
                    colour,
                    align,
                    face,
                } => {
                    if self.menu_texts.len() <= texts_used {
                        self.menu_texts.push(Text::new(&mut self.font_system));
                    }
                    // An icon or the wordmark sets at its own size; the rest keeps the label's.
                    let (own_size, own_line) = match face {
                        components::Face::Icon | components::Face::Wordmark => face.metrics(),
                        _ => (style::TYPE_LABEL, style::TYPE_LABEL_LINE),
                    };
                    let line = own_size * scale * own_line;
                    let align = match align {
                        Align::Left => None,
                        Align::Centre => Some(glyphon::cosmic_text::Align::Center),
                        Align::Right => Some(glyphon::cosmic_text::Align::Right),
                    };
                    self.menu_texts[texts_used].set(
                        &mut self.font_system,
                        &text,
                        TextStyle {
                            wrap: false,
                            align,
                            font: face.font(),
                            size: own_size,
                            line: own_line,
                        },
                        scale,
                        at[2],
                    );
                    menu_areas.push((texts_used, at[0], at[1] + (at[3] - line) / 2.0, colour));
                    texts_used += 1;
                }
            }
        }
        self.flat.set([width, height], &rects);
        let menu_text_areas: Vec<TextArea> = menu_areas
            .iter()
            .map(|(i, left, top, colour)| TextArea {
                buffer: &self.menu_texts[*i].buffer,
                left: *left,
                top: *top,
                scale: 1.0,
                bounds: whole,
                default_color: text_colour(*colour),
                custom_glyphs: &[],
            })
            .collect();
        if let Err(e) = self.menu_renderer.prepare(
            &self.device,
            &self.queue,
            &mut self.font_system,
            &mut self.atlas,
            &self.viewport,
            menu_text_areas,
            &mut self.swash_cache,
        ) {
            scopecreep::log::warn_once(format!("menu text could not be prepared: {e}"));
        }

        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return,
            _ => {
                // Outdated, suboptimal or lost: set the surface up again and draw on the next wake.
                self.surface.configure(&self.device, &self.config);
                self.window.request_redraw();
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("window"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(style::clear(style::SURFACE_WINDOW)),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            for (i, panel) in panels.iter().enumerate() {
                // A Panel hidden while another fills the Window is not drawn (its cell is off screen).
                if !panel_grid::shown(panel.frame) {
                    continue;
                }
                self.displays
                    .draw(&mut pass, i, panel.content, [width, height], scale);
            }
            if let Err(e) = self
                .text_renderer
                .render(&self.atlas, &self.viewport, &mut pass)
            {
                scopecreep::log::warn_once(format!("text could not be drawn: {e}"));
            }
            self.flat.draw(&mut pass);
            if let Err(e) = self
                .menu_renderer
                .render(&self.atlas, &self.viewport, &mut pass)
            {
                scopecreep::log::warn_once(format!("menu text could not be drawn: {e}"));
            }
        }
        let still = self.still_pending.then(|| {
            scopecreep::still::queue(&self.device, &self.config, &mut encoder, &frame.texture)
        });
        self.queue.submit([encoder.finish()]);
        if let Some(read) = still {
            self.still_pending = false;
            let message = scopecreep::still::finish(&self.device, read);
            if let Some(report) = self.report.as_mut() {
                report.notice = Some(message);
            }
            self.window.request_redraw();
        }
        self.queue.present(frame);
        self.atlas.trim();
    }

    fn close(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.feed_thread.take() {
            let _ = thread.join();
        }
    }
}

/// Do two rectangles (left, top, width, height) share any area?
fn rects_overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

impl ApplicationHandler<Wake> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        self._app_menu = scopecreep::platform::install_app_menu();
        let attributes = Window::default_attributes()
            .with_title("ScopeCreep")
            .with_inner_size(LogicalSize::new(1440.0, 840.0));
        let attributes = scopecreep::platform::window_attributes(attributes);
        let made = event_loop
            .create_window(attributes)
            .map_err(Into::into)
            .and_then(|window| {
                AppWindow::new(
                    Arc::new(window),
                    event_loop,
                    self.feed.clone(),
                    self.scripting,
                    self.proxy.clone(),
                )
            });
        match made {
            Ok(window) => self.window = Some(window),
            Err(e) => {
                tracing::error!("cannot open the window: {e}");
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _wake: Wake) {
        if let Some(w) = &mut self.window {
            // A finished in-place update: the Installer is open, so quit as on a normal close; or it failed
            // anywhere, and the Release page opens instead.
            if let Some((rx, page, _)) = &w.installing {
                match rx.try_recv() {
                    Ok(Ok(())) => {
                        w.close();
                        event_loop.exit();
                        return;
                    }
                    Ok(Err(e)) => {
                        tracing::warn!("cannot update in place ({e:?}); opening the Release page");
                        links::open_in_browser(page);
                        w.installing = None;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        links::open_in_browser(page);
                        w.installing = None;
                    }
                }
            }
            // A finished Update check: the Help entry may have asked for it, and then opens a page.
            if let Some(url) = w.updates.poll() {
                links::open_in_browser(&url);
            }
            w.show_update_dialog();
            w.poll_file_dialog();
            w.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(w) = &mut self.window else { return };
        match event {
            WindowEvent::Resized(size) => w.resize(size.width, size.height),
            WindowEvent::ScaleFactorChanged { .. } => {
                let size = w.window.inner_size();
                w.resize(size.width, size.height);
            }
            WindowEvent::CursorMoved { position, .. } => {
                w.pointer_moved(position.x as f32, position.y as f32)
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => w.button(state),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => w.right_click(),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Middle,
                ..
            } => w.middle_button(state),
            WindowEvent::ModifiersChanged(m) => w.modifiers = m.state(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => w.key(&event),
            WindowEvent::MouseWheel { delta, .. } => w.wheel(match delta {
                MouseScrollDelta::LineDelta(_, y) => y,
                MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
            }),
            WindowEvent::CursorLeft { .. } => {
                // Nothing stays lit once the pointer has left: no hover, no bar title, no menu entry.
                w.cursor = [-1.0, -1.0];
                if w.hover.take().is_some() || w.bar_hover.take().is_some() || w.bar.open.is_some()
                {
                    w.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => w.draw(),
            WindowEvent::CloseRequested => {
                w.close();
                event_loop.exit();
            }
            _ => {}
        }
    }
}

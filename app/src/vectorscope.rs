//! The vectorscope: a Scope that plots every pixel of the Output picture by its colour, Cb across and Cr up, so
//! hue is the angle and saturation the distance from the middle (spec #49, stories 26 to 32).
//!
//! Measured on the GPU from every pixel of every Feed frame, in 32-bit float: one compute pass over the frame
//! [`crate::gpu_frame`] already put on the GPU counts the pixels into a square grid of bins. Cb and Cr use the
//! Measured Space's luma weights (ADR 0004), so the vectorscope agrees with the Luma waveform: Cb = (B - Y) /
//! (2 (1 - Wb)) and Cr = (R - Y) / (2 (1 - Wr)), each running from -0.5 to 0.5.
//!
//! One Panel shows it twice (ADR 0011, #92): the left half at 100 %, where the plot's edge is [`HALF_EXTENT`] on each
//! axis, and the right half at 200 %, where it is half that, so the same data sits at twice the radius. The frame is
//! measured once, into one set of bins per zoom, and one label, one menu and one set of settings serve both.
use crate::components::ChipMode;
use crate::display::{Display, DisplayContext, ScaleText};
use crate::gpu_frame::GpuFrame;
use crate::measurement::Measurement;
use crate::settings::{Amount, Choice, SettingDef};
use crate::skin_tone::SKIN_TONE_LINE_DEGREES;
use crate::style;
use crate::toolbar::{TOGGLE_OFF, ToolbarChip, ToolbarDef};
use crate::vectorscope_chart::{
    Cache, ChartConfig, ChartLayout, ChartState, EDITION_CHOICES,
    EDITION_SETTING as CHART_EDITION_SETTING, Inputs, MODE_SETTING as CHART_SETTING, Seat,
    WINDOW_AMOUNT, WINDOW_SETTING as CHART_WINDOW_SETTING,
};
use std::sync::{Arc, Mutex};

/// Bins across (and down) the plot.
pub const BINS: u32 = 1024;
/// Cb and Cr at the plot's edge at 100 %: a little past the outer ring, so that the ring is whole and slightly
/// over-saturated pictures stay inside.
pub const HALF_EXTENT: f64 = 0.66;
/// The outer ring at 100 %, in Cb/Cr: the furthest a full-strength Rec.709 bar reaches (green and magenta, 0.596),
/// so every legal bar is inside it and colours beyond it are clipping. At 200 % the ring is drawn in the same
/// place, so it stands for half this.
pub const RING: f64 = 0.6;
/// How far a colour target box reaches from the target's middle, in Cb/Cr.
pub const TARGET_HALF: f64 = 0.02;

/// How much of the colour space a Panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zoom {
    X1,
    X2,
}

impl Zoom {
    pub fn factor(self) -> f64 {
        match self {
            Zoom::X1 => 1.0,
            Zoom::X2 => 2.0,
        }
    }
    /// Cb and Cr at the plot's edge.
    pub fn half_extent(self) -> f64 {
        HALF_EXTENT / self.factor()
    }
    /// Where this zoom's bins start in the bins buffer.
    fn first_bin(self) -> usize {
        match self {
            Zoom::X1 => 0,
            Zoom::X2 => (BINS * BINS) as usize,
        }
    }
}

/// What the Panel is called: its settings are kept under this name. A Panel saved as "Vectorscope 100 %" in
/// milestone 2 is read as this one ([`crate::settings`]).
pub const NAME: &str = "Vectorscope";

/// Which plots a Panel shows (#123): both joined into one scope (#174), or one filling the Panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plots {
    Both,
    Only(Zoom),
}

impl Plots {
    /// From the setting's stored value; anything else is both.
    pub fn from_setting(value: Option<&str>) -> Plots {
        match value {
            Some("100") => Plots::Only(Zoom::X1),
            Some("200") => Plots::Only(Zoom::X2),
            _ => Plots::Both,
        }
    }

    /// The plots drawn in a Panel's display area, each with its zoom and its square. Both are the joined pair; one
    /// fills the Panel.
    pub fn squares(self, area: [f32; 4], scale: f32) -> Vec<(Zoom, PlotSquare)> {
        match self {
            Plots::Both => {
                let [one, two] = PlotSquare::pair(area, scale);
                vec![(Zoom::X1, one), (Zoom::X2, two)]
            }
            Plots::Only(zoom) => vec![(zoom, PlotSquare::new(area, scale))],
        }
    }
}

/// Where Shadows end and Highlights begin, as Y of the Feed's full-range values (0 black, 1 white): Resolve's own
/// vectorscope defaults for its Low and High boundaries (0.30 and 0.70, #124). Fixed here; the Levels do not move them.
pub const SHADOWS_BELOW: f64 = 0.30;
pub const HIGHLIGHTS_FROM: f64 = 0.70;

/// Which pixels are plotted, by their Luma (#124): all of them, or only those in one third of the tonal range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tonal {
    All,
    Shadows,
    Mids,
    Highlights,
}

impl Tonal {
    /// From the setting's stored value; anything else is all.
    pub fn from_setting(value: Option<&str>) -> Tonal {
        match value {
            Some("shadows") => Tonal::Shadows,
            Some("mids") => Tonal::Mids,
            Some("highlights") => Tonal::Highlights,
            _ => Tonal::All,
        }
    }

    /// Whether a pixel of luma `y` is plotted. Shadows are below [`SHADOWS_BELOW`], Highlights from [`HIGHLIGHTS_FROM`] up
    /// (including anything above white), Mids between; a luma that is not a number is in no range but All's.
    pub fn includes(self, y: f64) -> bool {
        match self {
            Tonal::All => true,
            Tonal::Shadows => y < SHADOWS_BELOW,
            Tonal::Mids => (SHADOWS_BELOW..HIGHLIGHTS_FROM).contains(&y),
            Tonal::Highlights => y >= HIGHLIGHTS_FROM,
        }
    }

    /// The code the measuring shader switches on.
    fn code(self) -> u32 {
        self as u32
    }

    /// The tag and label words, or None for All.
    pub fn tag(self) -> Option<&'static str> {
        match self {
            Tonal::All => None,
            Tonal::Shadows => Some("shadows only"),
            Tonal::Mids => Some("mids only"),
            Tonal::Highlights => Some("highlights only"),
        }
    }
}

/// Cb and Cr of an encoded `rgb` for luma `weights` (Wr, Wg, Wb).
pub fn chroma(weights: [f64; 3], rgb: [f64; 3]) -> [f64; 2] {
    let y = weights[0] * rgb[0] + weights[1] * rgb[1] + weights[2] * rgb[2];
    [
        (rgb[2] - y) / (2.0 * (1.0 - weights[2])),
        (rgb[0] - y) / (2.0 * (1.0 - weights[0])),
    ]
}

/// Where the six colour bars (red, yellow, green, cyan, magenta, blue) land when they are `level` (0.75 or 1.0)
/// of full strength: their Cb/Cr for these luma weights.
pub fn bar_targets(weights: [f64; 3], level: f64) -> [[f64; 2]; 6] {
    [
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [1.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ]
    .map(|c| chroma(weights, c.map(|v| v * level)))
}

/// The settings' keys.
pub const TARGETS_SETTING: &str = "targets";
pub const SKIN_LINE_SETTING: &str = "skin-line";
pub const BRIGHTNESS_SETTING: &str = "brightness";
pub const SPREAD_SETTING: &str = "spread";
/// Standard (the ring, axes and boxes) or Hue vectors (the same plus a spoke to each colour target), #130.
pub const GRATICULE_STYLE_SETTING: &str = "graticule-style";

/// The trace brightness slider, in percent of the normal look (#86). The range reaches the old Brighter (4 times the
/// gain) and Dimmer (a quarter), so a file saved with either still draws as it did.
pub const BRIGHTNESS_AMOUNT: Amount = crate::scope_shader::trace_brightness_amount(
    400.0,
    &[("normal", 100.0), ("bright", 400.0), ("dim", 25.0)],
);

/// The soft spread slider (#86), shared with the waveforms: 0 is the old Off, 1 the old On.
pub use crate::scope_shader::SPREAD_AMOUNT;
/// Which plots show: both (the default), only 100 % or only 200 % (#123).
pub const PLOTS_SETTING: &str = "plots";
/// The trace in neutral grey instead of the colour it stands for (#123); off by default.
pub const MONO_SETTING: &str = "mono";

/// Which tonal range is plotted: all (the default), shadows, mids or highlights (#124).
pub const TONAL_SETTING: &str = "tonal";

pub const SETTINGS: [SettingDef; 12] = [
    SettingDef {
        key: BRIGHTNESS_SETTING,
        label: "Trace brightness",
        amount: Some(BRIGHTNESS_AMOUNT),
        choices: &[],
    },
    SettingDef {
        key: SPREAD_SETTING,
        label: "Soft spread",
        amount: Some(SPREAD_AMOUNT),
        choices: &[],
    },
    SettingDef {
        key: crate::scope_shader::GRATICULE_SETTING,
        label: "Graticule brightness",
        amount: Some(crate::scope_shader::GRATICULE_AMOUNT),
        choices: &[],
    },
    SettingDef {
        key: GRATICULE_STYLE_SETTING,
        label: "Graticule",
        amount: None,
        choices: &[
            Choice {
                value: "standard",
                text: "Standard",
            },
            Choice {
                value: "hue-vectors",
                text: "Hue vectors",
            },
        ],
    },
    SettingDef {
        key: TARGETS_SETTING,
        label: "Colour targets",
        amount: None,
        choices: &[
            Choice {
                value: "both",
                text: "75 % and 100 %",
            },
            Choice {
                value: "75",
                text: "75 % bars",
            },
            Choice {
                value: "100",
                text: "100 % bars",
            },
        ],
    },
    SettingDef {
        key: SKIN_LINE_SETTING,
        label: "Skin-tone line",
        amount: None,
        choices: &[
            Choice {
                value: "on",
                text: "On",
            },
            Choice {
                value: "off",
                text: "Off",
            },
        ],
    },
    SettingDef {
        key: PLOTS_SETTING,
        label: "Plots",
        amount: None,
        choices: &[
            Choice {
                value: "both",
                text: "100 % and 200 %",
            },
            Choice {
                value: "100",
                text: "100 % only",
            },
            Choice {
                value: "200",
                text: "200 % only",
            },
        ],
    },
    SettingDef {
        key: TONAL_SETTING,
        label: "Tonal range",
        amount: None,
        choices: &[
            Choice {
                value: "all",
                text: "All",
            },
            Choice {
                value: "shadows",
                text: "Shadows",
            },
            Choice {
                value: "mids",
                text: "Mids",
            },
            Choice {
                value: "highlights",
                text: "Highlights",
            },
        ],
    },
    SettingDef {
        key: CHART_SETTING,
        label: "Chart mode",
        amount: None,
        choices: &[
            Choice {
                value: TOGGLE_OFF,
                text: "Off",
            },
            Choice {
                value: "on",
                text: "On",
            },
        ],
    },
    SettingDef {
        key: CHART_EDITION_SETTING,
        label: "Chart",
        amount: None,
        choices: &EDITION_CHOICES,
    },
    SettingDef {
        key: CHART_WINDOW_SETTING,
        label: "Sample window",
        amount: Some(WINDOW_AMOUNT),
        choices: &[],
    },
    SettingDef {
        key: MONO_SETTING,
        label: "Trace colour",
        amount: None,
        choices: &[
            Choice {
                value: TOGGLE_OFF,
                text: "Colour",
            },
            Choice {
                value: "on",
                text: "Mono",
            },
        ],
    },
];

/// The chips on the title bar (#123): which plots show, one at a time, and the colour or mono trace.
pub static TOOLBAR: [ToolbarDef; 4] = [
    ToolbarDef {
        key: PLOTS_SETTING,
        mode: ChipMode::Single,
        chips: &[
            ToolbarChip {
                value: "100",
                text: "100 %",
                tooltip: "Show only the 100 % plot",
                channel: None,
            },
            ToolbarChip {
                value: "200",
                text: "200 %",
                tooltip: "Show only the 200 % plot",
                channel: None,
            },
            ToolbarChip {
                value: "both",
                text: "Both",
                tooltip: "Show the 100 % and 200 % plots side by side",
                channel: None,
            },
        ],
    },
    ToolbarDef {
        key: MONO_SETTING,
        mode: ChipMode::Toggle,
        chips: &[ToolbarChip {
            value: "on",
            text: "Mono",
            tooltip: "Trace in neutral grey instead of colour (the same counts)",
            channel: None,
        }],
    },
    ToolbarDef {
        key: CHART_SETTING,
        mode: ChipMode::Toggle,
        chips: &[ToolbarChip {
            value: "on",
            text: "Chart",
            tooltip: "Plot only the colours inside the ColorChecker drawn on the Channel Viewer, with a target box for each of its 24 patches and each patch's delta E 2000",
            channel: None,
        }],
    },
    ToolbarDef {
        key: TONAL_SETTING,
        mode: ChipMode::Single,
        chips: &[
            ToolbarChip {
                value: "all",
                text: "All",
                tooltip: "Plot every pixel",
                channel: None,
            },
            ToolbarChip {
                value: "shadows",
                text: "Shadows",
                tooltip: "Plot only pixels with Luma below 30 % (Resolve's Low boundary); clipping counts only these",
                channel: None,
            },
            ToolbarChip {
                value: "mids",
                text: "Mids",
                tooltip: "Plot only pixels with Luma from 30 % to below 70 %; clipping counts only these",
                channel: None,
            },
            ToolbarChip {
                value: "highlights",
                text: "Highlights",
                tooltip: "Plot only pixels with Luma of 70 % and above (Resolve's High boundary); clipping counts only these",
                channel: None,
            },
        ],
    },
];

/// Everything the user and the Colour Setup decide about how the vectorscope measures and draws.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Config {
    measurement: Measurement,
    /// The levels of the two target boxes per hue (0.75 and/or 1.0); the same twice when one set shows.
    bars: [f64; 2],
    skin_line: bool,
    /// Spokes from the middle to each colour target (the Hue vectors graticule).
    hue_vectors: bool,
    gain: f32,
    /// The graticule gain (1 is the normal look).
    graticule: f32,
    /// The soft spread in device pixels; 0 skips the spread.
    spread: f32,
    plots: Plots,
    mono: bool,
    tonal: Tonal,
}

/// Where the plot goes inside a Panel's display area, in pixels: a square, centred. Left, top, width, height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlotSquare {
    pub plot: [f32; 4],
}

/// Logical pixels: clear space around the plot.
const MARGIN: f32 = 6.0;

impl PlotSquare {
    pub fn new([left, top, width, height]: [f32; 4], scale: f32) -> PlotSquare {
        let side = (width.min(height) - 2.0 * MARGIN * scale).max(1.0).floor();
        PlotSquare {
            plot: [
                (left + (width - side) / 2.0).floor(),
                (top + (height - side) / 2.0).floor(),
                side,
                side,
            ],
        }
    }
    /// The 100 % and 200 % plots joined as one scope (#174): the Panel's area is one 2:1 region, the plots are equal
    /// squares edge to edge with no gap, sized from the smaller of half the width and the height with the margin
    /// taken once, and the pair is centred as a unit.
    pub fn pair([left, top, width, height]: [f32; 4], scale: f32) -> [PlotSquare; 2] {
        let side = ((width / 2.0).min(height) - 2.0 * MARGIN * scale)
            .max(1.0)
            .floor();
        let first = (left + (width - 2.0 * side) / 2.0).floor();
        let y = (top + (height - side) / 2.0).floor();
        [
            PlotSquare {
                plot: [first, y, side, side],
            },
            PlotSquare {
                plot: [first + side, y, side, side],
            },
        ]
    }
    pub fn centre(&self) -> [f32; 2] {
        [
            self.plot[0] + self.plot[2] / 2.0,
            self.plot[1] + self.plot[3] / 2.0,
        ]
    }
    /// Pixels from the middle to the plot's edge.
    pub fn radius(&self) -> f32 {
        self.plot[2] / 2.0
    }
    /// Where the colour `cb`, `cr` is plotted at `zoom` (Cr is up).
    pub fn position(&self, cb: f64, cr: f64, zoom: Zoom) -> [f32; 2] {
        let [x, y] = self.centre();
        let k = self.radius() as f64 / zoom.half_extent();
        [x + (cb * k) as f32, y - (cr * k) as f32]
    }
    /// Pixels from the middle to the outer ring, the same at either zoom.
    pub fn ring_radius(&self) -> f32 {
        (RING / HALF_EXTENT) as f32 * self.radius()
    }
}

/// What the Panel measured: the 100 % plot's bins and the 200 % plot's.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorscopePlots {
    pub x1: VectorscopeCounts,
    pub x2: VectorscopeCounts,
}

/// How many pixels of the picture landed in each bin: the vectorscope's contents. Bin (0, 0) is at the top left
/// of the plot.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorscopeCounts {
    half_extent: f64,
    counts: Vec<u32>,
    /// Pixels beyond the outer ring (clipping), by hue angle: 720 bins from -180 degrees counter-clockwise.
    clipped: Vec<u32>,
}

impl VectorscopeCounts {
    /// Pixels in the bin `x` from the left and `y` from the top.
    pub fn at(&self, x: u32, y: u32) -> u32 {
        self.counts[(y * BINS + x) as usize]
    }
    /// Pixels beyond the outer ring, the same at either zoom: clipping.
    pub fn clipped_total(&self) -> u64 {
        self.clipped.iter().map(|&c| c as u64).sum()
    }
    /// The hue angle (degrees, 0 at +Cb, counter-clockwise) of the clipping bin with the most pixels, if any.
    pub fn clipped_peak_degrees(&self) -> Option<f64> {
        let (best, at) =
            self.clipped.iter().enumerate().fold(
                (0, 0),
                |(b, a), (i, &c)| if c > b { (c, i) } else { (b, a) },
            );
        (best > 0).then(|| (at as f64 + 0.5) / 720.0 * 360.0 - 180.0)
    }
    /// Every pixel counted on the plot.
    pub fn total(&self) -> u64 {
        self.counts.iter().map(|&c| c as u64).sum()
    }
    /// The bin with the most pixels, as (x, y); the first if tied.
    pub fn peak_bin(&self) -> (u32, u32) {
        let (mut best, mut at) = (0, 0);
        for (i, &c) in self.counts.iter().enumerate() {
            if c > best {
                (best, at) = (c, i);
            }
        }
        (at as u32 % BINS, at as u32 / BINS)
    }
    /// The Cb and Cr at the middle of bin (`x`, `y`).
    pub fn centre_of(&self, x: u32, y: u32) -> [f64; 2] {
        let to = |i: u32| (i as f64 + 0.5) / BINS as f64 * 2.0 - 1.0;
        [to(x) * self.half_extent, -to(y) * self.half_extent]
    }
    /// The bin that holds `cb`, `cr`, if it is inside the plot.
    pub fn bin_of(&self, cb: f64, cr: f64) -> Option<(u32, u32)> {
        let (u, v) = (
            cb / self.half_extent * 0.5 + 0.5,
            0.5 - cr / self.half_extent * 0.5,
        );
        ((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v))
            .then_some(((u * BINS as f64) as u32, (v * BINS as f64) as u32))
    }
    /// Pixels in the 3 x 3 bins around the bin that holds `cb`, `cr`.
    pub fn near(&self, cb: f64, cr: f64) -> u32 {
        let Some((x, y)) = self.bin_of(cb, cr) else {
            return 0;
        };
        let mut sum = 0;
        for yy in y.saturating_sub(1)..=(y + 1).min(BINS - 1) {
            for xx in x.saturating_sub(1)..=(x + 1).min(BINS - 1) {
                sum += self.at(xx, yy);
            }
        }
        sum
    }
}

const MEASURE_SHADER: &str = r#"
struct Params {
    weights: vec4<f32>,   // luma weights for R, G, B
    size: vec4<u32>,      // picture width, height
    scale: vec4<f32>,     // 1 / half extent at 100 %, Cb per (B - Y), Cr per (R - Y), 1 / half extent at 200 %
    tonal: vec4<f32>,     // the tonal range plotted (0 all, 1 shadows, 2 mids, 3 highlights), where shadows end, where highlights begin
    chart: vec4<f32>,     // Chart mode: 1 plots only the chart's sample windows, the share of a patch each covers, 1 if the frame's first row is the bottom
    unmap0: vec4<f32>,    // the chart's picture-to-chart map, row by row (a 3 x 3)
    unmap1: vec4<f32>,
    unmap2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var frame: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> bins: array<atomic<u32>>;

const BINS: f32 = 1024.0;
const RING: f32 = 0.6;   // the outer ring, in Cb/Cr: past it, a colour is clipping

@compute @workgroup_size(16, 16)
fn measure(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.size.x || id.y >= params.size.y) {
        return;
    }
    // Chart mode plots only the pixels inside the 24 sample windows: where the pixel's centre is on the chart, and
    // whether that is inside the middle `share` of its cell.
    if (params.chart.x > 0.5) {
        let row = select(f32(id.y), f32(params.size.y) - 1.0 - f32(id.y), params.chart.z > 0.5);
        let at = vec3<f32>(f32(id.x) + 0.5, row + 0.5, 1.0);
        let w = dot(params.unmap2.xyz, at);
        if (abs(w) < 1.0e-20) {
            return;
        }
        let chart = vec2<f32>(dot(params.unmap0.xyz, at), dot(params.unmap1.xyz, at)) / w;
        if (chart.x < 0.0 || chart.x > 1.0 || chart.y < 0.0 || chart.y > 1.0) {
            return;
        }
        let cell = fract(vec2<f32>(chart.x * 6.0, chart.y * 4.0));
        let margin = (1.0 - params.chart.y) / 2.0;
        if (cell.x < margin || cell.x > 1.0 - margin || cell.y < margin || cell.y > 1.0 - margin) {
            return;
        }
    }
    let rgb = textureLoad(frame, vec2<u32>(id.x, id.y), 0).rgb;
    let y = dot(rgb, params.weights.xyz);
    // A tonal range plots, and counts for clipping, only the pixels whose luma is in it (a luma that is not a number is in none).
    let tonal = u32(params.tonal.x);
    if ((tonal == 1u && !(y < params.tonal.y)) || (tonal == 2u && !(y >= params.tonal.y && y < params.tonal.z)) || (tonal == 3u && !(y >= params.tonal.z))) {
        return;
    }
    // One pass, two plots: the 100 % bins first, then the 200 % bins.
    for (var k = 0u; k < 2u; k++) {
        let zoom = select(params.scale.x, params.scale.w, k == 1u);
        let u = (rgb.b - y) * params.scale.y * zoom * 0.5 + 0.5;
        let v = 0.5 - (rgb.r - y) * params.scale.z * zoom * 0.5;
        if (u >= 0.0 && u < 1.0 && v >= 0.0 && v < 1.0) {
            atomicAdd(&bins[k * 1048576u + u32(v * BINS) * 1024u + u32(u * BINS)], 1u);
        }
    }
    // Clipping: a colour beyond the furthest a full-strength bar reaches, whatever the zoom, is counted by its hue angle
    // after the plot's bins. (Not a number, or too far to place: not counted.)
    let cb = (rgb.b - y) * params.scale.y;
    let cr = (rgb.r - y) * params.scale.z;
    let reach = length(vec2<f32>(cb, cr));
    if (reach == reach && reach > RING && reach < 1.0e6) {
        let turn = (atan2(cr, cb) + 3.14159265) / 6.2831853;
        atomicAdd(&bins[2097152u + min(u32(turn * 720.0), 719u)], 1u);
    }
}
"#;

/// Hue-angle bins for clipping, after the plot's bins.
const CLIP_BINS: u32 = 720;
const PARAMS_BYTES: u64 = 128;
const CHART_UNIFORM_BYTES: u64 = 1184;
const DRAW_UNIFORM_BYTES: u64 = 240;

const DRAW_SHADER: &str = r#"
struct Placement {
    clip: vec4<f32>,      // the panel in clip space: left, top, right, bottom
    plot: vec4<f32>,      // the square plot in pixels: left, top, width, height
    info: vec4<f32>,      // half extent (Cb/Cr), trace gain, pixels counted, device pixels per logical pixel
    opts: vec4<f32>,      // skin line on, its cos and sin, target box half size (Cb/Cr)
    rings: vec4<f32>,     // the outer ring as a fraction of the plot's radius, soft spread in device pixels (0 off), where this plot's bins start, mono trace on
    targets: array<vec4<f32>, 6>,   // Cb, Cr of each colour target, then Cb, Cr of its second box (the same again when there is one set)
    weights: vec4<f32>,   // luma weights for R, G, B, to turn a position back into a colour, the graticule gain
    join: vec4<f32>,      // the joined pair's divider: 1 on the right edge, -1 on the left, 0 none
    hue_vectors: vec4<f32>, // x: the hue-vector spokes on (1) or off (0)
    chart: vec4<f32>,     // Chart mode: x on (the bar targets go), y this draw also draws the strip of numbers, z the smallest box half side in device pixels
};
// Chart mode's 24 patches: x, y the target's Cb/Cr, z half the box side (Cb/Cr), w 0 none, 1 drawn, 2 drawn and flagged;
// the reference colour and the measured colour (code values) with 1 in w when there is one.
struct Patch {
    pos: vec4<f32>,
    reference: vec4<f32>,
    measured: vec4<f32>,
};
struct Chart {
    grid: vec4<f32>,      // the strip's left, top and one cell's width and height in device pixels (width 0: no strip)
    flag: vec4<f32>,      // the flag colour, the padding round a swatch in device pixels
    patches: array<Patch, 24>,
};
@group(0) @binding(0) var<uniform> placement: Placement;
@group(0) @binding(1) var<storage, read> bins: array<u32>;
@group(0) @binding(2) var<uniform> chart_data: Chart;

const BINS: u32 = 1024u;
// The plot, grid and trace greys and the phosphor response are the scope shader library's; the skin-tone line is
// a neutral grey too, and only the trace and the colour targets carry colour.
const MARK: vec3<f32> = vec3<f32>(0.30, 0.30, 0.30);
// Targets and trace are tinted by the colour they stand for: the six bars, red, yellow, green, cyan, magenta, blue.
const BARS: array<vec3<f32>, 6> = array<vec3<f32>, 6>(
    vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(1.0, 1.0, 0.0), vec3<f32>(0.0, 1.0, 0.0),
    vec3<f32>(0.0, 1.0, 1.0), vec3<f32>(1.0, 0.0, 1.0), vec3<f32>(0.0, 0.0, 1.0));
// How strongly the trace is tinted: its chroma is boosted so that a small saturation still reads as its hue.
const TINT_BOOST: f32 = 2.0;
const TINT_LUMA: f32 = 0.7;

// The colour of a spot on the plot (Cb, Cr): the hue and saturation that put pixels there, at a fixed luma and
// scaled so its strongest channel is full. The middle of the plot is white.
fn tint(cb: f32, cr: f32) -> vec3<f32> {
    let w = placement.weights.xyz;
    let r = TINT_LUMA + cr * TINT_BOOST * 2.0 * (1.0 - w.x);
    let b = TINT_LUMA + cb * TINT_BOOST * 2.0 * (1.0 - w.z);
    let g = (TINT_LUMA - w.x * r - w.z * b) / w.y;
    let c = clamp(vec3<f32>(r, g, b), vec3<f32>(0.0), vec3<f32>(1.0));
    return c / max(max(c.r, c.g), max(c.b, 0.001)) * 0.95;
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32(index & 1u), f32((index >> 1u) & 1u));
    return vec4<f32>(mix(placement.clip.x, placement.clip.z, corner.x), mix(placement.clip.y, placement.clip.w, corner.y), 0.0, 1.0);
}

// Pixels counted in the bins under the plot pixel `p` (from the plot's top left).
fn density(p: vec2<f32>) -> f32 {
    let side = placement.plot.z;
    let first = vec2<f32>(floor(p.x / side * f32(BINS)), floor(p.y / side * f32(BINS)));
    let n = u32(max(1.0, ceil(f32(BINS) / side)));
    var sum = 0.0;
    for (var j = 0u; j < n; j++) {
        for (var i = 0u; i < n; i++) {
            let x = u32(first.x) + i;
            let y = u32(first.y) + j;
            if (x < BINS && y < BINS) {
                sum += f32(bins[u32(placement.rings.z) + y * BINS + x]);
            }
        }
    }
    return sum;
}

// How bright the trace is for a count: a phosphor-style response, 1 - exp(-gain * density), where density is
// relative to the picture spread evenly over a twentieth of the plot, so the look does not change with the Panel's
// size or the picture's. Stray pixels stay visible but faint (never below 8 %).
fn brightness(v: f32) -> f32 {
    let even = max(placement.info.z / (placement.plot.z * placement.plot.w * 0.05), 1.0e-3);
    return phosphor(4.0 * placement.info.y, v, even, 0.08);
}

// The density under a plot pixel, spread a little over its neighbours (about 1 device pixel) when the soft spread
// is on, so the trace reads as smooth tone instead of speckle.
fn soft_density(p: vec2<f32>) -> f32 {
    if (placement.rings.y <= 0.0) {
        return density(p);
    }
    var sum = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let w = (2.0 - abs(f32(i))) * (2.0 - abs(f32(j))) / 16.0;
            let q = p + vec2<f32>(f32(i), f32(j)) * spread_step(placement.info.w) * placement.rings.y;
            if (q.x >= 0.0 && q.y >= 0.0 && q.x < placement.plot.z && q.y < placement.plot.w) {
                sum += w * density(q);
            }
        }
    }
    return sum;
}

// One cell of Chart mode's strip: the patch's reference over its measured colour as a split swatch (the delta E
// beside it is text), and a bar under a flagged patch's cell. `rel` is from the strip's top left.
fn strip_cell(rel: vec2<f32>, g: vec4<f32>) -> vec3<f32> {
    let column = min(u32(rel.x / g.z), 5u);
    let row = min(u32(rel.y / g.w), 3u);
    let cell = chart_data.patches[row * 6u + column];
    let local = rel - vec2<f32>(f32(column) * g.z, f32(row) * g.w);
    let pad = chart_data.flag.w;
    let side = g.w - 2.0 * pad;
    var colour = PLOT;
    if (local.x >= pad && local.x < pad + side && local.y >= pad && local.y < pad + side) {
        if (local.y < pad + side * 0.5) {
            if (cell.reference.w > 0.5) {
                colour = clamp(cell.reference.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
            }
        } else if (cell.measured.w > 0.5) {
            colour = clamp(cell.measured.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
        } else {
            colour = graticule(GRID, placement.weights.w);
        }
    }
    if (cell.pos.w > 1.5 && local.y >= g.w - pad) {
        colour = chart_data.flag.rgb;
    }
    return colour;
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = floor(position.xy);
    if (placement.chart.y > 0.5) {
        let g = chart_data.grid;
        let rel = p - g.xy;
        if (g.z > 0.0 && rel.x >= 0.0 && rel.y >= 0.0 && rel.x < 6.0 * g.z && rel.y < 4.0 * g.w) {
            return vec4<f32>(strip_cell(rel, g), 1.0);
        }
    }
    let plot = placement.plot;
    if (p.x < plot.x || p.y < plot.y || p.x >= plot.x + plot.z || p.y >= plot.y + plot.w) {
        discard;
    }
    let radius = plot.z / 2.0;
    let q = p + vec2<f32>(0.5, 0.5) - vec2<f32>(plot.x + radius, plot.y + radius);   // from the middle, y down
    let half_line = 0.5 * max(1.0, placement.info.w);
    let r = length(q);
    var base = PLOT;
    let outer = placement.rings.x * radius;
    if (abs(q.x) <= half_line || abs(q.y) <= half_line || abs(r - outer / 2.0) <= half_line) {
        base = graticule(GRID, placement.weights.w);
    }
    // The outer ring is a hue wheel: each point is the colour that lands there, muted so it never competes with the
    // trace (the graticule brightness scales the muting, to at most 0.9 so the clipping marks stay the brightest).
    if (abs(r - outer) <= half_line * 2.0) {
        let d = q / max(r, 0.001);
        base = tint(d.x * 0.5, -d.y * 0.5) * min(0.7 * placement.weights.w, 0.9);
    }
    // Clipping: where colours beyond the 100 % bars have this hue, the ring is thicker and brighter, at either zoom.
    if (abs(r - outer) <= half_line * 5.0) {
        let turn = (atan2(-q.y, q.x) + 3.14159265) / 6.2831853;
        let at = i32(min(turn * 720.0, 719.0));
        var clipped = 0u;
        for (var j = -2; j <= 2; j++) {
            clipped += bins[2097152u + u32((at + j + 720) % 720)];
        }
        if (clipped > 0u) {
            let d = q / max(r, 0.001);
            base = tint(d.x * 0.5, -d.y * 0.5) * 0.95;
        }
    }
    // Hue vectors: a quiet spoke from the middle to each colour target, along the angle of its boxes.
    if (placement.hue_vectors.x > 0.5 && placement.chart.x < 0.5) {
        let kk = radius / placement.info.x;
        for (var i = 0u; i < 6u; i++) {
            let far = select(placement.targets[i].xy, placement.targets[i].zw, length(placement.targets[i].zw) > length(placement.targets[i].xy));
            let end = vec2<f32>(far.x * kk, -far.y * kk);
            let reach = length(end);
            let dir = end / max(reach, 0.001);
            let along = dot(q, dir);
            let across = abs(q.x * dir.y - q.y * dir.x);
            if (along > 0.0 && along <= reach && across <= half_line) {
                base = graticule(GRID, placement.weights.w);
            }
        }
    }
    // The skin-tone line, from the middle to the outer ring.
    if (placement.opts.x > 0.5) {
        let dir = vec2<f32>(placement.opts.y, -placement.opts.z);
        let along = dot(q, dir);
        let across = abs(q.x * dir.y - q.y * dir.x);
        if (along > 0.0 && along <= outer && across <= half_line * 1.5) {
            base = graticule(MARK, placement.weights.w);
        }
    }
    // The colour targets: a box around each.
    let k = radius / placement.info.x;
    let half_box = placement.opts.w * k;
    for (var i = 0u; i < 6u; i++) {
        for (var s = 0u; s < 2u; s++) {
            if (placement.chart.x > 0.5) {
                continue;
            }
            let t = select(placement.targets[i].xy, placement.targets[i].zw, s == 1u);
            let c = vec2<f32>(t.x * k, -t.y * k);
            let d = max(abs(q.x - c.x), abs(q.y - c.y));
            if (d <= half_box + half_line && d > half_box - half_line) {
                base = BARS[i] * min(0.7 * placement.weights.w, 0.9);
            }
        }
    }
    // Chart mode: a square target box for each of the 24 patches, in the tint of where it stands; a flagged patch's box
    // is heavier and in the flag colour.
    if (placement.chart.x > 0.5) {
        for (var i = 0u; i < 24u; i++) {
            let t = chart_data.patches[i];
            if (t.pos.w < 0.5) {
                continue;
            }
            let flagged = t.pos.w > 1.5;
            let c = vec2<f32>(t.pos.x * k, -t.pos.y * k);
            let half = max(t.pos.z * k, placement.chart.z);
            let d = max(abs(q.x - c.x), abs(q.y - c.y));
            let line = select(half_line, half_line * 2.0, flagged);
            if (d <= half + line && d > half - line) {
                base = select(tint(t.pos.x, t.pos.y) * min(0.7 * placement.weights.w, 0.9), chart_data.flag.rgb, flagged);
            }
        }
    }
    let rel = p - plot.xy;
    let shown = brightness(soft_density(rel));
    var trace = TRACE;
    if (shown > 0.0) {
        let spot = (p - plot.xy + vec2<f32>(0.5, 0.5)) / plot.z;
        if (placement.rings.w < 0.5) {
            trace = tint((spot.x - 0.5) * 2.0 * placement.info.x, (0.5 - spot.y) * 2.0 * placement.info.x);
        }
    }
    var colour = mix(base, trace, shown);
    // The joined pair's divider, drawn last so no target box or trace pixel breaks it: a line on the edge that touches
    // the other plot, in the graticule tone. Each plot draws its own half, the same width.
    if (placement.join.x != 0.0 && abs(q.x - placement.join.x * radius) <= half_line) {
        colour = graticule(GRID, placement.weights.w);
    }
    return vec4<f32>(colour, 1.0);
}
"#;

struct State {
    bins: wgpu::Buffer,
    /// Pixels in the last frame measured, for the brightness scale.
    pixels: u32,
    bound: Option<(u64, wgpu::BindGroup)>,
    draw_bound: Option<[wgpu::BindGroup; 2]>,
    measured: bool,
}

/// The vectorscope Panel's GPU state, for both plots. Cheap to clone: the Feed thread measures through one clone while the
/// window thread draws through another.
#[derive(Clone)]
pub struct Vectorscope {
    device: wgpu::Device,
    queue: wgpu::Queue,
    measure: wgpu::ComputePipeline,
    params: wgpu::Buffer,
    draw: wgpu::RenderPipeline,
    /// One per plot: 100 % then 200 %.
    placement: [wgpu::Buffer; 2],
    config: Arc<Mutex<Config>>,
    state: Arc<Mutex<State>>,
    /// Chart mode (#329): this Panel's choices, the shared switch and this Panel's id, the targets last made, and the
    /// strip's and the patches' uniform.
    chart: Arc<Mutex<ChartConfig>>,
    seat: Arc<Mutex<Seat>>,
    chart_cache: Arc<Mutex<Cache>>,
    chart_buffer: wgpu::Buffer,
}

impl Vectorscope {
    /// For tests: both plots' counts, read back from the GPU.
    pub fn plots(&self) -> VectorscopePlots {
        VectorscopePlots {
            x1: self.counts(Zoom::X1),
            x2: self.counts(Zoom::X2),
        }
    }

    /// `target`: the format of what [`Display::draw`] draws into.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
    ) -> Vectorscope {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vectorscope measure"),
            source: wgpu::ShaderSource::Wgsl(MEASURE_SHADER.into()),
        });
        let measure = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("vectorscope measure"),
            layout: None,
            module: &shader,
            entry_point: Some("measure"),
            compilation_options: Default::default(),
            cache: None,
        });
        let uniform = |label, size| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("vectorscope draw"),
            source: wgpu::ShaderSource::Wgsl(crate::scope_shader::with_library(DRAW_SHADER).into()),
        });
        let draw = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vectorscope draw"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(target.into())],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: None,
        });
        let bins = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vectorscope bins"),
            size: (2 * BINS as u64 * BINS as u64 + CLIP_BINS as u64) * 4,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Vectorscope {
            device: device.clone(),
            queue: queue.clone(),
            measure,
            params: uniform("vectorscope params", PARAMS_BYTES),
            draw,
            placement: [
                uniform("vectorscope placement 100 %", DRAW_UNIFORM_BYTES),
                uniform("vectorscope placement 200 %", DRAW_UNIFORM_BYTES),
            ],
            config: Arc::new(Mutex::new(Config {
                measurement: Measurement::default(),
                bars: [0.75, 1.0],
                skin_line: true,
                hue_vectors: false,
                gain: 1.0,
                graticule: 1.0,
                spread: SPREAD_AMOUNT.default,
                plots: Plots::Both,
                mono: false,
                tonal: Tonal::All,
            })),
            state: Arc::new(Mutex::new(State {
                bins,
                pixels: 0,
                bound: None,
                draw_bound: None,
                measured: false,
            })),
            chart: Arc::new(Mutex::new(ChartConfig::default())),
            seat: Arc::new(Mutex::new(None)),
            chart_cache: Arc::new(Mutex::new(Cache::default())),
            chart_buffer: uniform("vectorscope chart", CHART_UNIFORM_BYTES),
        }
    }

    fn config(&self) -> Config {
        *self.config.lock().unwrap()
    }

    /// What Chart mode shows now: off, a reason there is nothing to show, or the 24 targets with each patch's
    /// delta E. Made from the chart probe's latest readings.
    pub fn chart_readout(&self) -> ChartState {
        let config = self.chart.lock().unwrap().clone();
        let mode = self.seat.lock().unwrap().as_ref().map(|(m, _)| m.clone());
        let probe = mode.as_ref().and_then(|m| m.probe_if_made());
        let inputs = Inputs {
            config: &config,
            mode: mode.as_ref(),
            probe: probe.as_ref(),
            weights: self.config().measurement.weights(),
        };
        ChartState::read(&inputs, &mut self.chart_cache.lock().unwrap())
    }

    /// Read what was measured back from the GPU (waits for it): for tests and diagnostics, not per frame.
    pub fn counts(&self, zoom: Zoom) -> VectorscopeCounts {
        let state = self.state.lock().unwrap();
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vectorscope readback"),
            size: state.bins.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&state.bins, 0, &readback, 0, None);
        self.queue.submit([encoder.finish()]);
        readback.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("the GPU finishes");
        let all: Vec<u32> =
            bytemuck::cast_slice(&readback.get_mapped_range(..).expect("mapped")).to_vec();
        let first = zoom.first_bin();
        let clipped = &all[2 * (BINS * BINS) as usize..];
        VectorscopeCounts {
            half_extent: zoom.half_extent(),
            counts: all[first..first + (BINS * BINS) as usize].to_vec(),
            clipped: clipped.to_vec(),
        }
    }

    /// The quiet label (ADR 0007): the Measured Space and weights in use, the targets, and the skin-tone
    /// angle, which was measured in Resolve 21.2 (#60).
    fn make_label(&self) -> String {
        let config = self.config();
        let m = config.measurement;
        let [r, g, b] = m.weights();
        let name = m.space.name();
        let space = if m.assumed {
            format!("{name} assumed, measured as sent, unconverted")
        } else {
            name.to_string()
        };
        let shown = match config.plots {
            Plots::Both => "100 % and 200 %",
            Plots::Only(Zoom::X1) => "100 %",
            Plots::Only(Zoom::X2) => "200 %",
        };
        let percent = |level: f64| format!("{} %", (level * 100.0).round());
        let targets = if config.bars[0] == config.bars[1] {
            percent(config.bars[0])
        } else {
            format!(
                "{} and {}",
                percent(config.bars[0]),
                percent(config.bars[1])
            )
        };
        let chart = self.chart.lock().unwrap().clone();
        let mut label = if chart.on {
            let exposure = match self.chart_readout() {
                ChartState::Ready(ready) => {
                    format!(" ({:+.1} stops)", ready.targets.exposure_stops)
                }
                _ => String::new(),
            };
            format!(
                "Vectorscope {shown}  ·  Cb/Cr  ·  {space}  ·  Y = {r:.4} R + {g:.4} G + {b:.4} B {}  ·  Chart: {}, middle {} % of each patch  ·  targets in this Colour Setup at an exposure fitted on neutral 5{exposure}, boxes about ±{} delta E 2000",
                m.weights_how(),
                crate::vectorscope_chart::edition_name(chart.edition),
                (chart.share * 100.0).round(),
                crate::chart_reference::TOLERANCE_DE
            )
        } else {
            format!(
                "Vectorscope {shown}  ·  Cb/Cr  ·  {space}  ·  Y = {r:.4} R + {g:.4} G + {b:.4} B {}  ·  {targets} targets  ·  colours beyond the 100 % bars mark the ring",
                m.weights_how()
            )
        };
        if let Some(tonal) = config.tonal.tag() {
            label += &format!(
                "  ·  {tonal}: Luma below 30 % (shadows), 30 % to below 70 % (mids), 70 % and up (highlights); clipping counts only these pixels"
            );
        }
        if config.skin_line {
            label += &format!(
                "  ·  skin-tone line {SKIN_TONE_LINE_DEGREES}° (as Resolve 21.2 draws it)"
            );
        }
        label
    }
}

impl Display for Vectorscope {
    fn name(&self) -> &'static str {
        NAME
    }

    fn on_frame(&self, encoder: &mut wgpu::CommandEncoder, frame: &GpuFrame) {
        let w = self.config().measurement.weights();
        let mut params = [0u8; PARAMS_BYTES as usize];
        params[..16].copy_from_slice(bytemuck::cast_slice(&[
            w[0] as f32,
            w[1] as f32,
            w[2] as f32,
            0.0,
        ]));
        params[16..24].copy_from_slice(bytemuck::cast_slice(&[frame.width, frame.height]));
        params[32..48].copy_from_slice(bytemuck::cast_slice(&[
            (1.0 / Zoom::X1.half_extent()) as f32,
            (1.0 / (2.0 * (1.0 - w[2]))) as f32,
            (1.0 / (2.0 * (1.0 - w[0]))) as f32,
            (1.0 / Zoom::X2.half_extent()) as f32,
        ]));
        params[48..64].copy_from_slice(bytemuck::cast_slice(&[
            self.config().tonal.code() as f32,
            SHADOWS_BELOW as f32,
            HIGHLIGHTS_FROM as f32,
            0.0,
        ]));
        // Chart mode plots only the chart's sample windows; with no chart drawn there is nothing to plot.
        let mut chart_plotted = true;
        let chart = self.chart.lock().unwrap().clone();
        if chart.on {
            let quad = self
                .seat
                .lock()
                .unwrap()
                .as_ref()
                .and_then(|(mode, _)| mode.probe_if_made())
                .and_then(|p| p.quad());
            match quad.and_then(|q| q.homography()) {
                Some(h) => {
                    let m = h.inverse_matrix();
                    let head = [
                        1.0f32,
                        chart.share as f32,
                        if frame.bottom_up { 1.0 } else { 0.0 },
                        0.0,
                    ];
                    params[64..80].copy_from_slice(bytemuck::cast_slice(&head));
                    for row in 0..3 {
                        let at = 80 + row * 16;
                        let r = [
                            m[row * 3] as f32,
                            m[row * 3 + 1] as f32,
                            m[row * 3 + 2] as f32,
                            0.0,
                        ];
                        params[at..at + 16].copy_from_slice(bytemuck::cast_slice(&r));
                    }
                }
                None => chart_plotted = false,
            }
        }
        self.queue.write_buffer(&self.params, 0, &params);

        let mut state = self.state.lock().unwrap();
        state.pixels = frame.width * frame.height;
        state.measured = true;
        if state
            .bound
            .as_ref()
            .is_none_or(|(id, _)| *id != frame.texture_id)
        {
            let view = frame.texture.create_view(&Default::default());
            let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("vectorscope measure"),
                layout: &self.measure.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.params.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: state.bins.as_entire_binding(),
                    },
                ],
            });
            state.bound = Some((frame.texture_id, bind_group));
        }
        encoder.clear_buffer(&state.bins, 0, None);
        if !chart_plotted {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("vectorscope measure"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.measure);
        pass.set_bind_group(0, &state.bound.as_ref().unwrap().1, &[]);
        pass.dispatch_workgroups(frame.width.div_ceil(16), frame.height.div_ceil(16), 1);
    }

    fn configure(&self, context: &DisplayContext) {
        let get = |key: &str| context.settings.get(key).map(String::as_str);
        let chart = ChartConfig::read(
            |key| context.settings.get(key).cloned(),
            context.colour_setup.as_ref().map(|k| k.setup.clone()),
        );
        if let Some((mode, id)) = &*self.seat.lock().unwrap() {
            mode.want(*id, chart.on);
            if chart.on {
                let probe = mode.probe(&self.device);
                if (probe.window_share() - chart.share).abs() > 1e-9 {
                    probe.set_window_share(chart.share);
                }
            }
        }
        *self.chart.lock().unwrap() = chart;
        *self.config.lock().unwrap() = Config {
            measurement: crate::output_conversion::measurement(
                context.colour_setup.clone(),
                context.luma,
            ),
            bars: match get(TARGETS_SETTING) {
                Some("75") => [0.75; 2],
                Some("100") => [1.0; 2],
                _ => [0.75, 1.0],
            },
            skin_line: get(SKIN_LINE_SETTING) != Some("off"),
            hue_vectors: get(GRATICULE_STYLE_SETTING) == Some("hue-vectors"),
            spread: SPREAD_AMOUNT.read(get(SPREAD_SETTING)),
            plots: Plots::from_setting(get(PLOTS_SETTING)),
            mono: get(MONO_SETTING) == Some("on"),
            tonal: Tonal::from_setting(get(TONAL_SETTING)),
            gain: BRIGHTNESS_AMOUNT.read(get(BRIGHTNESS_SETTING)) / 100.0,
            graticule: crate::scope_shader::graticule_gain(get(
                crate::scope_shader::GRATICULE_SETTING,
            )),
        };
    }

    fn setting_defs(&self) -> &'static [SettingDef] {
        &SETTINGS
    }

    fn toolbar_defs(&self) -> &'static [ToolbarDef] {
        &TOOLBAR
    }

    /// The popover offers the chart's own choices only while Chart mode is on, and not the bar targets, which
    /// Chart mode drops.
    fn offered_defs(&self) -> Vec<SettingDef> {
        let on = self.chart.lock().unwrap().on;
        SETTINGS
            .iter()
            .filter(|d| match d.key {
                CHART_EDITION_SETTING | CHART_WINDOW_SETTING => on,
                TARGETS_SETTING => !on,
                _ => true,
            })
            .copied()
            .collect()
    }

    fn chart_to(&self, mode: &crate::chart_mode::ChartMode, id: crate::display::PanelId) {
        *self.seat.lock().unwrap() = Some((mode.clone(), id));
        // Every Channel Viewer holds the one probe; made here too so the Vectorscope can read it.
        mode.probe(&self.device);
    }

    fn scale_texts(&self, area: [f32; 4], scale: f32) -> Vec<ScaleText> {
        let state = self.chart_readout();
        let layout = ChartLayout::new(area, scale);
        let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
        let message = state.message();
        if !message.is_empty() {
            // Where the strip of numbers goes when there is room for it, else the middle of the plots.
            let [left, top, width, height] = match layout.grid {
                Some([_, grid_top, _, cell]) => [area[0], grid_top, area[2], cell * 4.0],
                None => layout.plot_area,
            };
            let first = top + height / 2.0 - line * (message.len() as f32 - 1.0) / 2.0;
            return message
                .into_iter()
                .enumerate()
                .map(|(i, text)| ScaleText {
                    text,
                    left,
                    top: first + i as f32 * line,
                    width,
                    right_aligned: false,
                    centred: true,
                })
                .collect();
        }
        let ChartState::Ready(ready) = state else {
            return Vec::new();
        };
        let mut texts = Vec::new();
        let swatch = style::SPACE_CHART_CELL_HEIGHT * scale;
        for (i, delta) in ready.delta_e.iter().enumerate() {
            let (Some(delta), Some([left, top, w, h])) = (delta, layout.cell(i)) else {
                continue;
            };
            texts.push(ScaleText {
                text: format!("{delta:.1}"),
                left: left + swatch,
                top: top + h / 2.0,
                width: w - swatch,
                right_aligned: false,
                centred: false,
            });
        }
        texts
    }

    fn label(&self) -> String {
        self.make_label()
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, area: [f32; 4], surface: [f32; 2], scale: f32) {
        let mut state = self.state.lock().unwrap();
        let [_, _, width, height] = area;
        if !state.measured || width < 1.0 || height < 1.0 {
            return;
        }
        if state.draw_bound.is_none() {
            let group = |placement: &wgpu::Buffer| {
                self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("vectorscope draw"),
                    layout: &self.draw.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: placement.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: state.bins.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.chart_buffer.as_entire_binding(),
                        },
                    ],
                })
            };
            state.draw_bound = Some([group(&self.placement[0]), group(&self.placement[1])]);
        }
        let config = self.config();
        let clip = |px: f32, size: f32| px / size * 2.0 - 1.0;
        pass.set_pipeline(&self.draw);
        let joined = config.plots == Plots::Both;
        // Chart mode: the plots take the room above the strip of numbers, and the patches' uniform is made once.
        let chart = self.chart.lock().unwrap().clone();
        let readout = if chart.on {
            self.chart_readout()
        } else {
            ChartState::Off
        };
        let layout = ChartLayout::new(area, scale);
        let plot_area = if chart.on { layout.plot_area } else { area };
        let mut pixels = state.pixels as f32;
        if chart.on {
            let mut data = [0f32; (CHART_UNIFORM_BYTES / 4) as usize];
            if let Some([left, top, w, h]) = layout.grid {
                data[..4].copy_from_slice(&[left, top, w, h]);
            }
            let flag = style::STATUS_WARNING;
            data[4..8].copy_from_slice(&[
                flag[0],
                flag[1],
                flag[2],
                style::SPACE_CHART_SWATCH_PAD * scale,
            ]);
            if let ChartState::Ready(ready) = &readout {
                pixels = ready.window_pixels.max(1) as f32;
                for (i, t) in ready.targets.patches.iter().enumerate() {
                    let at = 8 + i * 12;
                    let drawn = if ready.flagged[i] { 2.0 } else { 1.0 };
                    data[at..at + 4].copy_from_slice(&[
                        t.cb as f32,
                        t.cr as f32,
                        ready.box_half[i] as f32,
                        drawn,
                    ]);
                    data[at + 4..at + 8].copy_from_slice(&[
                        t.output[0] as f32,
                        t.output[1] as f32,
                        t.output[2] as f32,
                        1.0,
                    ]);
                    if let Some(m) = ready.measured[i] {
                        data[at + 8..at + 12].copy_from_slice(&[
                            m[0] as f32,
                            m[1] as f32,
                            m[2] as f32,
                            1.0,
                        ]);
                    }
                }
            }
            self.queue
                .write_buffer(&self.chart_buffer, 0, bytemuck::cast_slice(&data));
        }
        for (zoom, square) in config.plots.squares(plot_area, scale) {
            let i = if zoom == Zoom::X1 { 0 } else { 1 };
            let [left, top, width, height] = square.plot;
            let mut placement = [0f32; (DRAW_UNIFORM_BYTES / 4) as usize];
            // The first plot's draw also covers the strip, which lies outside every plot.
            let strip = chart.on
                && layout.grid.is_some()
                && i == 0
                && matches!(readout, ChartState::Ready(_));
            let [clip_left, clip_top, clip_right, clip_bottom] = if strip {
                [area[0], area[1], area[0] + area[2], area[1] + area[3]]
            } else {
                [left, top, left + width, top + height]
            };
            placement[..4].copy_from_slice(&[
                clip(clip_left, surface[0]),
                -clip(clip_top, surface[1]),
                clip(clip_right, surface[0]),
                -clip(clip_bottom, surface[1]),
            ]);
            placement[4..8].copy_from_slice(&square.plot);
            placement[8..12].copy_from_slice(&[
                zoom.half_extent() as f32,
                config.gain,
                pixels,
                scale,
            ]);
            placement[56] = if chart.on { 1.0 } else { 0.0 };
            placement[57] = if strip { 1.0 } else { 0.0 };
            placement[58] = style::SPACE_CHART_MIN_BOX * scale;
            let angle = SKIN_TONE_LINE_DEGREES.to_radians();
            placement[12..16].copy_from_slice(&[
                if config.skin_line { 1.0 } else { 0.0 },
                angle.cos() as f32,
                angle.sin() as f32,
                TARGET_HALF as f32,
            ]);
            placement[16] = (RING / HALF_EXTENT) as f32;
            placement[17] = config.spread;
            placement[18] = zoom.first_bin() as f32;
            placement[19] = if config.mono { 1.0 } else { 0.0 };
            let weights = config.measurement.weights();
            for (set, level) in config.bars.iter().enumerate() {
                for (t, [cb, cr]) in bar_targets(weights, *level).iter().enumerate() {
                    placement[20 + t * 4 + set * 2] = *cb as f32;
                    placement[21 + t * 4 + set * 2] = *cr as f32;
                }
            }
            let w = config.measurement.weights();
            placement[44..48].copy_from_slice(&[
                w[0] as f32,
                w[1] as f32,
                w[2] as f32,
                config.graticule,
            ]);
            placement[48] = if !joined {
                0.0
            } else if zoom == Zoom::X1 {
                1.0
            } else {
                -1.0
            };
            placement[52] = if config.hue_vectors { 1.0 } else { 0.0 };
            self.queue
                .write_buffer(&self.placement[i], 0, bytemuck::cast_slice(&placement));
            pass.set_bind_group(0, &state.draw_bound.as_ref().unwrap()[i], &[]);
            pass.draw(0..4, 0..1);
        }
    }
}

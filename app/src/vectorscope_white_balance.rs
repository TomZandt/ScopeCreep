//! The Vectorscope - White Balance Panel (#335, ADR 0066): a Vectorscope plane for judging a cast on something that
//! should be neutral.
//!
//! Think of a gunsight rather than a map. The ordinary Vectorscope is the whole map of the picture's colour, where a
//! grey card is one faint dot at the middle. This Panel is the sight magnified onto that dot: it plots only the
//! pixels of one small patch, one dot each, and a cast shows as the cloud sitting off the cross.
//!
//! By default the patch is the box on a Channel Viewer (the picker). With the Chart chip on it is the six greys of the
//! chart drawn on a Channel Viewer instead, one cloud per grey, each with a fixed tolerance box at its target.
//!
//! This file holds the pure layout of the plot (this section) and the Panel itself (below).
use crate::display::ScaleText;
use crate::style;
use crate::vectorscope::PlotSquare;
use crate::white_balance_scale;

/// How much of the Cb/Cr plane the plot shows: the Cb or Cr at its edge. The Range slider (#345) is a zoom, the
/// edge as 1.25 to 20 times the tolerance circle (2 by default, so the circle sits half way out and a real cast is a
/// clear offset); Full, the Vectorscope's own plane, is a separate switch (ADR 0066).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range(f64);

impl Range {
    /// The Vectorscope's own plane at 100 %: what the Full switch shows.
    pub const FULL: Range = Range(white_balance_scale::FULL_EDGE);

    /// A plot whose edge is `half_extent` of Cb or Cr.
    pub fn new(half_extent: f64) -> Range {
        Range(half_extent)
    }

    pub fn half_extent(self) -> f64 {
        self.0
    }
}

/// A rectangle (left, top, width, height, device pixels) and its rgba.
pub type Piece = ([f32; 4], [f32; 4]);

/// One cloud: the pixels as Cb and Cr, and the colour its dots are drawn in.
#[derive(Clone, Debug, PartialEq)]
pub struct Cloud {
    pub points: Vec<[f32; 2]>,
    pub colour: style::Rgb,
}

/// A tolerance box: the square round `target` (Cb, Cr) that stands for the colour tolerance, `half` of its side in
/// Cb/Cr, drawn in `colour` (its patch's own grey, so a box and its cloud are told together). Red and heavier when
/// the patch is beyond it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToleranceBox {
    pub target: [f64; 2],
    pub half: f64,
    pub flagged: bool,
    pub colour: style::Rgb,
}

/// The tolerance circle: `radius` in Cb/Cr round the cross, in the accent while the cloud's average is `inside` it and
/// red when it is not (the chart boxes' traffic-light colours).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub radius: f64,
    pub inside: bool,
    /// The circle's delta E 2000, written beside it.
    pub tolerance: f64,
}

/// What the plot draws, laid out once for the Panel's pass and its tests.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The plot's square: where a Cb and Cr land is the plot's own arithmetic (Cr is up).
    pub plot: PlotSquare,
    /// The graticule, the clouds and the boxes, in drawing order (later over earlier).
    pub pieces: Vec<Piece>,
    /// The six hue letters, R Y G C M B, and nothing else.
    pub texts: Vec<ScaleText>,
    /// The tolerance circle's radius in device pixels, when it is drawn.
    pub circle: Option<f32>,
}

/// Dots along the ring.
const RING_DOTS: usize = 180;
/// Most cloud rectangles drawn in all: `FlatRects` holds [`crate::flat_rects::MAX_RECTS`] in all, and the graticule,
/// the boxes and the circle take the rest (a const assertion below keeps the two in step).
const MAX_DOTS: usize = 6000;
/// A point is two halo bars and a core.
const PIECES_A_DOT: usize = 3;
const _: () = assert!(
    MAX_DOTS + MAX_RING_DOTS * PIECES_A_DOT <= crate::flat_rects::MAX_RECTS,
    "the cloud and the ring must leave FlatRects room for the graticule and boxes"
);
/// Most dots in a ring: the tolerance circle on a big plot.
const MAX_RING_DOTS: usize = 400;

/// The plot in a Panel's content `area` at `scale` device pixels per logical pixel, for the Measured Space's luma
/// `weights`: a graticule (a cross and one ring
/// half way to the edge), each cloud as one dot per cell (so a flat patch is one dot, not thousands of
/// rectangles), each tolerance box, and the six hue letters at the rim. A pixel beyond the range is drawn on the
/// plot's edge in its own direction (as the Vectorscope marks a colour beyond its ring), so a cast bigger than the
/// range is a cloud on the rim, not an empty plot.
pub fn layout(
    area: [f32; 4],
    scale: f32,
    range: Range,
    weights: [f64; 3],
    clouds: &[Cloud],
    boxes: &[ToleranceBox],
    circle: Option<Circle>,
) -> Layout {
    let plot = PlotSquare::new(area, scale);
    let empty = Layout {
        plot,
        pieces: Vec::new(),
        texts: Vec::new(),
        circle: None,
    };
    if plot.plot[2] < style::SPACE_WB_MIN_PLOT * scale {
        return empty;
    }
    let [cx, cy] = plot.centre();
    let r = plot.radius();
    let k = r as f64 / range.half_extent();
    let rule = (style::LINE_WEIGHT * scale).round().max(1.0);
    let mut pieces: Vec<Piece> = Vec::new();
    let line = style::rgba(style::LINE_RULE);
    // The graticule: a cross across the plot, and one ring. The ring is the tolerance circle when there is one (it
    // follows the range), else half way to the edge.
    pieces.push(([cx - r, (cy - rule / 2.0).round(), 2.0 * r, rule], line));
    pieces.push(([(cx - rule / 2.0).round(), cy - r, rule, 2.0 * r], line));
    let circle_px = circle
        .map(|c| (c, (c.radius * k) as f32))
        .filter(|(_, px)| *px > 0.0 && *px <= r);
    let (ring_r, ring_colour, ring_weight) = match circle_px {
        Some((c, px)) => (
            px,
            style::rgba(if c.inside {
                style::accent()
            } else {
                style::STATUS_ERROR
            }),
            2.0 * rule,
        ),
        None => (r / 2.0, line, rule),
    };
    let ring_dots = ((std::f32::consts::TAU * ring_r / ring_weight).ceil() as usize)
        .clamp(RING_DOTS, MAX_RING_DOTS);
    for i in 0..ring_dots {
        let turn = i as f32 / ring_dots as f32 * std::f32::consts::TAU;
        let (x, y) = (cx + ring_r * turn.cos(), cy + ring_r * turn.sin());
        pieces.push((
            [
                (x - ring_weight / 2.0).round(),
                (y - ring_weight / 2.0).round(),
                ring_weight,
                ring_weight,
            ],
            ring_colour,
        ));
    }
    // The tolerance, written beside the circle (top right, just outside it) in the circle's own colour.
    let mut texts: Vec<ScaleText> = Vec::new();
    if let Some((c, px)) = circle_px {
        let tolerance = c.tolerance;
        let width = style::SPACE_WB_TOLERANCE_LABEL * scale;
        let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
        let diag = std::f32::consts::FRAC_1_SQRT_2;
        texts.push(ScaleText {
            text: format!("{tolerance:.1} ΔE"),
            left: cx + px * diag + 0.25 * line,
            top: cy - px * diag - line / 2.0,
            width,
            right_aligned: false,
            centred: false,
            colour: Some(if c.inside {
                style::accent_text()
            } else {
                style::STATUS_ERROR_TEXT
            }),
            small: false,
        });
    }
    // The clouds: small round soft points, one a cell, the cell grid centred on the plot's middle so a neutral patch
    // is on the cross. A point is a solid core and a fainter halo (two thin bars crossed), so a cloud fades at its
    // edge and overlapping points build a density, not blocks. A cloud with more cells than its share of the budget
    // is drawn with coarser cells until it fits, so a gradient across the whole plot is a few hundred points,
    // never tens of thousands.
    let budget = MAX_DOTS / (PIECES_A_DOT * clouds.len().max(1));
    for cloud in clouds {
        let mut cell = (style::SPACE_WB_DOT * scale).round().max(1.0);
        let cells = loop {
            let cells: std::collections::BTreeSet<(i32, i32)> = cloud
                .points
                .iter()
                .map(|[cb, cr]| {
                    let (mut dx, mut dy) = (*cb as f64 * k, -(*cr as f64) * k);
                    // Past the range: onto the edge (kept clear of it by the halo), along the line to the middle.
                    let edge = (r - 1.5 * cell) as f64;
                    let far = dx.abs().max(dy.abs());
                    if far > edge {
                        dx *= edge / far;
                        dy *= edge / far;
                    }
                    (
                        (dx / cell as f64 + 0.5).floor() as i32,
                        (dy / cell as f64 + 0.5).floor() as i32,
                    )
                })
                .collect();
            if cells.len() <= budget || cell >= r {
                break cells;
            }
            cell *= 2.0;
        };
        let core = style::rgba(cloud.colour);
        let halo = [core[0], core[1], core[2], style::WB_HALO_ALPHA];
        for (i, j) in cells {
            let (x, y) = (cx + i as f32 * cell, cy + j as f32 * cell);
            let half = cell / 2.0;
            pieces.push(([x - cell, y - half, 2.0 * cell, cell], halo));
            pieces.push(([x - half, y - cell, cell, 2.0 * cell], halo));
            pieces.push(([x - half, y - half, cell, cell], core));
        }
    }
    // The tolerance boxes, over the clouds: a thin square, heavier and red when flagged.
    for b in boxes {
        let weight = if b.flagged { 2.0 * rule } else { rule };
        let half = ((b.half * k) as f32).max(style::SPACE_CHART_MIN_BOX * scale);
        let (x, y) = (
            cx + (b.target[0] * k) as f32 - half,
            cy - (b.target[1] * k) as f32 - half,
        );
        let side = 2.0 * half;
        let colour = style::rgba(if b.flagged {
            style::STATUS_ERROR
        } else {
            b.colour
        });
        for edge in [
            [x, y, side, weight],
            [x, y + side - weight, side, weight],
            [x, y + weight, weight, side - 2.0 * weight],
            [x + side - weight, y + weight, weight, side - 2.0 * weight],
        ] {
            pieces.push((edge, colour));
        }
    }
    // The hue letters at the rim, in the direction of each colour bar: where red, yellow, green, cyan, magenta
    // and blue would sit on the Vectorscope, so a cast reads as "towards yellow".
    let letter = style::SPACE_WB_LETTER * scale;
    texts.extend(
        ["R", "Y", "G", "C", "M", "B"]
            .into_iter()
            .zip(crate::vectorscope::bar_targets(weights, 1.0))
            .map(|(name, [cb, cr])| {
                let reach = (cb * cb + cr * cr).sqrt().max(1e-9);
                let out = r * style::WB_LETTER_REACH;
                ScaleText {
                    text: name.to_string(),
                    left: cx + (cb / reach) as f32 * out - letter / 2.0,
                    top: cy - (cr / reach) as f32 * out,
                    width: letter,
                    right_aligned: false,
                    centred: true,
                    colour: None,
                    small: false,
                }
            })
            .collect::<Vec<_>>(),
    );
    Layout {
        plot,
        pieces,
        texts,
        circle: circle_px.map(|(_, px)| px),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The Panel
// ---------------------------------------------------------------------------------------------------------------
use crate::chart_mode::ChartMode;
use crate::chart_quad::PATCHES;
use crate::chart_reference::{ChartTargets, Edition, FIRST_GREY};
use crate::colour_setup::ColourSetup;
use crate::display::{Display, DisplayContext, PanelId};
use crate::flat_rects::FlatRects;
use crate::gpu_frame::GpuFrame;
use crate::settings::{Choice, SettingDef};
use crate::toolbar::{TOGGLE_OFF, ToolbarChip, ToolbarDef};
use crate::vectorscope_chart::{Cache, ChartConfig, ChartState, Inputs};
use crate::white_balance::{self, BoxSize, GreyCloud, PickerHub};
use crate::white_balance_scale::Readout;
use std::sync::{Arc, Mutex};

/// What the Panel is called.
pub const NAME: &str = "Vectorscope - White Balance";

/// The Chart chip's setting: its own, not Chart mode's shared one, so a Panel plots the picker while another
/// plots the chart (ADR 0066).
pub const CHART_SETTING: &str = "wb-chart";
pub const SOURCE_SETTING: &str = "wb-source";
pub const RANGE_SETTING: &str = "wb-range";

pub const CHART_DEF: SettingDef = SettingDef {
    key: CHART_SETTING,
    label: "Chart",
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
};

/// The Chart chip on the title bar.
pub const CHART_TOOLBAR: ToolbarDef = ToolbarDef {
    key: CHART_SETTING,
    mode: crate::components::ChipMode::Toggle,
    chips: &[ToolbarChip {
        value: "on",
        text: "Chart",
        tooltip: "Plot the chart's six grey patches against fixed targets instead of the picker's box",
        channel: None,
    }],
};

/// Which Channel Viewer the Panel reads. The first choice is the default: the first Channel Viewer on the page.
pub const SOURCE_CHOICES: [Choice; 9] = [
    Choice {
        value: white_balance::FIRST,
        text: "First Channel Viewer",
    },
    Choice {
        value: "Channel Viewer",
        text: "Channel Viewer",
    },
    Choice {
        value: "Channel Viewer 2",
        text: "Channel Viewer 2",
    },
    Choice {
        value: "Channel Viewer 3",
        text: "Channel Viewer 3",
    },
    Choice {
        value: "Channel Viewer 4",
        text: "Channel Viewer 4",
    },
    Choice {
        value: "Channel Viewer 5",
        text: "Channel Viewer 5",
    },
    Choice {
        value: "Channel Viewer 6",
        text: "Channel Viewer 6",
    },
    Choice {
        value: "Channel Viewer 7",
        text: "Channel Viewer 7",
    },
    Choice {
        value: "Channel Viewer 8",
        text: "Channel Viewer 8",
    },
];

pub const SOURCE_DEF: SettingDef = SettingDef {
    key: SOURCE_SETTING,
    label: "Channel Viewer",
    amount: None,
    choices: &SOURCE_CHOICES,
};

/// The Range slider (#345): the plot's edge as a multiple of the tolerance circle, 2 by default. What it means in
/// delta E is the readout's (`white_balance_scale`).
pub const RANGE_DEF: SettingDef = SettingDef {
    key: RANGE_SETTING,
    label: "Range (times the circle)",
    amount: Some(white_balance_scale::ZOOM_AMOUNT),
    choices: &[],
};

/// Full, the Vectorscope's plane, past the Range slider's last step: a switch beside it.
pub const FULL_SETTING: &str = "wb-full";
pub const FULL_DEF: SettingDef = SettingDef {
    key: FULL_SETTING,
    label: "Full plane",
    amount: None,
    choices: &[
        Choice {
            value: TOGGLE_OFF,
            text: "Off",
        },
        Choice {
            value: "on",
            text: "On: the Vectorscope's plane",
        },
    ],
};

/// The tolerance circle's delta E 2000 (#345). Its own setting until #339 folds it into the shared tolerance.
pub const TOLERANCE_SETTING: &str = "wb-tolerance";
pub const TOLERANCE_DEF: SettingDef = SettingDef {
    key: TOLERANCE_SETTING,
    label: "Tolerance (the circle)",
    amount: Some(white_balance_scale::TOLERANCE_AMOUNT),
    choices: &[],
};

pub static SETTINGS: [SettingDef; 6] = [
    CHART_DEF,
    SOURCE_DEF,
    TOLERANCE_DEF,
    RANGE_DEF,
    FULL_DEF,
    white_balance::SIZE_DEF,
];
pub static TOOLBAR: [ToolbarDef; 1] = [CHART_TOOLBAR];

/// The source choices for the Channel Viewers called `keys`: the first choice (the default) and each key that is a
/// choice. A setting's choices are fixed words, so each distinct set is made once and kept (at most 256 of them,
/// from the eight keys that can be named).
fn source_choices_for(keys: &[String]) -> &'static [Choice] {
    use std::collections::HashMap;
    static MADE: Mutex<Option<HashMap<u8, &'static [Choice]>>> = Mutex::new(None);
    let mask = keys
        .iter()
        .filter_map(|k| white_balance::SOURCE_KEYS.iter().position(|s| s == k))
        .fold(0u8, |m, i| m | 1 << i);
    MADE.lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .entry(mask)
        .or_insert_with(|| {
            let mut choices = vec![SOURCE_CHOICES[0]];
            for (i, choice) in SOURCE_CHOICES[1..].iter().enumerate() {
                if mask & (1 << i) != 0 {
                    choices.push(*choice);
                }
            }
            Box::leak(choices.into_boxed_slice())
        })
}

/// What the Panel's settings and Colour Setup say, as last configured.
#[derive(Clone, Debug)]
struct Config {
    chart: bool,
    source: String,
    size: BoxSize,
    /// The tolerance circle's delta E, the Range slider's zoom against it, and whether Full is on.
    tolerance: f64,
    zoom: f32,
    full: bool,
    weights: [f64; 3],
    setup: Option<ColourSetup>,
    /// What the label says about the Measured Space.
    space: String,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            chart: false,
            source: white_balance::FIRST.to_string(),
            size: BoxSize::default(),
            tolerance: white_balance_scale::TOLERANCE_AMOUNT.default as f64,
            zoom: white_balance_scale::ZOOM_AMOUNT.default,
            full: false,
            weights: crate::measurement::REC709_LUMA,
            setup: None,
            space: String::new(),
        }
    }
}

/// The greys' clouds as last read, and the chart's generation they were read for.
#[derive(Default)]
struct ChartClouds {
    generation: u64,
    clouds: Vec<Option<GreyCloud>>,
}

/// The targets the readout converts delta E through, and what they were made for.
struct ScaleTargets {
    setup: Option<ColourSetup>,
    weights: [u64; 3],
    targets: Option<Arc<ChartTargets>>,
}

/// The Vectorscope - White Balance Panel. Shared between the Feed thread (reads) and the window thread (draws).
pub struct VectorscopeWhiteBalance {
    device: wgpu::Device,
    flat: Mutex<FlatRects>,
    config: Mutex<Config>,
    seat: Mutex<Option<(ChartMode, PanelId)>>,
    hub: Mutex<Option<PickerHub>>,
    clouds: Arc<Mutex<ChartClouds>>,
    cache: Mutex<Cache>,
    /// The Output Conversion the delta E readout is measured through, made again only when the Colour Setup or the
    /// luma weights change.
    scale: Mutex<Option<ScaleTargets>>,
    /// The Channel Viewer the Chart chip last gave the chart to, so it is given again only when that changes.
    carrier: Mutex<Option<PanelId>>,
}

impl VectorscopeWhiteBalance {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: wgpu::TextureFormat,
    ) -> VectorscopeWhiteBalance {
        VectorscopeWhiteBalance {
            device: device.clone(),
            flat: Mutex::new(FlatRects::new(device, queue, target)),
            config: Mutex::new(Config::default()),
            seat: Mutex::new(None),
            hub: Mutex::new(None),
            clouds: Arc::new(Mutex::new(ChartClouds::default())),
            cache: Mutex::new(Cache::default()),
            scale: Mutex::new(None),
            carrier: Mutex::new(None),
        }
    }

    fn id(&self) -> Option<PanelId> {
        self.seat.lock().unwrap().as_ref().map(|(_, id)| *id)
    }

    /// The Channel Viewer this Panel reads now.
    pub fn viewer(&self) -> Option<PanelId> {
        let hub = self.hub.lock().unwrap().clone()?;
        hub.target(self.id()?)
    }

    /// Chart mode's state for this Panel (the targets, and the words when there is nothing to plot against).
    fn chart_state(&self) -> ChartState {
        let config = self.config.lock().unwrap().clone();
        let seat = self.seat.lock().unwrap().clone();
        let Some((mode, _)) = seat else {
            return ChartState::NoViewer;
        };
        let probe = mode.probe_if_made();
        let chart = ChartConfig {
            on: true,
            edition: mode.edition(),
            stops: mode.stops(),
            share: probe
                .as_ref()
                .map_or(crate::chart_quad::DEFAULT_WINDOW, |p| p.window_share()),
            setup: config.setup.clone(),
        };
        let inputs = Inputs {
            config: &chart,
            mode: Some(&mode),
            probe: probe.as_ref(),
            weights: config.weights,
        };
        ChartState::read(&inputs, &mut self.cache.lock().unwrap())
    }

    /// The Output Conversion for delta E (the chart's own lab, Rec.709 Gamma 2.4 assumed with no Colour Setup);
    /// `None` for an Output Colour Space that cannot be placed.
    fn scale_targets(&self, config: &Config) -> Option<Arc<ChartTargets>> {
        let weights = config.weights.map(f64::to_bits);
        let mut held = self.scale.lock().unwrap();
        if held
            .as_ref()
            .is_none_or(|h| h.setup != config.setup || h.weights != weights)
        {
            *held = Some(ScaleTargets {
                setup: config.setup.clone(),
                weights,
                // An Output Colour Space that cannot be placed is measured as the Scopes assume (Rec.709 Gamma 2.4).
                targets: ChartTargets::render(
                    Edition::Classic,
                    config.setup.as_ref(),
                    config.weights,
                )
                .or_else(|_| ChartTargets::render(Edition::Classic, None, config.weights))
                .ok()
                .map(Arc::new),
            });
        }
        held.as_ref().and_then(|h| h.targets.clone())
    }

    /// What the Tolerance, Range and Picker size mean now, for the picker box's own average lightness (mid grey before it has read
    /// anything, and for the chart's greys): the plot's edge in delta E 2000 and in Cb/Cr, the tolerance circle, and
    /// the box in pixels and as a share of the picture's width.
    pub fn readout(&self) -> Readout {
        let config = self.config.lock().unwrap().clone();
        let (mean, width) = if config.chart {
            (None, None)
        } else {
            let viewer = self.viewer();
            let hub = self.hub.lock().unwrap().clone();
            let at = viewer.zip(hub);
            (
                at.as_ref().and_then(|(v, h)| h.mean(*v)),
                at.as_ref().and_then(|(v, h)| h.picture_width(*v)),
            )
        };
        let mut readout = white_balance_scale::readout(
            self.scale_targets(&config).as_deref(),
            config.weights,
            mean,
            config.tolerance,
            white_balance_scale::Zoom {
                times: config.zoom,
                full: config.full,
            },
            white_balance_scale::PickerBox {
                side: if config.chart { 0 } else { config.size.side() },
                picture_width: width,
            },
        );
        // The chart's greys have their tolerance boxes; no circle.
        readout.circle_shown = !config.chart;
        readout
    }

    /// The plot as drawn in a Panel's content `area` at `scale`: the pieces, the circle and the letters.
    pub fn plot(&self, area: [f32; 4], scale: f32) -> Layout {
        let config = self.config.lock().unwrap().clone();
        let (clouds, boxes, _) = self.inputs();
        let readout = self.readout();
        let circle = readout.circle_shown.then(|| Circle {
            radius: readout.circle,
            inside: cloud_average_inside(&clouds, readout.circle),
            tolerance: readout.tolerance,
        });
        layout(
            area,
            scale,
            Range::new(readout.edge),
            config.weights,
            &clouds,
            &boxes,
            circle,
        )
    }

    /// For tests: the clouds the plot draws, as Cb and Cr, one per patch that has one (the picker's, or the greys'
    /// in patch order).
    pub fn clouds(&self) -> Vec<Vec<[f32; 2]>> {
        self.inputs().0.into_iter().map(|c| c.points).collect()
    }

    /// For tests: the greys' tolerance boxes as drawn, `(patch number, flagged)`; none for the picker.
    pub fn boxes(&self) -> Vec<(usize, bool)> {
        self.inputs()
            .1
            .iter()
            .enumerate()
            .map(|(i, b)| (FIRST_GREY + i, b.flagged))
            .collect()
    }

    /// The clouds and boxes to plot, and the short words when there is nothing to plot against.
    fn inputs(&self) -> (Vec<Cloud>, Vec<ToleranceBox>, Vec<String>) {
        let config = self.config.lock().unwrap().clone();
        if !config.chart {
            let hub = self.hub.lock().unwrap().clone();
            let viewer = self.viewer();
            let cloud = viewer.zip(hub).and_then(|(viewer, hub)| hub.cloud(viewer));
            let words = if viewer.is_none() {
                vec!["Add a Channel Viewer to pick from".to_string()]
            } else {
                Vec::new()
            };
            let clouds = cloud
                .map(|points| {
                    vec![Cloud {
                        points,
                        colour: style::WB_CLOUD,
                    }]
                })
                .unwrap_or_default();
            return (clouds, Vec::new(), words);
        }
        let state = self.chart_state();
        let mut boxes = Vec::new();
        let mut colours = [style::WB_CLOUD; PATCHES - FIRST_GREY + 1];
        if let ChartState::Ready(ready) = &state {
            for number in FIRST_GREY..=PATCHES {
                let t = &ready.targets.patches[number - 1];
                // A grey is drawn in its own grey, lifted so the black one shows on a dark ground.
                let colour = t.output.map(|c| {
                    (style::WB_GREY_LIFT + (1.0 - style::WB_GREY_LIFT) * c.clamp(0.0, 1.0) as f32)
                        .min(1.0)
                });
                colours[number - FIRST_GREY] = colour;
                boxes.push(ToleranceBox {
                    target: [t.cb, t.cr],
                    half: ready.box_half[number - 1],
                    flagged: ready.delta_e[number - 1]
                        .is_some_and(|d| d > ready.targets.tolerance(number)),
                    colour,
                });
            }
        }
        let generation = self
            .seat
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|(m, _)| m.probe_if_made())
            .map(|p| p.generation());
        let held = self.clouds.lock().unwrap();
        let clouds = if generation == Some(held.generation) {
            held.clouds
                .iter()
                .flatten()
                .map(|g| Cloud {
                    points: g.points.clone(),
                    colour: colours[g.number - FIRST_GREY],
                })
                .collect()
        } else {
            Vec::new()
        };
        (clouds, boxes, state.message())
    }
}

/// Whether the average of the clouds' points is within `radius` of the cross (no points: yes): the cloud as a whole is inside the
/// tolerance circle (a few outliers do not turn it red).
fn cloud_average_inside(clouds: &[Cloud], radius: f64) -> bool {
    let (mut cb, mut cr, mut n) = (0.0f64, 0.0f64, 0usize);
    for [b, r] in clouds.iter().flat_map(|c| &c.points) {
        cb += *b as f64;
        cr += *r as f64;
        n += 1;
    }
    n == 0 || (cb / n as f64).hypot(cr / n as f64) <= radius
}

impl Display for VectorscopeWhiteBalance {
    fn name(&self) -> &'static str {
        NAME
    }

    /// With Chart on, copy the six greys' sample windows out of the converted picture and make their clouds when the
    /// GPU has finished (the picker's pixels are read by its Channel Viewer, which holds the box).
    fn on_frame(&self, encoder: &mut wgpu::CommandEncoder, frame: &GpuFrame) {
        let config = self.config.lock().unwrap().clone();
        if !config.chart {
            return;
        }
        let Some((mode, _)) = self.seat.lock().unwrap().clone() else {
            return;
        };
        let Some(probe) = mode.probe_if_made().filter(|_| mode.on()) else {
            return;
        };
        let Some(quad) = probe.quad() else { return };
        let share = probe.window_share();
        let size = [frame.width, frame.height];
        let Some(region) = white_balance::grey_region(&quad, share, size) else {
            return;
        };
        let generation = probe.generation();
        let (store, weights) = (self.clouds.clone(), config.weights);
        white_balance::read_region(
            &self.device,
            encoder,
            &frame.texture,
            size,
            frame.bottom_up,
            region,
            move |floats, row_floats| {
                white_balance::grey_clouds(
                    floats,
                    row_floats,
                    [region[2], region[3]],
                    [region[0], region[1]],
                    &quad,
                    share,
                    weights,
                )
            },
            move |clouds| {
                *store.lock().unwrap() = ChartClouds { generation, clouds };
            },
        );
    }

    fn configure(&self, context: &DisplayContext) {
        let get = |key: &str| context.settings.get(key).map(String::as_str);
        let measurement =
            crate::output_conversion::measurement(context.colour_setup.clone(), context.luma);
        let name = measurement.space.name();
        let config = Config {
            chart: get(CHART_SETTING) == Some("on"),
            source: get(SOURCE_SETTING)
                .unwrap_or(white_balance::FIRST)
                .to_string(),
            size: BoxSize::from_setting(get(white_balance::SIZE_KEY)),
            tolerance: white_balance_scale::TOLERANCE_AMOUNT.read(get(TOLERANCE_SETTING)) as f64,
            zoom: white_balance_scale::ZOOM_AMOUNT.read(get(RANGE_SETTING)),
            full: get(FULL_SETTING) == Some("on")
                || white_balance_scale::saved_full(get(RANGE_SETTING)),
            weights: measurement.weights(),
            setup: context.colour_setup.as_ref().map(|k| k.setup.clone()),
            space: if measurement.assumed {
                format!("{name} assumed, measured as sent, unconverted")
            } else {
                name.to_string()
            },
        };
        let (seat, hub) = (
            self.seat.lock().unwrap().clone(),
            self.hub.lock().unwrap().clone(),
        );
        if let (Some((mode, id)), Some(hub)) = (seat, hub) {
            hub.link(id, &config.source, !config.chart, config.size);
            // Chart on asks for Chart mode (the chart is drawn on a Channel Viewer), and the Channel Viewer it reads
            // carries the chart, given once when it changes so another Channel Viewer the colourist chooses later
            // keeps it.
            mode.want(id, config.chart);
            let mut carrier = self.carrier.lock().unwrap();
            if config.chart {
                let target = hub.target(id);
                if target != *carrier {
                    if let Some(viewer) = target {
                        mode.choose(Some(viewer));
                    }
                    *carrier = target;
                }
            } else {
                *carrier = None;
            }
        }
        *self.config.lock().unwrap() = config;
    }

    fn setting_defs(&self) -> &'static [SettingDef] {
        &SETTINGS
    }

    /// The popover offers the Channel Viewers that are on the page, and the picker's size only while the picker is
    /// what the Panel plots.
    fn offered_defs(&self) -> Vec<SettingDef> {
        let chart = self.config.lock().unwrap().chart;
        let keys = self
            .hub
            .lock()
            .unwrap()
            .as_ref()
            .map(|h| h.viewer_keys())
            .unwrap_or_default();
        SETTINGS
            .iter()
            .filter(|d| !(chart && d.key == white_balance::SIZE_KEY))
            .map(|d| {
                let mut d = *d;
                if d.key == SOURCE_SETTING {
                    d.choices = source_choices_for(&keys);
                }
                d
            })
            .collect()
    }

    fn toolbar_defs(&self) -> &'static [ToolbarDef] {
        &TOOLBAR
    }

    fn chart_to(&self, mode: &ChartMode, id: PanelId) {
        *self.seat.lock().unwrap() = Some((mode.clone(), id));
        // A page's Chart mode is its own: the Channel Viewer this Panel reads is given the chart there afresh.
        *self.carrier.lock().unwrap() = None;
        // The chart's probe is made by whichever display sees it first.
        mode.probe(&self.device);
    }

    fn picker_to(&self, hub: &PickerHub, _id: PanelId) {
        *self.hub.lock().unwrap() = Some(hub.clone());
    }

    fn label(&self) -> String {
        let config = self.config.lock().unwrap().clone();
        let [r, g, b] = config.weights;
        let from = if config.chart {
            let share = self
                .seat
                .lock()
                .unwrap()
                .as_ref()
                .and_then(|(m, _)| m.probe_if_made())
                .map_or(crate::chart_quad::DEFAULT_WINDOW, |p| p.window_share());
            format!(
                "the six greys of the chart, middle {} % of each patch  ·  boxes about ±{} delta E 2000 at the neutral targets",
                (share * 100.0).round(),
                crate::chart_reference::TOLERANCE_DE
            )
        } else {
            let hub = self.hub.lock().unwrap().clone();
            let on = self
                .viewer()
                .zip(hub)
                .and_then(|(v, h)| h.key_of(v))
                .unwrap_or_else(|| "no Channel Viewer".to_string());
            format!("the picker's box on {on}")
        };
        format!(
            "{NAME}  ·  {}  ·  {}  ·  Y = {r:.4} R + {g:.4} G + {b:.4} B  ·  {from}",
            self.readout().text(),
            config.space
        )
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, area: [f32; 4], surface: [f32; 2], scale: f32) {
        if area[2] < 1.0 || area[3] < 1.0 {
            return;
        }
        let plot = self.plot(area, scale);
        let mut flat = self.flat.lock().unwrap();
        flat.set(surface, &plot.pieces);
        flat.draw(pass);
    }

    /// The hue letters, and the short words while there is nothing to plot against.
    fn scale_texts(&self, area: [f32; 4], scale: f32) -> Vec<ScaleText> {
        let (_, _, message) = self.inputs();
        let mut texts = self.plot(area, scale).texts;
        let [left, top, width, height] = area;
        let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
        let first = top + height / 2.0 - line * (message.len() as f32 - 1.0) / 2.0;
        texts.extend(message.into_iter().enumerate().map(|(i, text)| ScaleText {
            text,
            left,
            top: first + i as f32 * line,
            width,
            right_aligned: false,
            centred: true,
            colour: None,
            small: false,
        }));
        texts
    }
}

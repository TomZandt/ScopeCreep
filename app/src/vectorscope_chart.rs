//! The Vectorscope's Chart mode (#329, spec #322, ADR 0065): what it settles on the CPU side. The measuring and
//! drawing are the Vectorscope's own shaders; this module holds the settings, the room the 24 delta E numbers
//! take, and the readout (the 24 targets, each patch's delta E 2000, its target box and the worst few) made from the
//! chart probe's readings.
//!
//! Think of a pegboard with 24 outlined holes and 24 pegs: the Vectorscope plots only the pegs (the colours inside
//! the chart's 24 windows), the boxes are the holes, and the numbers say how far each peg is from its hole. The
//! holes are where a perfect chart would land in this project's Colour Setup, at the exposure the chart has: a
//! chart that is too bright or too dark does not move a peg off its hole, a colour cast does.
use crate::chart_mode::ChartMode;
use crate::chart_quad::{COLUMNS, ChartProbe, PATCHES, ROWS};
use crate::chart_reference::{ChartError, ChartTargets, Edition};
use crate::colour_setup::ColourSetup;
use crate::display::PanelId;
use crate::settings::{Amount, Choice};
use crate::style;

/// The settings' keys: the chip, the chart and the sample window.
pub const MODE_SETTING: &str = "chart";
pub const EDITION_SETTING: &str = "chart-edition";
pub const WINDOW_SETTING: &str = "chart-window";

/// The two charts, named as Resolve's Color Match list names them (ADR 0065); the first is the default.
pub const EDITION_CHOICES: [Choice; 2] = [
    Choice {
        value: "classic",
        text: "Calibrite ColorChecker Classic",
    },
    Choice {
        value: "legacy",
        text: "Calibrite ColorChecker Classic - Legacy",
    },
];

/// The share of each patch that is sampled, in percent (the middle 60 % unless chosen otherwise).
pub const WINDOW_AMOUNT: Amount = Amount {
    min: 20.0,
    max: 100.0,
    step: 5.0,
    default: 60.0,
    unit: " %",
    decimals: 0,
    legacy: &[],
};

/// The chart a setting's stored value means; anything else is Classic.
pub fn edition_from(value: Option<&str>) -> Edition {
    match value {
        Some("legacy") => Edition::Legacy,
        _ => Edition::Classic,
    }
}

/// The chart's name in the interface.
pub fn edition_name(edition: Edition) -> &'static str {
    match edition {
        Edition::Classic => EDITION_CHOICES[0].text,
        Edition::Legacy => EDITION_CHOICES[1].text,
    }
}

/// How many of the worst patches are flagged, when they are beyond their tolerance.
pub const FLAGGED: usize = 3;

/// A Panel's Chart mode choices, as read from its settings.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartConfig {
    pub on: bool,
    pub edition: Edition,
    /// The share (0 to 1) of each patch that is sampled.
    pub share: f64,
    /// The project's Colour Setup (`None`: not known, so as-sent Rec.709 is assumed, as every display assumes).
    pub setup: Option<ColourSetup>,
}

impl Default for ChartConfig {
    fn default() -> ChartConfig {
        ChartConfig {
            on: false,
            edition: Edition::Classic,
            share: WINDOW_AMOUNT.default as f64 / 100.0,
            setup: None,
        }
    }
}

impl ChartConfig {
    pub fn read(get: impl Fn(&str) -> Option<String>, setup: Option<ColourSetup>) -> ChartConfig {
        ChartConfig {
            on: get(MODE_SETTING).as_deref() == Some("on"),
            edition: edition_from(get(EDITION_SETTING).as_deref()),
            share: WINDOW_AMOUNT.read(get(WINDOW_SETTING).as_deref()) as f64 / 100.0,
            setup,
        }
    }
}

/// Where the Panel's room goes in Chart mode: the plots above, the 24 numbers in a strip under them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartLayout {
    /// What the plots may use (left, top, width, height, device pixels).
    pub plot_area: [f32; 4],
    /// The strip of 6 x 4 cells (left, top, cell width, cell height) when there is room for it.
    pub grid: Option<[f32; 4]>,
}

/// The strip is left out when the plots would be left with less than this many times its height.
const ROOM_FOR_GRID: f32 = 2.4;

impl ChartLayout {
    pub fn new([left, top, width, height]: [f32; 4], scale: f32) -> ChartLayout {
        let cell_h = style::SPACE_CHART_CELL_HEIGHT * scale;
        let cell_w = (width / COLUMNS as f32).min(style::SPACE_CHART_CELL_WIDTH * scale);
        let grid_h = cell_h * ROWS as f32;
        let gap = style::SPACE_CHART_GRID_GAP * scale;
        if height < (grid_h + gap) * ROOM_FOR_GRID || cell_w < style::SPACE_CHART_CELL_MIN * scale {
            return ChartLayout {
                plot_area: [left, top, width, height],
                grid: None,
            };
        }
        let grid_left = (left + (width - cell_w * COLUMNS as f32) / 2.0).floor();
        let grid_top = (top + height - grid_h - gap).floor();
        ChartLayout {
            plot_area: [left, top, width, grid_top - gap - top],
            grid: Some([grid_left, grid_top, cell_w.floor(), cell_h.floor()]),
        }
    }

    /// Where patch `index` (0 to 23) has its cell, if there is a strip (left, top, width, height).
    pub fn cell(&self, index: usize) -> Option<[f32; 4]> {
        let [left, top, w, h] = self.grid?;
        Some([
            left + (index % COLUMNS) as f32 * w,
            top + (index / COLUMNS) as f32 * h,
            w,
            h,
        ])
    }
}

/// What Chart mode has to show now.
#[derive(Clone, Debug)]
pub enum ChartState {
    /// Chart mode is off: the Vectorscope is what it always was.
    Off,
    /// No Channel Viewer is shown to draw the chart on.
    NoViewer,
    /// No chart is drawn yet.
    NoChart,
    /// A chart is drawn and its windows are not read yet (a moment).
    Waiting,
    /// The chart's windows are outside the picture or neutral 5 (patch 22) is clipped, so nothing can be fitted.
    Unreadable,
    /// The Colour Setup is one the app cannot place targets for.
    Unsupported(String),
    Ready(Box<Ready>),
}

/// The 24 targets and how the chart measured against them.
#[derive(Clone, Debug)]
pub struct Ready {
    pub targets: ChartTargets,
    /// Delta E 2000 of each patch against its target; `None` for a window that read nothing.
    pub delta_e: [Option<f64>; PATCHES],
    /// Half the side of each patch's target box, in Cb/Cr.
    pub box_half: [f64; PATCHES],
    /// The worst few that are beyond their tolerance.
    pub flagged: [bool; PATCHES],
    /// What each window averaged, Output code values.
    pub measured: [Option<[f64; 3]>; PATCHES],
    /// Pixels in the windows that were read, for the trace's brightness.
    pub window_pixels: u32,
}

/// The targets of one set of inputs are kept: they do not change between frames of a still, and a moving picture's
/// neutral 5 moves so little that its luma is rounded to four decimals.
#[derive(Default)]
pub struct Cache {
    key: Option<Key>,
    value: Option<Result<(ChartTargets, [f64; PATCHES]), ChartError>>,
}

#[derive(Clone, PartialEq)]
struct Key {
    edition: Edition,
    setup: Option<ColourSetup>,
    weights: [u64; 3],
    luma: u64,
}

/// Everything the readout is made from.
pub struct Inputs<'a> {
    pub config: &'a ChartConfig,
    pub mode: Option<&'a ChartMode>,
    pub probe: Option<&'a ChartProbe>,
    pub weights: [f64; 3],
}

impl ChartState {
    pub fn read(inputs: &Inputs, cache: &mut Cache) -> ChartState {
        if !inputs.config.on {
            return ChartState::Off;
        }
        if inputs.mode.is_none_or(|m| m.carrier().is_none()) {
            return ChartState::NoViewer;
        }
        let Some(probe) = inputs.probe else {
            return ChartState::NoChart;
        };
        if probe.quad().is_none() {
            return ChartState::NoChart;
        }
        let Some(readings) = probe.readings() else {
            return ChartState::Waiting;
        };
        let weights = inputs.weights;
        let luma = |rgb: [f64; 3]| weights[0] * rgb[0] + weights[1] * rgb[1] + weights[2] * rgb[2];
        let Some(neutral5) = readings[21] else {
            return ChartState::Unreadable;
        };
        let luma5 = (luma(neutral5.rgb) * 1e4).round() / 1e4;
        let key = Key {
            edition: inputs.config.edition,
            setup: inputs.config.setup.clone(),
            weights: weights.map(f64::to_bits),
            luma: luma5.to_bits(),
        };
        if cache.key.as_ref() != Some(&key) {
            cache.value = Some(
                ChartTargets::render(key.edition, key.setup.as_ref(), weights, luma5).map(|t| {
                    let half = std::array::from_fn(|i| t.box_half(i + 1, weights));
                    (t, half)
                }),
            );
            cache.key = Some(key);
        }
        let (targets, box_half) = match cache.value.as_ref().expect("made above") {
            Ok(v) => v.clone(),
            Err(ChartError::Unsupported(why)) => return ChartState::Unsupported(why.clone()),
            Err(ChartError::ExposureOutOfRange) => return ChartState::Unreadable,
        };
        let measured: [Option<[f64; 3]>; PATCHES] =
            std::array::from_fn(|i| readings[i].map(|r| r.rgb));
        let delta_e: [Option<f64>; PATCHES] =
            std::array::from_fn(|i| measured[i].map(|m| targets.delta_e(i + 1, m)));
        let mut worst: Vec<usize> = (0..PATCHES)
            .filter(|i| delta_e[*i].is_some_and(|d| d > targets.tolerance(i + 1)))
            .collect();
        worst.sort_by(|a, b| delta_e[*b].partial_cmp(&delta_e[*a]).unwrap());
        let mut flagged = [false; PATCHES];
        for i in worst.into_iter().take(FLAGGED) {
            flagged[i] = true;
        }
        let window_pixels = readings.iter().flatten().map(|r| r.covered).sum();
        ChartState::Ready(Box::new(Ready {
            targets,
            delta_e,
            box_half,
            flagged,
            measured,
            window_pixels,
        }))
    }

    /// The short words for a state with nothing to plot against, one line each; none when there is something.
    pub fn message(&self) -> Vec<String> {
        match self {
            ChartState::Off | ChartState::Ready(_) | ChartState::Waiting => Vec::new(),
            ChartState::NoViewer => vec!["Add a Channel Viewer to draw the chart on".into()],
            ChartState::NoChart => vec!["Draw the chart on the Channel Viewer".into()],
            ChartState::Unreadable => {
                vec!["The chart is off the picture, or neutral 5 is clipped".into()]
            }
            ChartState::Unsupported(why) => vec![
                "Chart mode cannot place targets for this Colour Setup".into(),
                why.clone(),
            ],
        }
    }
}

/// Names the Vectorscope's seat in Chart mode: the shared switch and its own Panel id.
pub type Seat = Option<(ChartMode, PanelId)>;

//! The Vectorscope's Chart mode (#329, spec #322, ADR 0065): what it settles on the CPU side. The measuring and
//! drawing are the Vectorscope's own shaders; this module holds the settings and the readout (the 24 targets, each
//! patch's delta E 2000, its target box and the worst few) made from the chart probe's readings. The Channel
//! Viewer reads the same readout to draw each patch's swatch and delta E on the chart.
//!
//! Think of a pegboard with 24 outlined holes and 24 pegs: the Vectorscope plots only the pegs (the colours inside
//! the chart's 24 windows) and the boxes are the holes. The holes are drilled once for a chart edition and a
//! Colour Setup and never move: exposure or colour changes in Resolve move the pegs, and the colourist adjusts
//! until they drop into the holes.
use crate::chart_mode::ChartMode;
use crate::chart_quad::{ChartProbe, PATCHES};
use crate::chart_reference::{ChartError, ChartTargets, Edition, FIRST_GREY, STOPS_TOLERANCE};
use crate::colour_setup::ColourSetup;
use crate::display::PanelId;
use crate::settings::{Amount, Choice, SettingDef};
use crate::toolbar::{TOGGLE_OFF, ToolbarChip, ToolbarDef};

/// The settings' keys: the chip, the chart and the sample window.
pub const MODE_SETTING: &str = "chart";
pub const EDITION_SETTING: &str = "chart-edition";
pub const WINDOW_SETTING: &str = "chart-window";

/// The Chart chip's setting, the same on the Vectorscope, the Waveform and the Channel Viewer (#331): Chart mode is
/// one switch, so a choice made on any of the three is made on all of them ([`crate::display::DisplaySet::choose`]).
pub const MODE_DEF: SettingDef = SettingDef {
    key: MODE_SETTING,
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
};

/// The Chart chip on the title bar of each of the three Panels.
pub const MODE_TOOLBAR: ToolbarDef = ToolbarDef {
    key: MODE_SETTING,
    mode: crate::components::ChipMode::Toggle,
    chips: &[ToolbarChip {
        value: "on",
        text: "Chart",
        tooltip: "Chart mode, on the Vectorscope, the Waveform and the Channel Viewer together: draw a ColorChecker on the Channel Viewer and the scopes read only its patches, against fixed targets",
        channel: None,
    }],
};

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

/// The share of each patch that is sampled, in percent (the middle 50 % unless chosen otherwise).
pub const WINDOW_AMOUNT: Amount = Amount {
    min: 20.0,
    max: 100.0,
    step: 5.0,
    default: 50.0,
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

/// How many of the worst patches by colour delta E are flagged, when they are beyond their tolerance; and every grey
/// beyond [`crate::chart_reference::STOPS_TOLERANCE`] in exposure is flagged too.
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
    /// The Colour Setup is one the app cannot place targets for.
    Unsupported(String),
    Ready(Box<Ready>),
}

/// The 24 targets and how the chart measured against them.
#[derive(Clone, Debug)]
pub struct Ready {
    pub targets: ChartTargets,
    /// Delta E 2000 of each patch against its target; `None` for a window that read nothing.
    /// Delta E 2000 on colour alone, lightness removed (the greys' is the white-balance cast check); `None` for a
    /// window that read nothing.
    pub delta_e: [Option<f64>; PATCHES],
    /// Exposure error in stops of the greys (patches 19 to 24); `None` for the colours and unread windows. A grey
    /// carries this and its colour delta E.
    pub stops: [Option<f64>; PATCHES],
    /// Half the side of each patch's target box, in Cb/Cr.
    pub box_half: [f64; PATCHES],
    /// The worst few that are beyond their tolerance.
    pub flagged: [bool; PATCHES],
    /// What each window averaged, Output code values.
    pub measured: [Option<[f64; 3]>; PATCHES],
    /// Pixels in the windows that were read, for the trace's brightness.
    pub window_pixels: u32,
}

/// The targets of one set of inputs are kept: they depend only on the chart edition, the Colour Setup and the
/// Measurement's weights, so they are made again only when one of those changes.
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
        let key = Key {
            edition: inputs.config.edition,
            setup: inputs.config.setup.clone(),
            weights: weights.map(f64::to_bits),
        };
        if cache.key.as_ref() != Some(&key) {
            cache.value = Some(
                ChartTargets::render(key.edition, key.setup.as_ref(), weights).map(|t| {
                    let half = std::array::from_fn(|i| t.box_half(i + 1, weights));
                    (t, half)
                }),
            );
            cache.key = Some(key);
        }
        let (targets, box_half) = match cache.value.as_ref().expect("made above") {
            Ok(v) => v.clone(),
            Err(ChartError::Unsupported(why)) => return ChartState::Unsupported(why.clone()),
        };
        let measured: [Option<[f64; 3]>; PATCHES] =
            std::array::from_fn(|i| readings[i].map(|r| r.rgb));
        let grey = |i: usize| i + 1 >= FIRST_GREY;
        let delta_e: [Option<f64>; PATCHES] =
            std::array::from_fn(|i| measured[i].map(|m| targets.colour_delta_e(i + 1, m)));
        let stops: [Option<f64>; PATCHES] = std::array::from_fn(|i| {
            measured[i]
                .filter(|_| grey(i))
                .and_then(|m| targets.stops(i + 1, m))
        });
        let mut worst: Vec<usize> = (0..PATCHES)
            .filter(|i| delta_e[*i].is_some_and(|d| d > targets.tolerance(i + 1)))
            .collect();
        worst.sort_by(|a, b| delta_e[*b].partial_cmp(&delta_e[*a]).unwrap());
        let mut flagged = [false; PATCHES];
        for i in worst.into_iter().take(FLAGGED) {
            flagged[i] = true;
        }
        for i in 0..PATCHES {
            if stops[i].is_some_and(|s| s.abs() > STOPS_TOLERANCE) {
                flagged[i] = true;
            }
        }
        let window_pixels = readings.iter().flatten().map(|r| r.covered).sum();
        ChartState::Ready(Box::new(Ready {
            targets,
            delta_e,
            stops,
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
            ChartState::NoChart => crate::chart_overlay::VECTORSCOPE_PROMPT
                .map(String::from)
                .to_vec(),
            ChartState::Unsupported(why) => vec![
                "Chart mode cannot place targets for this Colour Setup".into(),
                why.clone(),
            ],
        }
    }
}

/// Names the Vectorscope's seat in Chart mode: the shared switch and its own Panel id.
pub type Seat = Option<(ChartMode, PanelId)>;

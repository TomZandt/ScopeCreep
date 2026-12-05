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
use crate::chart_reference::{
    ChartError, ChartTargets, Edition, FIRST_GREY, STOPS_TOLERANCE, Stops,
};
use crate::colour_setup::ColourSetup;
use crate::display::PanelId;
use crate::settings::{Amount, Choice, SettingDef};
use crate::toolbar::{TOGGLE_OFF, ToolbarChip, ToolbarDef};

/// The settings' keys: the chip, the chart and the sample window.
pub const MODE_SETTING: &str = "chart";
pub const EDITION_SETTING: &str = "chart-edition";
pub const WINDOW_SETTING: &str = "chart-window";
pub const STOPS_SETTING: &str = "chart-stops";

/// What a grey's stops mean, in few words: the first is the default (ADR 0065).
pub const STOPS_CHOICES: [Choice; 2] = [
    Choice {
        value: "scene",
        text: "Scene: the exposure to dial in",
    },
    Choice {
        value: "display",
        text: "Display: the light on the screen",
    },
];

/// The stops a setting's stored value means; anything else is Scene.
pub fn stops_from(value: Option<&str>) -> Stops {
    match value {
        Some("display") => Stops::Display,
        _ => Stops::Scene,
    }
}

/// The middle value of `values` (the mean of the two middle ones for an even count); `None` for none. A median, not
/// a mean, so one glared or damaged patch cannot move it.
pub fn median(values: impl IntoIterator<Item = f64>) -> Option<f64> {
    let mut v: Vec<f64> = values.into_iter().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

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
    /// What the greys' stops mean.
    pub stops: Stops,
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
            stops: Stops::Scene,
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
            stops: stops_from(get(STOPS_SETTING).as_deref()),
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
    /// A grey's scene stops could not be found (the light is beyond what the Output shows or below what it
    /// keeps): its display stops are given, and the readout says so.
    pub stops_fell_back: bool,
    /// The overall readouts: the median of the greys' stops, of the 18 colours' colour-only delta E and of the
    /// greys' colour delta E (the cast). A median, so one glared or damaged patch cannot move it; a patch that
    /// read nothing is left out.
    pub median_stops: Option<f64>,
    pub median_colour: Option<f64>,
    pub median_cast: Option<f64>,
    /// Half the side of each patch's target box, in Cb/Cr.
    pub box_half: [f64; PATCHES],
    /// The worst few that are beyond their tolerance.
    pub flagged: [bool; PATCHES],
    /// What each window averaged, Output code values.
    pub measured: [Option<[f64; 3]>; PATCHES],
    /// Pixels in the windows that were read, for the trace's brightness.
    pub window_pixels: u32,
}

impl Ready {
    /// The median exposure of the greys is beyond the tolerance: the overall readout shows red.
    pub fn overall_out(&self) -> bool {
        self.median_stops.is_some_and(|s| s.abs() > STOPS_TOLERANCE)
    }

    /// The overall readout on the chart in the Channel Viewer: one line, the median exposure of the greys in stops
    /// (signed), the median colour delta E of the colours and the median cast of the greys. `None` when no patch
    /// read anything.
    pub fn overall_text(&self) -> Option<String> {
        let parts = self.overall_parts();
        (!parts.is_empty()).then(|| parts.join(OVERALL_SEPARATOR))
    }

    /// The parts of the overall readout, most important first: the exposure, then the colour, then the grey cast.
    /// A Panel too narrow for the whole line keeps the first parts that fit (`chart_overlay::fit_parts`).
    pub fn overall_parts(&self) -> Vec<String> {
        let mut parts = Vec::new();
        if let Some(s) = self.median_stops {
            let tail = if self.stops_fell_back {
                " (screen)"
            } else {
                ""
            };
            parts.push(format!(
                "Exposure {} stops{tail}",
                crate::chart_overlay::signed_tenths(s)
            ));
        }
        if let Some(c) = self.median_colour {
            parts.push(format!("Colour {}", crate::chart_overlay::delta_e_text(c)));
        }
        if let Some(c) = self.median_cast {
            parts.push(format!(
                "Grey cast {}",
                crate::chart_overlay::delta_e_text(c)
            ));
        }
        parts
    }
}

/// What is written between the overall readout's parts.
pub const OVERALL_SEPARATOR: &str = "  ·  ";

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
        let colour = targets.colour_delta_es(&measured);
        let delta_e: [Option<f64>; PATCHES] = std::array::from_fn(|i| colour[i]);
        let reads: [Option<crate::chart_reference::StopsRead>; PATCHES] =
            std::array::from_fn(|i| {
                measured[i]
                    .filter(|_| grey(i))
                    .and_then(|m| targets.stops_in(i + 1, m, inputs.config.stops))
            });
        let stops: [Option<f64>; PATCHES] = std::array::from_fn(|i| reads[i].map(|r| r.stops));
        let stops_fell_back = reads.iter().flatten().any(|r| r.fell_back);
        let median_stops = median(stops.iter().flatten().copied());
        let median_colour = median((0..FIRST_GREY - 1).filter_map(|i| delta_e[i]));
        let median_cast = median((FIRST_GREY - 1..PATCHES).filter_map(|i| delta_e[i]));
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
            stops_fell_back,
            median_stops,
            median_colour,
            median_cast,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_ignores_one_wild_value_where_the_mean_does_not() {
        // Odd count: the middle one. Even count: the mean of the middle two. Sorted by hand: 1, 2, 3, 4, 100.
        assert_eq!(median([3.0, 100.0, 1.0, 2.0, 4.0]), Some(3.0));
        assert_eq!(median([4.0, 1.0, 3.0, 2.0]), Some(2.5));
        // One glared patch among six greys: the median of 0.1 x5 and 5.0 is 0.1, the mean would be 0.92.
        assert_eq!(median([0.1, 0.1, 5.0, 0.1, 0.1, 0.1]), Some(0.1));
        assert_eq!(median([]), None);
        assert_eq!(
            median([f64::NAN]),
            None,
            "a number that is not one is left out"
        );
        assert_eq!(median([-0.4]), Some(-0.4));
    }

    #[test]
    fn stops_default_to_scene_and_anything_else_is_scene() {
        assert_eq!(stops_from(None), Stops::Scene);
        assert_eq!(stops_from(Some("display")), Stops::Display);
        assert_eq!(stops_from(Some("rubbish")), Stops::Scene);
    }
}

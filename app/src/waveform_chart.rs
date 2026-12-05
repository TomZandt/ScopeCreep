//! The Waveform's Chart mode (#331, spec #322, ADR 0065): what it settles on the CPU side. The measuring is the
//! waveform's own shader (it counts only the six grey patches' sample windows); this module holds the shared
//! switch's seat, the six fixed target lines and the exposure note.
//!
//! Think of a row of six pegs on a shelf, each with a chalk line where its top should reach. The Waveform shows
//! only the pegs (the greys of the chart, at their place across the picture) and the chalk lines are drilled once
//! for a chart edition and a Colour Setup: grading in Resolve moves the pegs, never the lines, and the colourist
//! adjusts until each peg's top meets its line. The exposure note says how far off patch 22 (neutral 5) is, so
//! the colourist knows which way to move before the lines are close enough to read.
use crate::chart_mode::ChartMode;
use crate::chart_quad::{ChartProbe, Quad, window_corners};
use crate::chart_reference::{ChartError, ChartTargets, Edition, FIRST_GREY, STOPS_TOLERANCE};
use crate::colour_setup::{ColourSetup, Levels};
use crate::display::PanelId;
use crate::vectorscope_chart::{ChartState, MODE_SETTING};

/// The grey patches the Waveform plots: 19 to 24, the chart's bottom row.
pub const GREYS: std::ops::RangeInclusive<usize> = FIRST_GREY..=crate::chart_quad::PATCHES;

/// Neutral 5, the patch whose exposure the note reports (middle grey on the chart).
pub const NEUTRAL_FIVE: usize = 22;

/// Whether a Panel's settings have the Chart chip on.
pub fn is_on(settings: &crate::settings::Settings) -> bool {
    settings.get(MODE_SETTING).map(String::as_str) == Some("on")
}

/// One grey patch's target on the Waveform: where across the picture its sample window sits (as shares of the
/// picture's width, left to right) and the code its reference luma lands on in the waveform's own scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetLine {
    /// The patch's number, 19 to 24.
    pub patch: usize,
    pub left: f32,
    pub right: f32,
    /// On the 10-bit scale the Levels give (a fractional code is between two rows).
    pub code: f32,
}

/// What the Waveform's Chart mode shows now.
#[derive(Clone, Debug)]
pub enum View {
    /// Off: the Waveform is what it always was.
    Off,
    /// Nothing to plot against: the short words to say so.
    Message(Vec<String>),
    /// A chart is drawn: its fixed targets, with the chart's quad and the sample window.
    Chart(Box<Drawn>),
}

#[derive(Clone, Debug)]
pub struct Drawn {
    pub targets: ChartTargets,
    pub quad: Quad,
    pub share: f64,
}

/// The targets of one set of inputs are kept: they depend only on the chart edition, the Colour Setup and the
/// luma weights.
#[derive(Default)]
pub struct Cache {
    key: Option<(Edition, Option<ColourSetup>, [u64; 3])>,
    value: Option<Result<ChartTargets, ChartError>>,
}

/// The Waveform's seat in Chart mode: the shared switch with its own Panel id, the project's Colour Setup and
/// the targets last made. Shared by the luma Waveform and the Colour Waveform, which counts the same pixels.
#[derive(Default)]
pub struct Seat {
    pub on: bool,
    pub seat: Option<(ChartMode, PanelId)>,
    pub setup: Option<ColourSetup>,
    pub cache: Cache,
}

impl Seat {
    /// The probe that holds the chart's place, once a Channel Viewer has made it.
    pub fn probe(&self) -> Option<ChartProbe> {
        self.seat
            .as_ref()
            .and_then(|(mode, _)| mode.probe_if_made())
    }

    /// What Chart mode has to show, for a waveform that measures with `weights`.
    pub fn view(&mut self, weights: [f64; 3]) -> View {
        if !self.on {
            return View::Off;
        }
        let Some((mode, _)) = &self.seat else {
            return View::Off;
        };
        if mode.carrier().is_none() {
            return View::Message(ChartState::NoViewer.message());
        }
        let Some(quad) = mode.probe_if_made().and_then(|p| p.quad()) else {
            return View::Message(ChartState::NoChart.message());
        };
        let edition = mode.edition();
        let share = mode
            .probe_if_made()
            .map_or(crate::chart_quad::DEFAULT_WINDOW, |p| p.window_share());
        let key = (edition, self.setup.clone(), weights.map(f64::to_bits));
        if self.cache.key.as_ref() != Some(&key) {
            self.cache.value = Some(ChartTargets::render(edition, self.setup.as_ref(), weights));
            self.cache.key = Some(key);
        }
        match self.cache.value.as_ref().expect("made above") {
            Ok(targets) => View::Chart(Box::new(Drawn {
                targets: targets.clone(),
                quad,
                share,
            })),
            Err(ChartError::Unsupported(why)) => {
                View::Message(ChartState::Unsupported(why.clone()).message())
            }
        }
    }
}

impl Drawn {
    /// The six target lines for a picture `columns` wide, in the code scale of `levels`.
    pub fn lines(&self, weights: [f64; 3], levels: Levels, columns: u32) -> Vec<TargetLine> {
        let (scale, offset) = levels.scale_and_offset();
        let width = columns.max(1) as f64;
        GREYS
            .filter_map(|number| {
                let corners = window_corners(&self.quad, number - 1, self.share)?;
                let (left, right) = corners
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, r), p| (l.min(p[0]), r.max(p[0])));
                let output = self.targets.patches[number - 1].output;
                let luma = weights[0] * output[0] + weights[1] * output[1] + weights[2] * output[2];
                Some(TargetLine {
                    patch: number,
                    left: (left / width).clamp(0.0, 1.0) as f32,
                    right: (right / width).clamp(0.0, 1.0) as f32,
                    code: (luma * scale + offset) as f32,
                })
            })
            .collect()
    }

    /// Exposure of neutral 5 against its fixed reference, in stops (negative under), from what the chart probe
    /// last read. `None` until it has read the patch.
    pub fn stops(&self, probe: &ChartProbe) -> Option<f64> {
        let measured = probe.readings()?[NEUTRAL_FIVE - 1]?.rgb;
        self.targets.stops(NEUTRAL_FIVE, measured)
    }
}

/// The plain words for an exposure `stops` off (negative under): nothing within the tolerance.
pub fn exposure_note(stops: f64) -> Option<String> {
    if !stops.is_finite() || stops.abs() <= STOPS_TOLERANCE {
        return None;
    }
    Some(format!(
        "Exposure about {:.1} stops {}",
        stops.abs(),
        if stops < 0.0 { "under" } else { "over" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_is_silent_within_the_tolerance_and_plain_beyond_it() {
        assert_eq!(exposure_note(0.0), None);
        assert_eq!(exposure_note(0.3), None);
        assert_eq!(exposure_note(-0.29), None);
        assert_eq!(
            exposure_note(-0.6).as_deref(),
            Some("Exposure about 0.6 stops under")
        );
        assert_eq!(
            exposure_note(1.04).as_deref(),
            Some("Exposure about 1.0 stops over")
        );
        assert_eq!(exposure_note(f64::NAN), None);
    }
}

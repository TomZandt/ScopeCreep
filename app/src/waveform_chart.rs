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
use crate::chart_reference::{
    ChartError, ChartTargets, Edition, FIRST_GREY, STOPS_TOLERANCE, Stops, StopsRead,
};
use crate::colour_setup::{ColourSetup, Levels};
use crate::display::PanelId;
use crate::vectorscope_chart::{ChartState, MODE_SETTING};

/// The grey patches the Waveform plots: 19 to 24, the chart's bottom row.
pub const GREYS: std::ops::RangeInclusive<usize> = FIRST_GREY..=crate::chart_quad::PATCHES;

/// Neutral 5, the patch of middle grey (about 18 % reflectance): the one target box that carries a label (#334).
pub const MID_GREY: usize = 22;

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
    /// The codes the grey sits at when it is [`STOPS_TOLERANCE`] stops under and over its target: the box's
    /// bottom and top (the band is not even about the target on a curved scale).
    pub low: f32,
    pub high: f32,
    /// The grey was read and is beyond the tolerance (the Vectorscope flags it the same way).
    pub flagged: bool,
    /// Which way the grey read from its target, when it was read: negative under (its trace is below the box),
    /// positive over (above it). A label that must go over or under its box goes on the side the trace is not.
    pub stops: Option<f32>,
    /// Where the grey's trace sits (the luma code of what its window read), when it was read: what a label must
    /// keep clear of in the grey's own columns and in its neighbours'.
    pub read: Option<f32>,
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
    /// What the greys' stops mean.
    pub meaning: Stops,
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
                meaning: mode.stops(),
            })),
            Err(ChartError::Unsupported(why)) => {
                View::Message(ChartState::Unsupported(why.clone()).message())
            }
        }
    }
}

impl Drawn {
    /// The six target lines for a picture `columns` wide, in the code scale of `levels`.
    pub fn lines(
        &self,
        weights: [f64; 3],
        levels: Levels,
        columns: u32,
        probe: Option<&ChartProbe>,
    ) -> Vec<TargetLine> {
        let (scale, offset) = levels.scale_and_offset();
        let readings = probe.and_then(|p| p.readings());
        let code_of = |rgb: [f64; 3]| {
            (weights[0] * rgb[0] + weights[1] * rgb[1] + weights[2] * rgb[2]) * scale + offset
        };
        let width = columns.max(1) as f64;
        GREYS
            .filter_map(|number| {
                let corners = window_corners(&self.quad, number - 1, self.share)?;
                let (left, right) = corners
                    .iter()
                    .fold((f64::MAX, f64::MIN), |(l, r), p| (l.min(p[0]), r.max(p[0])));
                let output = self.targets.patches[number - 1].output;
                let code = code_of(output);
                let at = |stops: f64| {
                    self.targets
                        .grey_at(number, stops, self.meaning)
                        .map_or(code, code_of)
                };
                let read = readings
                    .and_then(|r| r[number - 1])
                    .and_then(|r| self.targets.stops_in(number, r.rgb, self.meaning))
                    .map(|s| s.stops);
                let read_code = readings
                    .and_then(|r| r[number - 1])
                    .map(|r| code_of(r.rgb) as f32);
                let flagged = read.is_some_and(|s| s.abs() > STOPS_TOLERANCE);
                Some(TargetLine {
                    patch: number,
                    left: (left / width).clamp(0.0, 1.0) as f32,
                    right: (right / width).clamp(0.0, 1.0) as f32,
                    code: code as f32,
                    low: at(-STOPS_TOLERANCE) as f32,
                    high: at(STOPS_TOLERANCE) as f32,
                    flagged,
                    stops: read.map(|s| s as f32),
                    read: read_code,
                })
            })
            .collect()
    }

    /// The overall exposure against the fixed references: the median of the six greys' stops (negative under) in
    /// the meaning chosen, from what the chart probe last read, and whether any grey fell back to display stops.
    /// A median, so one glared or damaged patch cannot move it; a patch that read nothing is left out. `None`
    /// until a grey has been read.
    pub fn stops(&self, probe: &ChartProbe) -> Option<StopsRead> {
        let readings = probe.readings()?;
        let reads: Vec<StopsRead> = GREYS
            .filter_map(|n| {
                let rgb = readings[n - 1]?.rgb;
                self.targets.stops_in(n, rgb, self.meaning)
            })
            .collect();
        Some(StopsRead {
            stops: crate::vectorscope_chart::median(reads.iter().map(|r| r.stops))?,
            fell_back: reads.iter().any(|r| r.fell_back),
        })
    }
}

/// The plain words for an exposure `read` off (negative under): nothing within the tolerance.
pub fn exposure_note(read: StopsRead) -> Option<String> {
    let stops = read.stops;
    if !stops.is_finite() || stops.abs() <= STOPS_TOLERANCE {
        return None;
    }
    Some(format!(
        "Exposure about {:.1} stops {}{}",
        stops.abs(),
        if stops < 0.0 { "under" } else { "over" },
        if read.fell_back { " (screen)" } else { "" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_note_is_silent_within_the_tolerance_and_plain_beyond_it() {
        let read = |stops, fell_back| StopsRead { stops, fell_back };
        assert_eq!(exposure_note(read(0.0, false)), None);
        assert_eq!(exposure_note(read(0.3, false)), None);
        assert_eq!(exposure_note(read(-0.29, false)), None);
        assert_eq!(
            exposure_note(read(-0.6, false)).as_deref(),
            Some("Exposure about 0.6 stops under")
        );
        assert_eq!(
            exposure_note(read(1.04, true)).as_deref(),
            Some("Exposure about 1.0 stops over (screen)")
        );
        assert_eq!(exposure_note(read(f64::NAN, false)), None);
    }
}

//! What the Vectorscope - White Balance plot's Range and Picker size sliders mean in the units a colourist thinks in
//! (#345, ADR 0066 addendum): delta E 2000 for the plot's edge and for the tolerance circle, source pixels and a
//! share of the picture's width for the box. Pure: no GPU, no window.
//!
//! Think of a map centred on home (a perfect grey). Full is the country, a middle range a street map, a close one
//! your own garden: a slight cast that is a speck on the country map is a clear offset on the garden map. The
//! Range slider is the map's scale; this file says, in delta E, how far from home the map's edge is.
//!
//! How many delta E a given Cb/Cr distance is depends on how light the grey is (delta E is worked out in a
//! lightness-aware space), so the readout is for the picker box's own average lightness and is an approximation
//! away from it. The measurement goes through [`ChartTargets`], the Output Conversion the Panel already uses.
use crate::chart_reference::ChartTargets;
use crate::settings::Amount;

/// The Vectorscope's own plane, Cb or Cr at the plot's edge: the Range's Full end stop.
pub const FULL_EDGE: f64 = 0.66;

/// A Cb/Cr the measured reach cannot pass (`ChartTargets::chroma_reach` searches up to 0.5): an edge this wide is a
/// cap, not what was asked for.
const REACH_LIMIT: f64 = 0.49;

/// The tolerance circle's radius in Cb/Cr when the Output Colour Space cannot be placed and there are no targets
/// to measure it with: about 1 delta E on a mid grey (0.0029, measured in the research note), scaled by the
/// tolerance in delta E.
const ASSUMED_CIRCLE_PER_DELTA_E: f64 = 0.003;

/// The Tolerance slider: the tolerance circle's delta E 2000, 1.0 by default. A setting of this Panel until #339
/// folds it into the shared tolerance.
pub const TOLERANCE_AMOUNT: Amount = Amount {
    min: 0.2,
    max: 5.0,
    step: 0.1,
    default: 1.0,
    unit: " ΔE",
    decimals: 1,
    legacy: &[],
};

/// The Range slider: a zoom measured against the circle, the plot's edge as a multiple of the tolerance, from 1.25
/// (the circle always fits with room to show how far out you are) to 20, 2 by default (the circle half way out).
/// Full, the Vectorscope's plane, is its own switch past the end. A list value an earlier version saved reads as
/// the multiple that gave about the same edge on a mid grey against a 1 delta E circle (Close, 0.025, is 8.6 times
/// the 0.0029 of a delta E; Wide, 0.1, is past the end). A saved "full" is not a zoom: [`saved_full`] turns the
/// Full switch on for it.
pub const ZOOM_AMOUNT: Amount = Amount {
    min: 1.25,
    max: 20.0,
    step: 0.25,
    default: 2.0,
    unit: " ×",
    decimals: 2,
    legacy: &[("close", 8.5), ("wide", 20.0)],
};

/// Whether an earlier version's saved Range was "full": Full is its own switch now, so that value turns the switch on
/// and the slider keeps its default.
pub fn saved_full(range: Option<&str>) -> bool {
    range == Some("full")
}

/// The Picker size slider: the box's side in source pixels (the old Small, Medium and Large are 16, 32 and 64).
pub const BOX_AMOUNT: Amount = Amount {
    min: 8.0,
    max: 128.0,
    step: 2.0,
    default: 32.0,
    unit: " px",
    decimals: 0,
    legacy: &[("small", 16.0), ("medium", 32.0), ("large", 64.0)],
};

/// The mid grey, as Output code, used before the picker has read anything.
pub const MID_GREY: f64 = 0.5;

/// The Range as set: the zoom (the edge as a multiple of the tolerance) and the Full switch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub times: f32,
    pub full: bool,
}

/// The Picker size as set: the box's side in source pixels (0: no box, the Panel plots the chart), and the
/// picture's width when known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PickerBox {
    pub side: u32,
    pub picture_width: Option<u32>,
}

/// What the sliders mean right now, for the picker box's own average colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Readout {
    /// The tolerance circle's delta E 2000, and its radius in Cb/Cr on the picker's grey (the mean of the four ways).
    pub tolerance: f64,
    pub circle: f64,
    /// Whether the plot draws the circle (the picker does; the chart's greys have their boxes).
    pub circle_shown: bool,
    /// Cb or Cr at the plot's edge: what the plot is drawn to. N times the tolerance in delta E, or Full; never
    /// past the Full plane's radius.
    pub edge: f64,
    /// The Range as set; `zoom.full` is the switch, never turned on for the colourist.
    pub zoom: Zoom,
    /// That edge in delta E 2000 on the picker's grey: N times the tolerance, or what the Full plane's radius is
    /// when N times the tolerance would reach past it; `None` at Full.
    pub edge_delta_e: Option<f64>,
    pub picker: PickerBox,
}

/// The readout for a circle of `tolerance` delta E, a plot `zoom` wide and a box `picker` on the picture, for a box
/// whose pixels average `mean` (Output code, `None` before a read: mid grey), using `targets` for the Output
/// Conversion and `weights` for the Measured Space's luma. The edge is `zoom.times` times the tolerance in delta
/// E, so the circle is about the same share of the plot at a given zoom whatever the tolerance; where that would
/// reach past the Vectorscope's plane the edge stops at the plane's radius and the delta E is the plane's.
pub fn readout(
    targets: Option<&ChartTargets>,
    weights: [f64; 3],
    mean: Option<[f64; 3]>,
    tolerance: f64,
    zoom: Zoom,
    picker: PickerBox,
) -> Readout {
    let luma = mean.map_or(MID_GREY, |m| {
        (weights[0] * m[0] + weights[1] * m[1] + weights[2] * m[2]).clamp(0.0, 1.0)
    });
    let grey = [luma; 3];
    // Without targets (an Output Colour Space that cannot be placed) the caller asks for the assumed Rec.709.
    let circle = targets.map_or(ASSUMED_CIRCLE_PER_DELTA_E * tolerance, |t| {
        t.chroma_reach(grey, weights, tolerance)
    });
    // The edge is `zoom` times the tolerance in delta E, so the readout says exactly that; delta E is a little
    // sublinear in Cb/Cr, so the circle is a hair larger than 1 / zoom of the plot at large zooms.
    let wanted = zoom.times as f64 * tolerance;
    let wide = targets.map_or(zoom.times as f64 * circle, |t| {
        t.chroma_reach(grey, weights, wanted)
    });
    let (edge, edge_delta_e) = if zoom.full {
        (FULL_EDGE, None)
    } else if wide >= REACH_LIMIT {
        // The search for a reach stops at `REACH_LIMIT` (or the edge is past the plane without targets): the asked
        // delta E is not what the plot shows, so say what the capped edge is.
        let edge = wide.min(FULL_EDGE);
        let shown = targets.map_or(wanted * edge / wide, |t| {
            t.delta_e_at_chroma(grey, weights, edge)
        });
        (edge, Some(shown))
    } else {
        (wide, Some(wanted))
    };
    Readout {
        tolerance,
        circle,
        circle_shown: true,
        edge,
        zoom,
        edge_delta_e,
        picker,
    }
}

impl Readout {
    /// The readout in the words a colourist reads: the circle and the edge in delta E first, the Cb/Cr value
    /// after, then the box.
    pub fn text(&self) -> String {
        let value = if self.edge < 0.01 {
            format!("{:.4}", self.edge)
        } else {
            format!("{:.3}", self.edge)
        };
        let circle = if self.circle_shown {
            format!("Circle = {:.1} ΔE  ·  ", self.tolerance)
        } else {
            String::new()
        };
        let mut text = match self.edge_delta_e {
            Some(de) => format!("{circle}Edge = {de:.1} ΔE  ·  Cb/Cr ±{value}"),
            None if self.zoom.full => {
                format!("{circle}Full: the Vectorscope's plane  ·  Cb/Cr ±{value}")
            }
            None => format!("{circle}Edge Cb/Cr ±{value}"),
        };
        if let Some(b) = self.box_text() {
            text.push_str(&format!("  ·  {b}"));
        }
        text
    }

    /// The Picker size readout: the box in pixels and, once a frame has said how wide the picture is, as a share of
    /// its width.
    pub fn box_text(&self) -> Option<String> {
        let PickerBox {
            side,
            picture_width,
        } = self.picker;
        if side == 0 {
            return None;
        }
        Some(match picture_width.filter(|w| *w > 0) {
            Some(width) => format!(
                "Box {} px, {:.1} % of the width",
                side,
                100.0 * side as f64 / width as f64
            ),
            None => format!("Box {side} px"),
        })
    }
}

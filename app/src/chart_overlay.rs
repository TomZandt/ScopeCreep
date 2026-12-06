//! The chart overlay on the Channel Viewer (#328, spec #322): drawing a chart with a diagonal drag, the quad with
//! its four corner handles and 24 sample boxes, and dragging the handles. Like Resolve's colour chart tool.
//!
//! Everything here is pure: a pointer event goes into the [`ChartEditor`] with the picture's current [`Mapping`]
//! (where the picture sits on screen) and the chart's place comes out in source pixels, in the [`ChartProbe`];
//! [`drawn`] and [`shapes`] turn that place back into screen positions and flat shapes. The Channel Viewer owns
//! the GPU and the pointer routing (`picture_view.rs`). Because the same [`Mapping`] carries the pointer in and the
//! handles out, a handle always sits on the picture pixel under the pointer, at any zoom.
//!
//! Think of a transparent sheet laid over a photo print: the sheet is the overlay, the pins are the handles, and the
//! print can be slid and magnified under it without the pins losing their pixels, because the pins are fixed to
//! the print, not to the glass.
use crate::chart_quad::{ChartProbe, PATCHES, Point, Quad, window_corners};
use crate::display::ScaleText;
use crate::style;
use crate::zoom::View;
use scopecreep_accuracy::colour::V3;

/// Where the picture sits on screen: its rectangle in device pixels (running past the Panel when zoomed) and its
/// size in source pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mapping {
    rect: [f32; 4],
    size: [u32; 2],
    /// The part of the rectangle that is on the Panel (left, top, width, height).
    visible: [f32; 4],
}

impl Mapping {
    pub fn new(view: &View, size: [u32; 2]) -> Mapping {
        let p = view.placement;
        Mapping {
            rect: [p.x, p.y, p.w, p.h],
            size,
            visible: view.visible,
        }
    }

    /// Where the source point `p` is on screen.
    pub fn to_screen(&self, p: Point) -> [f32; 2] {
        [
            self.rect[0] + (p[0] / self.size[0] as f64 * self.rect[2] as f64) as f32,
            self.rect[1] + (p[1] / self.size[1] as f64 * self.rect[3] as f64) as f32,
        ]
    }

    /// The source point under the screen point `s`.
    pub fn to_source(&self, s: [f32; 2]) -> Point {
        [
            (s[0] - self.rect[0]) as f64 / self.rect[2] as f64 * self.size[0] as f64,
            (s[1] - self.rect[1]) as f64 / self.rect[3] as f64 * self.size[1] as f64,
        ]
    }

    /// Device pixels a source pixel is on screen, across and down.
    pub fn pixel(&self) -> [f64; 2] {
        [
            self.rect[2] as f64 / self.size[0] as f64,
            self.rect[3] as f64 / self.size[1] as f64,
        ]
    }

    /// Whether the screen point `s` is on the part of the picture the Panel shows.
    pub fn shows(&self, s: [f32; 2]) -> bool {
        let [l, t, w, h] = self.visible;
        s[0] >= l && s[1] >= t && s[0] < l + w && s[1] < t + h
    }

    /// The part of the picture on the Panel (left, top, width, height, device pixels).
    pub fn visible(&self) -> [f32; 4] {
        self.visible
    }

    fn clamp(&self, p: Point) -> Point {
        [
            p[0].clamp(0.0, self.size[0] as f64),
            p[1].clamp(0.0, self.size[1] as f64),
        ]
    }
}

/// What a pointer press took hold of.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grab {
    /// A new chart is being drawn from this corner; `previous` comes back if the drag stays too short to be one.
    Draw { from: Point, previous: Option<Quad> },
    /// Handle `index` (a corner of the quad), held `offset` source pixels from the pointer's point.
    Handle { index: usize, offset: Point },
}

/// The pointer's part in the chart: a press on a handle takes it, a press anywhere else on the picture starts a new
/// chart, a drag moves the handle or the new chart's far corner, a release lets go. It holds only the grab; the
/// chart itself is in the [`ChartProbe`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ChartEditor {
    grab: Option<Grab>,
}

impl ChartEditor {
    /// Whether a drag is going.
    pub fn busy(&self) -> bool {
        self.grab.is_some()
    }

    /// The left button went down at `at` (device pixels). `false` when it is off the picture (nothing is taken).
    pub fn press(
        &mut self,
        probe: &ChartProbe,
        mapping: &Mapping,
        scale: f32,
        at: [f32; 2],
    ) -> bool {
        if !mapping.shows(at) {
            return false;
        }
        let here = mapping.to_source(at);
        let quad = probe.quad();
        let held = quad.and_then(|q| {
            nearest_handle(&q, mapping, at, style::SPACE_CHART_HIT * scale)
                .map(|index| (index, q.corners[index]))
        });
        self.grab = Some(match held {
            Some((index, handle)) => Grab::Handle {
                index,
                offset: [handle[0] - here[0], handle[1] - here[1]],
            },
            None => Grab::Draw {
                from: mapping.clamp(here),
                previous: quad,
            },
        });
        true
    }

    /// The pointer moved to `at` with the button down. `false` when nothing is held.
    pub fn drag(
        &mut self,
        probe: &ChartProbe,
        mapping: &Mapping,
        scale: f32,
        at: [f32; 2],
    ) -> bool {
        let Some(grab) = self.grab else { return false };
        let here = mapping.to_source(at);
        match grab {
            Grab::Draw { from, previous } => {
                let to = mapping.clamp(here);
                let pixel = mapping.pixel();
                let least = (style::SPACE_CHART_MIN_DRAG * scale) as f64;
                let long_enough = (to[0] - from[0]).abs() * pixel[0] >= least
                    && (to[1] - from[1]).abs() * pixel[1] >= least;
                let want = if long_enough {
                    Some(Quad::from_diagonal(from, to))
                } else {
                    previous
                };
                if probe.quad() != want {
                    probe.set_quad(want);
                }
            }
            Grab::Handle { index, offset } => {
                let Some(quad) = probe.quad() else {
                    return true;
                };
                let to = [here[0] + offset[0], here[1] + offset[1]];
                if let Some(moved) = move_handle(&quad, index, to, mapping.size)
                    && moved != quad
                {
                    probe.set_quad(Some(moved));
                }
            }
        }
        true
    }

    /// The button went up. `false` when nothing was held.
    pub fn release(&mut self) -> bool {
        self.grab.take().is_some()
    }
}

/// The handle of `quad` nearest to `at` within `radius` device pixels (corners win a tie).
pub fn nearest_handle(quad: &Quad, mapping: &Mapping, at: [f32; 2], radius: f32) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, h) in quad.corners.iter().enumerate() {
        let s = mapping.to_screen(*h);
        let d = ((s[0] - at[0]).powi(2) + (s[1] - at[1]).powi(2)).sqrt();
        if d <= radius && best.is_none_or(|(_, b)| d < b) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

/// `quad` with corner `index` taken to `to` (source pixels), so dragging a corner skews the quad. Nothing leaves the
/// picture (`size`), and `None` for a move that would make the quad no chart (bow-tie, flat).
pub fn move_handle(quad: &Quad, index: usize, to: Point, size: [u32; 2]) -> Option<Quad> {
    let mut moved = *quad;
    moved.corners[index] = [
        to[0].clamp(0.0, size[0] as f64),
        to[1].clamp(0.0, size[1] as f64),
    ];
    moved.homography()?;
    Some(moved)
}

/// What the overlay draws, in device pixels: where the four corner handles are and the 24 sample boxes, each as its
/// four corners.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartDrawn {
    pub quad: Quad,
    pub handles: [[f32; 2]; 4],
    pub boxes: Vec<[[f32; 2]; 4]>,
}

/// `quad` with sample boxes `share` of a patch, as the picture is placed by `mapping`.
pub fn drawn(quad: &Quad, share: f64, mapping: &Mapping) -> ChartDrawn {
    let handles = quad.corners.map(|c| mapping.to_screen(c));
    let boxes = (0..PATCHES)
        .filter_map(|i| window_corners(quad, i, share))
        .map(|corners| corners.map(|c| mapping.to_screen(c)))
        .collect();
    ChartDrawn {
        quad: *quad,
        handles,
        boxes,
    }
}

/// A flat shape: four corners (in order round it) and its colour.
pub type Shape = ([[f32; 2]; 4], [f32; 4]);

/// The overlay as flat shapes at `scale` device pixels per logical pixel, back to front: a dark halo under every
/// line, then the light lines, then the handles (a dark square with a light one on it). Neutral colours only, so
/// nothing tints the eye, and the halo makes the thin lines read on a bright patch as well as a dark one.
pub fn shapes(chart: &ChartDrawn, scale: f32) -> Vec<Shape> {
    let weight = |logical: f32| (logical * scale).round().max(1.0);
    let halo = weight(style::CHART_HALO);
    let (dark, light) = (
        style::rgba(style::SURFACE_WINDOW),
        style::rgba(style::STATE_ON),
    );
    let mut lines: Vec<([f32; 2], [f32; 2], f32)> = Vec::new();
    let outline = weight(style::CHART_OUTLINE_WEIGHT);
    for i in 0..4 {
        lines.push((chart.handles[i], chart.handles[(i + 1) % 4], outline));
    }
    let thin = weight(style::LINE_WEIGHT);
    for b in &chart.boxes {
        for i in 0..4 {
            lines.push((b[i], b[(i + 1) % 4], thin));
        }
    }
    let mut out = Vec::new();
    for (a, b, w) in &lines {
        out.push((segment(*a, *b, w + 2.0 * halo), dark));
    }
    for (a, b, w) in &lines {
        out.push((segment(*a, *b, *w), light));
    }
    for h in &chart.handles {
        let side = weight(style::SPACE_CHART_HANDLE);
        out.push((square(*h, side + 2.0 * halo), dark));
        out.push((square(*h, side), light));
    }
    out
}

/// A square of `side` centred on `at`.
fn square(at: [f32; 2], side: f32) -> [[f32; 2]; 4] {
    let r = side / 2.0;
    [
        [at[0] - r, at[1] - r],
        [at[0] + r, at[1] - r],
        [at[0] + r, at[1] + r],
        [at[0] - r, at[1] + r],
    ]
}

/// The line from `a` to `b`, `weight` thick, with square ends so lines meet cleanly at a corner.
fn segment(a: [f32; 2], b: [f32; 2], weight: f32) -> [[f32; 2]; 4] {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = (dx * dx + dy * dy).sqrt().max(1e-6);
    let (ux, uy) = (dx / length, dy / length);
    let half = weight / 2.0;
    let (a, b) = (
        [a[0] - ux * half, a[1] - uy * half],
        [b[0] + ux * half, b[1] + uy * half],
    );
    let (nx, ny) = (-uy * half, ux * half);
    [
        [a[0] + nx, a[1] + ny],
        [b[0] + nx, b[1] + ny],
        [b[0] - nx, b[1] - ny],
        [a[0] - nx, a[1] - ny],
    ]
}

/// What the Vectorscope's Chart mode reads for one patch: the colour a perfect patch has (its target), the colour
/// the window measured, and how far apart they are: delta E on colour alone for a colour patch, exposure in stops
/// for a grey one. Both colours are Output code values, as the picture shows them.
#[derive(Clone, Debug, PartialEq)]
pub struct PatchShown {
    pub reference: V3,
    pub measured: Option<V3>,
    pub delta_e: Option<f64>,
    pub stops: Option<f64>,
    pub flagged: bool,
}

impl PatchShown {
    /// The number written under the patch's window, with its unit: a signed stops value ("-0.4 stops") for a
    /// grey, delta E ("1.3 ΔE") for a colour; `None` when the window read nothing.
    pub fn text(&self) -> Option<String> {
        if let Some(stops) = self.stops {
            return Some(format!("{} stops", signed_tenths(stops)));
        }
        self.delta_e.map(delta_e_text)
    }

    /// A grey's stops with the unit shortened ("-0.4 st"), for a label too narrow for the word. Used only when the
    /// word cannot fit: the full word is preferred.
    pub fn compact_text(&self) -> Option<String> {
        self.stops
            .map(|stops| format!("{} st", signed_tenths(stops)))
    }

    /// The smaller number beside a grey's stops: its colour delta E (the white-balance cast check), with its unit.
    pub fn colour_text(&self) -> Option<String> {
        self.stops.and(self.delta_e).map(delta_e_text)
    }
}

/// A signed value to a tenth ("+0.4", "-1.2"); a hair under zero reads "+0.0", not "-0.0".
pub fn signed_tenths(value: f64) -> String {
    let tenths = (value * 10.0).round() / 10.0 + 0.0;
    format!("{tenths:+.1}")
}

/// A colour difference to a tenth, with its unit: "1.3 ΔE".
pub fn delta_e_text(value: f64) -> String {
    format!("{value:.1} ΔE")
}

/// The words on the Channel Viewer while Chart mode is on and no chart is drawn, and the Vectorscope's own for the
/// same state: one instruction, said the same way in both.
pub const CHANNEL_VIEWER_PROMPT: &str = "Drag across the chart, corner to corner, to place it";
pub const VECTORSCOPE_PROMPT: [&str; 2] = [
    "Drag across the chart in the Channel Viewer,",
    "corner to corner, to place it",
];

/// A patch's number, written in the margin of its cell just below its sample window, never inside it: the text and
/// the dark label it is read on (left, top, width, height). A grey's label has two lines when the margin has room:
/// the stops as `text`, and its colour delta E in `colour` under it, smaller.
#[derive(Clone, Debug, PartialEq)]
pub struct NumberDrawn {
    pub text: String,
    pub colour: Option<String>,
    pub backing: [f32; 4],
}

/// What the overlay draws for one patch, in device pixels: the swatch in the sample window and the number in the
/// cell's margin below it. Either part is left out when there is no room for it to read: the number goes first (it
/// needs the margin, which runs out before the window does), and a grey's smaller number goes before its larger one.
#[derive(Clone, Debug, PartialEq)]
pub struct CellDrawn {
    /// The patch, 0 to 23.
    pub index: usize,
    /// The split swatch (left, top, width, height): the reference colour over the measured one.
    pub swatch: Option<[f32; 4]>,
    pub reference: V3,
    pub measured: Option<V3>,
    pub number: Option<NumberDrawn>,
    /// A bar along the bottom of a flagged patch's swatch, or above its number with no swatch.
    pub flag_bar: Option<[f32; 4]>,
    pub flagged: bool,
}

/// The height of a label's first row (the number) and of its second (a grey's colour delta E, in the smaller type),
/// device pixels at `scale`.
fn label_rows(scale: f32) -> [f32; 2] {
    [
        style::TYPE_SCALE * scale * style::CHART_LABEL_LINE,
        style::TYPE_SCALE_SMALL * scale * style::CHART_LABEL_LINE,
    ]
}

/// The size of a sample window on screen: its mean width and height (an edge of the four, either way).
fn window_size(corners: &[[f32; 2]; 4]) -> [f32; 2] {
    let length = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    [
        (length(corners[0], corners[1]) + length(corners[3], corners[2])) / 2.0,
        (length(corners[0], corners[3]) + length(corners[1], corners[2])) / 2.0,
    ]
}

/// The swatch of each of the chart's windows that is on the Panel, and its number in the margin of the patch's cell
/// below the window (the cell is the window over `share`, so the margin is what the window leaves), at `scale`
/// device pixels per logical pixel. `shown` is the 24 patches in chart order.
pub fn cells(
    chart: &ChartDrawn,
    shown: &[PatchShown],
    mapping: &Mapping,
    share: f64,
    scale: f32,
) -> Vec<CellDrawn> {
    let pad = style::SPACE_CHART_CELL_PAD * scale;
    let [line, line_small] = label_rows(scale);
    // The monospaced advance of a label's text, and of its smaller second line.
    let glyph = style::SPACE_CHAR_WIDTH * scale;
    let glyph_small = glyph * style::TYPE_SCALE_SMALL / style::TYPE_SCALE;
    let swatch_least = style::SPACE_CHART_SWATCH_MIN * scale;
    let bar = (style::SPACE_CHART_FLAG_BAR * scale).round().max(1.0);
    let share = (share as f32).clamp(0.1, 1.0);
    let mut out = Vec::new();
    for (index, (corners, patch)) in chart.boxes.iter().zip(shown).enumerate() {
        let centre = [
            corners.iter().map(|c| c[0]).sum::<f32>() / 4.0,
            corners.iter().map(|c| c[1]).sum::<f32>() / 4.0,
        ];
        if !mapping.shows(centre) {
            continue;
        }
        let [w, h] = window_size(corners);
        let (inner_w, inner_h) = ((w - 2.0 * pad).round(), (h - 2.0 * pad).round());
        let left = (centre[0] - inner_w / 2.0).round();
        let top = (centre[1] - inner_h / 2.0).round();
        let swatch = (inner_w >= swatch_least && inner_h >= swatch_least)
            .then_some([left, top, inner_w, inner_h]);
        // The margin of the cell below the window: the window's bottom edge to the cell's, less a pad each side.
        let (cell_w, margin) = (w / share, h * (1.0 - share) / (2.0 * share));
        let label_w = (cell_w - 2.0 * pad).round();
        let label_top = (centre[1] + h / 2.0 + pad).round();
        // Rows that fit: one pad above the label (between it and the window), the label running to the cell's edge,
        // where the next patch's margin begins (its own window keeps its distance).
        let room = margin - pad;
        let lines = if room >= line + line_small {
            2
        } else {
            usize::from(room >= line)
        };
        let mut number = None;
        // The full word if it fits the label, the short unit if only that does, else no number.
        let fits = |t: &String, advance: f32| t.chars().count() as f32 * advance <= label_w;
        let text = patch
            .text()
            .filter(|t| fits(t, glyph))
            .or_else(|| patch.compact_text().filter(|t| fits(t, glyph)));
        if let Some(text) = text.filter(|_| lines >= 1) {
            let colour = patch
                .colour_text()
                .filter(|t| lines >= 2 && fits(t, glyph_small));
            let height = line + if colour.is_some() { line_small } else { 0.0 };
            number = Some(NumberDrawn {
                text,
                colour,
                backing: [
                    (centre[0] - label_w / 2.0).round(),
                    label_top,
                    label_w,
                    height.round(),
                ],
            });
        }
        if swatch.is_none() && number.is_none() {
            continue;
        }
        let flag_bar = patch.flagged.then(|| match (&swatch, &number) {
            (Some([l, t, w, h]), _) => [*l, t + h - bar, *w, bar],
            (None, Some(n)) => [n.backing[0], n.backing[1] - bar, n.backing[2], bar],
            _ => unreachable!("one of the two is drawn"),
        });
        out.push(CellDrawn {
            index,
            swatch,
            reference: patch.reference,
            measured: patch.measured,
            number,
            flag_bar,
            flagged: patch.flagged,
        });
    }
    out
}

/// The cells' flat shapes, back to front: a dark halo round each swatch, its two halves, the dark backing of each
/// number and the flag bar. Drawn under the chart's lines. The numbers themselves are text ([`cell_texts`]).
pub fn cell_shapes(cells: &[CellDrawn], scale: f32) -> Vec<Shape> {
    let halo = (style::CHART_HALO * scale).round().max(1.0);
    let rect = |[l, t, w, h]: [f32; 4]| [[l, t], [l + w, t], [l + w, t + h], [l, t + h]];
    let dark = style::rgba(style::SURFACE_WINDOW);
    let shown = |c: V3| {
        let c = c.map(|v| (v as f32).clamp(0.0, 1.0));
        [c[0], c[1], c[2], 1.0]
    };
    let mut out = Vec::new();
    for cell in cells {
        if let Some([l, t, w, h]) = cell.swatch {
            out.push((
                rect([l - halo, t - halo, w + 2.0 * halo, h + 2.0 * halo]),
                dark,
            ));
            let half = (h / 2.0).floor();
            out.push((rect([l, t, w, half]), shown(cell.reference)));
            let below = cell.measured.map_or(dark, shown);
            out.push((rect([l, t + half, w, h - half]), below));
        }
        if let Some(number) = &cell.number {
            out.push((rect(number.backing), dark));
        }
        if let Some(bar) = cell.flag_bar {
            out.push((rect(bar), style::rgba(style::STATUS_ERROR)));
        }
    }
    out
}

/// The numbers of `cells` as scale texts, in the warning colour for a flagged patch. A grey's two numbers are two
/// lines of its label: the stops, larger, and under it the colour delta E, smaller.
pub fn cell_texts(cells: &[CellDrawn], scale: f32) -> Vec<ScaleText> {
    let [line, line_small] = label_rows(scale);
    let mut out = Vec::new();
    for cell in cells {
        let Some(number) = cell.number.as_ref() else {
            continue;
        };
        let [left, top, width, _] = number.backing;
        let colour = Some(if cell.flagged {
            style::STATUS_ERROR_TEXT
        } else {
            style::TEXT_HIGH
        });
        let text = |text: &str, middle: f32, small: bool| ScaleText {
            text: text.to_string(),
            left,
            top: top + middle,
            width,
            right_aligned: false,
            centred: true,
            colour,
            small,
        };
        out.push(text(&number.text, line / 2.0, false));
        if let Some(second) = &number.colour {
            out.push(text(second, line + line_small / 2.0, true));
        }
    }
    out
}

/// The overall readout's parts joined, as many from the first as fit `width` device pixels at `scale`: a Panel too
/// narrow for all three numbers shows the most important ones whole, never a number cut off. The first part is
/// kept whatever the width (the Panel clips what it must).
pub fn fit_parts(parts: &[String], width: f32, scale: f32) -> String {
    let glyph = style::SPACE_CHAR_WIDTH * scale;
    let separator = crate::vectorscope_chart::OVERALL_SEPARATOR;
    let mut line = String::new();
    for part in parts {
        let next = if line.is_empty() {
            part.clone()
        } else {
            format!("{line}{separator}{part}")
        };
        if !line.is_empty() && next.chars().count() as f32 * glyph > width {
            break;
        }
        line = next;
    }
    line
}

/// The prompt's band across the top of a Panel of content `area` (left, top, width, height, device pixels).
pub fn prompt_band(area: [f32; 4], scale: f32) -> [f32; 4] {
    let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
    let pad = style::SPACE_CHART_PROMPT_PAD * scale;
    [area[0], area[1], area[2], (line + 2.0 * pad).round()]
}

/// The band holding the overall readout and, under it, the chart's name: two lines.
pub fn readout_band(area: [f32; 4], scale: f32) -> [f32; 4] {
    let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
    let mut band = prompt_band(area, scale);
    band[3] += line;
    band
}

/// The overall readout and the chart's name under it (`edition`, as the Vectorscope's chart setting names it), both
/// centred in the readout band.
pub fn readout_texts(
    area: [f32; 4],
    scale: f32,
    readout: String,
    edition: &str,
    out: bool,
) -> [ScaleText; 2] {
    let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
    let [left, top, width, _] = readout_band(area, scale);
    let pad = style::SPACE_CHART_PROMPT_PAD * scale;
    let first = top + pad + line / 2.0;
    let text = |text: String, y: f32, colour: [u8; 3]| ScaleText {
        text,
        left,
        top: y,
        width,
        right_aligned: false,
        centred: true,
        colour: Some(colour),
        small: false,
    };
    [
        text(
            readout,
            first,
            if out {
                style::STATUS_ERROR_TEXT
            } else {
                style::TEXT_HIGH
            },
        ),
        text(edition.to_string(), first + line, style::TEXT_HIGH),
    ]
}

/// The prompt as a scale text, centred in its band.
pub fn prompt_text(area: [f32; 4], scale: f32) -> ScaleText {
    let [left, top, width, height] = prompt_band(area, scale);
    ScaleText {
        text: CHANNEL_VIEWER_PROMPT.into(),
        left,
        top: top + height / 2.0,
        width,
        right_aligned: false,
        centred: true,
        colour: Some(style::TEXT_HIGH),
        small: false,
    }
}

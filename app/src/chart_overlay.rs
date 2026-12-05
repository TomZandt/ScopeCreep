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
    /// The number written in the patch's window: a signed stops value ("-0.4") for a grey, delta E ("1.3") for a
    /// colour; `None` when the window read nothing.
    pub fn text(&self) -> Option<String> {
        if let Some(stops) = self.stops {
            // + 0.0 turns a rounded -0.0 into 0.0, so a hair under reads "+0.0".
            let tenths = (stops * 10.0).round() / 10.0 + 0.0;
            return Some(format!("{tenths:+.1}"));
        }
        self.delta_e.map(|d| format!("{d:.1}"))
    }

    /// The smaller number beside a grey's stops: its colour delta E (the white-balance cast check).
    pub fn colour_text(&self) -> Option<String> {
        self.stops.and(self.delta_e).map(|d| format!("{d:.1}"))
    }
}

/// The words on the Channel Viewer while Chart mode is on and no chart is drawn, and the Vectorscope's own for the
/// same state: one instruction, said the same way in both.
pub const CHANNEL_VIEWER_PROMPT: &str = "Drag across the chart, corner to corner, to place it";
pub const VECTORSCOPE_PROMPT: [&str; 2] = [
    "Drag across the chart in the Channel Viewer,",
    "corner to corner, to place it",
];

/// A patch's number: the text, and the dark backing it is read on (left, top, width, height). A grey's has the
/// stops as `text` and, while the window is wide enough, its colour delta E in `colour` beside it, smaller.
#[derive(Clone, Debug, PartialEq)]
pub struct NumberDrawn {
    pub text: String,
    pub colour: Option<String>,
    pub backing: [f32; 4],
}

/// What the overlay puts inside one sample window, in device pixels. Either part is left out when the window is too
/// small for it to read: the number is kept before the swatch.
#[derive(Clone, Debug, PartialEq)]
pub struct CellDrawn {
    /// The patch, 0 to 23.
    pub index: usize,
    /// The split swatch (left, top, width, height): the reference colour over the measured one.
    pub swatch: Option<[f32; 4]>,
    pub reference: V3,
    pub measured: Option<V3>,
    pub number: Option<NumberDrawn>,
    /// A bar along the bottom of a flagged patch's cell (left, top, width, height).
    pub flag_bar: Option<[f32; 4]>,
    pub flagged: bool,
}

/// The size of a sample window on screen: its mean width and height (an edge of the four, either way).
fn window_size(corners: &[[f32; 2]; 4]) -> [f32; 2] {
    let length = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    [
        (length(corners[0], corners[1]) + length(corners[3], corners[2])) / 2.0,
        (length(corners[0], corners[3]) + length(corners[1], corners[2])) / 2.0,
    ]
}

/// The swatch and delta E number of each of the chart's windows that is on the Panel, at `scale` device pixels per
/// logical pixel. `shown` is the 24 patches in chart order.
pub fn cells(
    chart: &ChartDrawn,
    shown: &[PatchShown],
    mapping: &Mapping,
    scale: f32,
) -> Vec<CellDrawn> {
    let pad = style::SPACE_CHART_CELL_PAD * scale;
    let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
    let text_width = style::SPACE_CHART_TEXT_MIN_WIDTH * scale;
    let swatch_least = style::SPACE_CHART_SWATCH_MIN * scale;
    let two_width = style::SPACE_CHART_TWO_NUMBERS_MIN_WIDTH * scale;
    let bar = (style::SPACE_CHART_FLAG_BAR * scale).round().max(1.0);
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
        let (inner_w, inner_h) = (w - 2.0 * pad, h - 2.0 * pad);
        let left = (centre[0] - inner_w / 2.0).round();
        let top = (centre[1] - inner_h / 2.0).round();
        let (inner_w, inner_h) = (inner_w.round(), inner_h.round());
        let text = patch
            .text()
            .filter(|_| inner_w >= text_width && inner_h >= line);
        let mut swatch = None;
        let mut number = None;
        let mut flag_at = top + inner_h;
        if let Some(text) = text {
            let room = inner_h - line - pad;
            let band = if room >= swatch_least && inner_w >= swatch_least {
                swatch = Some([left, top, inner_w, room.floor()]);
                [left, top + inner_h - line, inner_w, line]
            } else {
                [left, (top + (inner_h - line) / 2.0).round(), inner_w, line]
            };
            flag_at = band[1] + band[3];
            let colour = patch.colour_text().filter(|_| inner_w >= two_width);
            number = Some(NumberDrawn {
                text,
                colour,
                backing: band,
            });
        } else if inner_w >= swatch_least && inner_h >= swatch_least {
            swatch = Some([left, top, inner_w, inner_h]);
        }
        if swatch.is_none() && number.is_none() {
            continue;
        }
        out.push(CellDrawn {
            index,
            swatch,
            reference: patch.reference,
            measured: patch.measured,
            number,
            flag_bar: patch.flagged.then_some([left, flag_at - bar, inner_w, bar]),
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
            out.push((rect(bar), style::rgba(style::STATUS_WARNING)));
        }
    }
    out
}

/// The numbers of `cells` as scale texts, in the warning colour for a flagged patch. A grey's two numbers share its
/// band: the stops, larger, in the left three fifths and the colour delta E, smaller, in the rest.
pub fn cell_texts(cells: &[CellDrawn]) -> Vec<ScaleText> {
    let mut out = Vec::new();
    for cell in cells {
        let Some(number) = cell.number.as_ref() else {
            continue;
        };
        let [left, top, width, height] = number.backing;
        let colour = Some(if cell.flagged {
            style::STATUS_WARNING_TEXT
        } else {
            style::TEXT_HIGH
        });
        let text = |text: &str, left: f32, width: f32, small: bool| ScaleText {
            text: text.to_string(),
            left,
            top: top + height / 2.0,
            width,
            right_aligned: false,
            centred: true,
            colour,
            small,
        };
        match &number.colour {
            Some(second) => {
                let main = (width * 0.6).round();
                out.push(text(&number.text, left, main, false));
                out.push(text(second, left + main, width - main, true));
            }
            None => out.push(text(&number.text, left, width, false)),
        }
    }
    out
}

/// The prompt's band across the top of a Panel of content `area` (left, top, width, height, device pixels).
pub fn prompt_band(area: [f32; 4], scale: f32) -> [f32; 4] {
    let line = style::TYPE_SCALE * scale * style::TYPE_SCALE_LINE;
    let pad = style::SPACE_CHART_PROMPT_PAD * scale;
    [area[0], area[1], area[2], (line + 2.0 * pad).round()]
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

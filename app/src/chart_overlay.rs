//! The chart overlay on the Channel Viewer (#328, spec #322): drawing a chart with a diagonal drag, the quad with
//! its eight handles and 24 sample boxes, and dragging the handles. Like Resolve's colour chart tool.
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
use crate::style;
use crate::zoom::View;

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
    /// Handle `index` (see [`Quad::handles`]), held `offset` source pixels from the pointer's point.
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
                .map(|index| (index, q.handles()[index]))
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
    for (i, h) in quad.handles().iter().enumerate() {
        let s = mapping.to_screen(*h);
        let d = ((s[0] - at[0]).powi(2) + (s[1] - at[1]).powi(2)).sqrt();
        if d <= radius && best.is_none_or(|(_, b)| d < b) {
            best = Some((i, d));
        }
    }
    best.map(|(i, _)| i)
}

/// `quad` with handle `index` taken to `to` (source pixels): a corner goes there; a midpoint carries its whole
/// edge, both end corners moving by what the midpoint moves, so the opposite edge stays. Nothing leaves the picture
/// (`size`), and `None` for a move that would make the quad no chart (bow-tie, flat).
pub fn move_handle(quad: &Quad, index: usize, to: Point, size: [u32; 2]) -> Option<Quad> {
    let (w, h) = (size[0] as f64, size[1] as f64);
    let mut moved = *quad;
    if index < 4 {
        moved.corners[index] = [to[0].clamp(0.0, w), to[1].clamp(0.0, h)];
    } else {
        let edge = index - 4;
        let (a, b) = (edge, (edge + 1) % 4);
        let from = quad.midpoints()[edge];
        let (pa, pb) = (quad.corners[a], quad.corners[b]);
        // The most the edge can move before an end corner reaches the picture's edge.
        let delta = [
            (to[0] - from[0]).clamp(-pa[0].min(pb[0]), w - pa[0].max(pb[0])),
            (to[1] - from[1]).clamp(-pa[1].min(pb[1]), h - pa[1].max(pb[1])),
        ];
        for corner in [a, b] {
            moved.corners[corner] = [
                quad.corners[corner][0] + delta[0],
                quad.corners[corner][1] + delta[1],
            ];
        }
    }
    moved.homography()?;
    Some(moved)
}

/// What the overlay draws, in device pixels: where the eight handles are (four corners, then the four edge
/// midpoints) and the 24 sample boxes, each as its four corners.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartDrawn {
    pub quad: Quad,
    pub handles: [[f32; 2]; 8],
    pub boxes: Vec<[[f32; 2]; 4]>,
}

/// `quad` with sample boxes `share` of a patch, as the picture is placed by `mapping`.
pub fn drawn(quad: &Quad, share: f64, mapping: &Mapping) -> ChartDrawn {
    let handles = quad.handles().map(|h| mapping.to_screen(h));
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
    for (i, h) in chart.handles.iter().enumerate() {
        let side = weight(if i < 4 {
            style::SPACE_CHART_HANDLE
        } else {
            style::SPACE_CHART_HANDLE_MID
        });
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

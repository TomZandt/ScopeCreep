//! The chart quad and its patch sampling (ticket #327, spec #322: Vectorscope Chart mode).
//!
//! Think of a printed ColorChecker lying on a desk and photographed from any angle: four pins in the corners are
//! enough to know where every patch is, because a homography (the maths of perspective) stretches the flat chart
//! onto the pins. This module holds the pins ([`Quad`]), the stretch ([`Homography`]), the 24 sample windows and
//! the average of each, read from the converted Output picture (the Measured Space).
//!
//! Coordinates are source-picture pixels, top left first, y down, a pixel's centre at +0.5. The chart's unit
//! square has patch 1 at its top left and patch 24 at its bottom right; patches are numbered 1 to 24 left to
//! right, top to bottom (the glossary). The corners are the chart's outer corners; the patch centres sit at
//! (c + 0.5)/6 and (r + 0.5)/4 (ADR 0065), so no published patch size is needed.
//!
//! Clipped pixels (any channel at or below 0, at or above 1, or not finite) are left out of a window's average,
//! and a window with fewer than half its pixels usable reads nothing, so a blown patch is not a wrong colour.
//!
//! The position ([`ChartProbe`]) is display state of the running app: kept while the same Feed is graded, cleared
//! when the Feed's source changes ([`SourceKey`]), never written to the saved settings.
use std::sync::{Arc, Mutex};

/// Patches across and down a ColorChecker Classic.
pub const COLUMNS: usize = 6;
pub const ROWS: usize = 4;
pub const PATCHES: usize = COLUMNS * ROWS;

/// The share of each patch's width and height that is averaged unless chosen otherwise.
pub const DEFAULT_WINDOW: f64 = 0.6;
/// The smallest and largest share a user can choose.
pub const WINDOW_RANGE: (f64, f64) = (0.2, 1.0);

/// A point in the source picture, or in the chart's unit square.
pub type Point = [f64; 2];

/// The projective map between the chart's unit square and the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Homography {
    m: [f64; 9],
}

impl Homography {
    /// The map that takes the unit square's corners (0,0) (1,0) (1,1) (0,1) to `corners`. `None` for a
    /// degenerate quad (three corners in a line, or two together).
    pub fn unit_to(corners: [Point; 4]) -> Option<Homography> {
        if !is_convex(&corners) {
            return None;
        }
        let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = corners;
        let (dx1, dx2, dx3) = (x1 - x2, x3 - x2, x0 - x1 + x2 - x3);
        let (dy1, dy2, dy3) = (y1 - y2, y3 - y2, y0 - y1 + y2 - y3);
        let (g, h) = if dx3 == 0.0 && dy3 == 0.0 {
            (0.0, 0.0)
        } else {
            let den = dx1 * dy2 - dx2 * dy1;
            if den == 0.0 {
                return None;
            }
            ((dx3 * dy2 - dx2 * dy3) / den, (dx1 * dy3 - dx3 * dy1) / den)
        };
        Some(Homography {
            m: [
                x1 - x0 + g * x1,
                x3 - x0 + h * x3,
                x0,
                y1 - y0 + g * y1,
                y3 - y0 + h * y3,
                y0,
                g,
                h,
                1.0,
            ],
        })
    }

    /// Where the chart point `uv` is in the picture.
    pub fn map(&self, uv: Point) -> Point {
        apply(&self.m, uv).unwrap_or([f64::NAN; 2])
    }

    /// The picture-to-chart map as a row-major 3x3, scaled so its largest entry is 1 (for a shader, which works in
    /// 32-bit floats): applied to a picture point as a homogeneous point it is [`Homography::unmap`].
    pub fn inverse_matrix(&self) -> [f64; 9] {
        let m = &self.m;
        let a = [
            m[4] * m[8] - m[5] * m[7],
            m[2] * m[7] - m[1] * m[8],
            m[1] * m[5] - m[2] * m[4],
            m[5] * m[6] - m[3] * m[8],
            m[0] * m[8] - m[2] * m[6],
            m[2] * m[3] - m[0] * m[5],
            m[3] * m[7] - m[4] * m[6],
            m[1] * m[6] - m[0] * m[7],
            m[0] * m[4] - m[1] * m[3],
        ];
        let big = a.iter().fold(0.0f64, |b, v| b.max(v.abs())).max(1e-300);
        a.map(|v| v / big)
    }

    /// Where the picture point `p` is on the chart (unit square coordinates; outside 0..1 is off the chart).
    pub fn unmap(&self, p: Point) -> Option<Point> {
        let m = &self.m;
        // The inverse of a 3x3 is its adjugate over its determinant; the scale cancels in the divide.
        let adjugate = [
            m[4] * m[8] - m[5] * m[7],
            m[2] * m[7] - m[1] * m[8],
            m[1] * m[5] - m[2] * m[4],
            m[5] * m[6] - m[3] * m[8],
            m[0] * m[8] - m[2] * m[6],
            m[2] * m[3] - m[0] * m[5],
            m[3] * m[7] - m[4] * m[6],
            m[1] * m[6] - m[0] * m[7],
            m[0] * m[4] - m[1] * m[3],
        ];
        apply(&adjugate, p)
    }
}

/// The four corners of a chart in the source picture: patch 1's outer corner first, then clockwise (top left, top
/// right, bottom right, bottom left of a chart held upright).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Point; 4],
}

impl Quad {
    /// The straight quad of a diagonal drag from one corner to the opposite, either way round.
    pub fn from_diagonal(a: Point, b: Point) -> Quad {
        let (left, right) = (a[0].min(b[0]), a[0].max(b[0]));
        let (top, bottom) = (a[1].min(b[1]), a[1].max(b[1]));
        Quad {
            corners: [[left, top], [right, top], [right, bottom], [left, bottom]],
        }
    }

    pub fn homography(&self) -> Option<Homography> {
        Homography::unit_to(self.corners)
    }

    /// The four edge midpoints (top, right, bottom, left), where the edges' middles of the chart land.
    pub fn midpoints(&self) -> [Point; 4] {
        let Some(h) = self.homography() else {
            // No chart to be perspective about: the plain middles of the edges.
            let c = self.corners;
            return std::array::from_fn(|i| {
                let (a, b) = (c[i], c[(i + 1) % 4]);
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
            });
        };
        [[0.5, 0.0], [1.0, 0.5], [0.5, 1.0], [0.0, 0.5]].map(|uv| h.map(uv))
    }

    /// The eight handles: four corners then four midpoints.
    pub fn handles(&self) -> [Point; 8] {
        let m = self.midpoints();
        let c = self.corners;
        [c[0], c[1], c[2], c[3], m[0], m[1], m[2], m[3]]
    }
}

/// The unit-square rectangle (left, top, right, bottom) of the sample window of patch `index` (0 to 23), `share`
/// of the patch's width and height, centred in the patch.
pub fn window_rect(index: usize, share: f64) -> [f64; 4] {
    let (column, row) = ((index % COLUMNS) as f64, (index / COLUMNS) as f64);
    let (cell_w, cell_h) = (1.0 / COLUMNS as f64, 1.0 / ROWS as f64);
    let margin = (1.0 - share) / 2.0;
    [
        (column + margin) * cell_w,
        (row + margin) * cell_h,
        (column + 1.0 - margin) * cell_w,
        (row + 1.0 - margin) * cell_h,
    ]
}

/// The sample window of patch `index` as four picture points (its rectangle through the homography).
pub fn window_corners(quad: &Quad, index: usize, share: f64) -> Option<[Point; 4]> {
    let h = quad.homography()?;
    let [l, t, r, b] = window_rect(index, share);
    Some([[l, t], [r, t], [r, b], [l, b]].map(|uv| h.map(uv)))
}

/// `m` (row-major 3x3) applied to `p` as a homogeneous point; `None` at infinity.
fn apply(m: &[f64; 9], p: Point) -> Option<Point> {
    let w = m[6] * p[0] + m[7] * p[1] + m[8];
    if w.abs() < 1e-12 {
        return None;
    }
    Some([
        (m[0] * p[0] + m[1] * p[1] + m[2]) / w,
        (m[3] * p[0] + m[4] * p[1] + m[5]) / w,
    ])
}

/// Whether the four corners, in order, make a convex quad that is not flat: every turn the same way. A chart
/// seen from any angle is convex; a bow-tie or three corners in a line is not a chart.
fn is_convex(c: &[Point; 4]) -> bool {
    let turns: Vec<f64> = (0..4)
        .map(|i| {
            let (a, b, d) = (c[i], c[(i + 1) % 4], c[(i + 2) % 4]);
            (b[0] - a[0]) * (d[1] - b[1]) - (b[1] - a[1]) * (d[0] - b[0])
        })
        .collect();
    turns.iter().all(|t| *t > 1e-9) || turns.iter().all(|t| *t < -1e-9)
}

/// What one window reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PatchReading {
    /// The average of the usable pixels, in the picture's own (Measured Space) values.
    pub rgb: [f64; 3],
    /// How many pixels were averaged and how many the window covers.
    pub used: u32,
    pub covered: u32,
}

/// Reads the 24 windows of `quad` from RGBA float `pixels`: a picture region of `size` whose top left is source
/// pixel `origin`, `row_floats` floats a row, top row first. A window that reaches outside the region reads
/// nothing.
pub fn read_chart(
    pixels: &[f32],
    row_floats: usize,
    size: [u32; 2],
    origin: [u32; 2],
    quad: &Quad,
    share: f64,
) -> [Option<PatchReading>; PATCHES] {
    let Some(h) = quad.homography() else {
        return [None; PATCHES];
    };
    let region = [
        origin[0] as f64,
        origin[1] as f64,
        (origin[0] + size[0]) as f64,
        (origin[1] + size[1]) as f64,
    ];
    std::array::from_fn(|index| {
        let corners = window_corners(quad, index, share)?;
        let [left, top, right, bottom] = bounds(&corners);
        if left < region[0] || top < region[1] || right > region[2] || bottom > region[3] {
            return None;
        }
        let rect = window_rect(index, share);
        let (mut sum, mut used, mut covered) = ([0.0f64; 3], 0u32, 0u32);
        for y in top.floor() as u32..bottom.ceil() as u32 {
            for x in left.floor() as u32..right.ceil() as u32 {
                let Some([u, v]) = h.unmap([x as f64 + 0.5, y as f64 + 0.5]) else {
                    continue;
                };
                if u < rect[0] || u > rect[2] || v < rect[1] || v > rect[3] {
                    continue;
                }
                covered += 1;
                let at = (y - origin[1]) as usize * row_floats + (x - origin[0]) as usize * 4;
                let p = &pixels[at..at + 3];
                if p.iter().any(|c| !c.is_finite() || *c <= 0.0 || *c >= 1.0) {
                    continue;
                }
                for c in 0..3 {
                    sum[c] += p[c] as f64;
                }
                used += 1;
            }
        }
        // Mostly clipped (or empty) says nothing about the patch's colour.
        if used == 0 || used * 2 < covered {
            return None;
        }
        Some(PatchReading {
            rgb: sum.map(|s| s / used as f64),
            used,
            covered,
        })
    })
}

/// The part of a `size` picture the 24 windows lie in, as left, top, width, height in source pixels: all that has
/// to be copied off the GPU to read them. `None` when no window touches the picture.
pub fn sample_region(quad: &Quad, share: f64, size: [u32; 2]) -> Option<[u32; 4]> {
    let corners: Vec<Point> = (0..PATCHES)
        .map(|i| window_corners(quad, i, share))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let [l, t, r, b] = bounds(&corners);
    let clamp = |v: f64, extent: u32| v.clamp(0.0, extent as f64);
    let (l, t) = (
        clamp(l.floor(), size[0]) as u32,
        clamp(t.floor(), size[1]) as u32,
    );
    let (r, b) = (
        clamp(r.ceil(), size[0]) as u32,
        clamp(b.ceil(), size[1]) as u32,
    );
    (r > l && b > t).then_some([l, t, r - l, b - t])
}

/// What identifies the Feed's source: the position of a chart means nothing on another clip or timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceKey {
    pub sender_instance: u32,
    pub size: [u32; 2],
    pub timeline: Option<String>,
}

impl SourceKey {
    /// The source the Feed's status describes; `None` with no picture yet.
    pub fn of(status: &crate::monitor::Status) -> Option<SourceKey> {
        let picture = status.picture.as_ref()?;
        Some(SourceKey {
            sender_instance: picture.sender_instance,
            size: [picture.width, picture.height],
            timeline: status.timeline_name(),
        })
    }
}

/// The chart's position and the 24 readings, shared between the window and the Feed thread. Cheap to clone: the
/// Feed thread records, the window thread places and looks. Display state of the running app, never saved.
#[derive(Clone)]
pub struct ChartProbe {
    device: wgpu::Device,
    shared: Arc<Mutex<Shared>>,
}

#[derive(Default)]
struct Shared {
    quad: Option<Quad>,
    share: Option<f64>,
    source: Option<SourceKey>,
    readings: Option<[Option<PatchReading>; PATCHES]>,
    /// Bumped whenever the chart or the window changes, so a copy still in flight for the old one is dropped.
    generation: u64,
}

impl ChartProbe {
    pub fn new(device: &wgpu::Device) -> ChartProbe {
        ChartProbe {
            device: device.clone(),
            shared: Arc::new(Mutex::new(Shared::default())),
        }
    }

    pub fn quad(&self) -> Option<Quad> {
        self.shared.lock().unwrap().quad
    }

    /// Goes up whenever the chart or the window changes: a reader that measures the picture by the chart (the
    /// Vectorscope) measures again when it moves.
    pub fn generation(&self) -> u64 {
        self.shared.lock().unwrap().generation
    }

    /// Place (or with `None` remove) the chart. The readings follow the next record.
    pub fn set_quad(&self, quad: Option<Quad>) {
        let mut s = self.shared.lock().unwrap();
        s.quad = quad;
        s.readings = None;
        s.generation += 1;
    }

    /// The share of each patch's width and height that is averaged.
    pub fn window_share(&self) -> f64 {
        self.shared.lock().unwrap().share.unwrap_or(DEFAULT_WINDOW)
    }

    pub fn set_window_share(&self, share: f64) {
        let mut s = self.shared.lock().unwrap();
        s.share = Some(share.clamp(WINDOW_RANGE.0, WINDOW_RANGE.1));
        s.readings = None;
        s.generation += 1;
    }

    /// The Feed's source is `source`: the chart stays while it is the same, and is cleared when it is another.
    pub fn follow(&self, source: &SourceKey) {
        let mut s = self.shared.lock().unwrap();
        if s.source.as_ref() == Some(source) {
            return;
        }
        // The first source seen is not a change: a chart placed before the first frame stays.
        let changed = s.source.is_some();
        s.source = Some(source.clone());
        if changed {
            s.quad = None;
            s.readings = None;
            s.generation += 1;
        }
    }

    /// The latest 24 readings: `None` before the first, with no chart, or after the chart was changed and before
    /// the next picture was read. A patch that read nothing (mostly clipped, off the picture) is `None` within.
    pub fn readings(&self) -> Option<[Option<PatchReading>; PATCHES]> {
        self.shared.lock().unwrap().readings
    }

    /// Record into `encoder`, after the frame is on the GPU, a copy of the chart's region out of `frame` (the
    /// converted Output picture); the readings follow when the GPU has finished it (no waiting here).
    pub fn record(&self, encoder: &mut wgpu::CommandEncoder, frame: &crate::gpu_frame::GpuFrame) {
        self.record_texture(
            encoder,
            &frame.texture,
            [frame.width, frame.height],
            frame.bottom_up,
        );
    }

    /// As [`record`](Self::record) for a picture already on the GPU, as when the chart moves with no new frame.
    pub fn record_texture(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        size: [u32; 2],
        bottom_up: bool,
    ) {
        let (quad, share, generation) = {
            let s = self.shared.lock().unwrap();
            let Some(quad) = s.quad else { return };
            (quad, s.share.unwrap_or(DEFAULT_WINDOW), s.generation)
        };
        let Some([x, y, w, h]) = sample_region(&quad, share, size) else {
            self.shared.lock().unwrap().readings = Some([None; PATCHES]);
            return;
        };
        // The texture's first row is the picture's bottom when the Sender wrote it so.
        let row = if bottom_up { size[1] - y - h } else { y };
        let row_bytes = (w * 16).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("chart windows"),
            size: (row_bytes * h) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y: row, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row_bytes),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        let (shared, mapped) = (self.shared.clone(), buffer.clone());
        encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
            if result.is_err() {
                return;
            }
            let readings = {
                let range = mapped.get_mapped_range(..).expect("mapped");
                let floats: &[f32] = bytemuck::cast_slice(&range);
                let row_floats = row_bytes as usize / 4;
                if bottom_up {
                    // Read top row first.
                    let flipped: Vec<f32> = (0..h as usize)
                        .rev()
                        .flat_map(|r| floats[r * row_floats..(r + 1) * row_floats].iter().copied())
                        .collect();
                    read_chart(&flipped, row_floats, [w, h], [x, y], &quad, share)
                } else {
                    read_chart(floats, row_floats, [w, h], [x, y], &quad, share)
                }
            };
            mapped.unmap();
            let mut s = shared.lock().unwrap();
            if s.generation == generation {
                s.readings = Some(readings);
            }
        });
    }
}

/// The box (left, top, right, bottom) around `points`.
fn bounds(points: &[Point]) -> [f64; 4] {
    points
        .iter()
        .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Point, b: Point) -> bool {
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9
    }

    #[test]
    fn a_diagonal_drag_either_way_round_makes_the_same_straight_quad() {
        let q = Quad::from_diagonal([100.0, 50.0], [400.0, 250.0]);
        assert_eq!(
            q.corners,
            [[100.0, 50.0], [400.0, 50.0], [400.0, 250.0], [100.0, 250.0]]
        );
        assert_eq!(Quad::from_diagonal([400.0, 250.0], [100.0, 50.0]), q);
        assert_eq!(Quad::from_diagonal([400.0, 50.0], [100.0, 250.0]), q);
    }

    #[test]
    fn the_homography_puts_the_unit_corners_on_the_quad_and_the_centre_in_the_middle_of_a_straight_one()
     {
        let q = Quad::from_diagonal([100.0, 50.0], [400.0, 250.0]);
        let h = q.homography().unwrap();
        for (uv, corner) in [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]
            .into_iter()
            .zip(q.corners)
        {
            assert!(near(h.map(uv), corner));
        }
        assert!(near(h.map([0.5, 0.5]), [250.0, 150.0]));
        assert!(near(h.unmap([250.0, 150.0]).unwrap(), [0.5, 0.5]));
    }

    #[test]
    fn a_skewed_chart_is_mapped_by_perspective_not_by_blending() {
        // A trapezoid: the top edge is half the width of the bottom, as a chart tilted away from the camera.
        let q = Quad {
            corners: [[150.0, 0.0], [250.0, 0.0], [300.0, 100.0], [100.0, 100.0]],
        };
        let h = q.homography().unwrap();
        assert!(near(h.map([0.5, 0.0]), [200.0, 0.0]));
        assert!(near(h.map([0.5, 1.0]), [200.0, 100.0]));
        // The chart's centre is where the quad's diagonals cross: (150,0)-(300,100) and (250,0)-(100,100) meet at
        // x = 200, y = 100/3. A bilinear blend would put it at y = 50.
        let centre = h.map([0.5, 0.5]);
        assert!(near(centre, [200.0, 100.0 / 3.0]));
        assert!(near(h.unmap(centre).unwrap(), [0.5, 0.5]));
    }

    #[test]
    fn a_quad_with_three_corners_in_a_line_has_no_homography() {
        let q = Quad {
            corners: [[0.0, 0.0], [50.0, 0.0], [100.0, 0.0], [0.0, 100.0]],
        };
        assert!(q.homography().is_none());
    }

    #[test]
    fn the_edge_midpoints_are_the_middles_of_the_chart_edges() {
        let q = Quad::from_diagonal([0.0, 0.0], [600.0, 400.0]);
        let m = q.midpoints();
        assert!(near(m[0], [300.0, 0.0]) && near(m[1], [600.0, 200.0]));
        assert!(near(m[2], [300.0, 400.0]) && near(m[3], [0.0, 200.0]));
        let handles = q.handles();
        assert_eq!(&handles[..4], &q.corners);
        assert_eq!(&handles[4..], &m);
    }

    #[test]
    fn the_windows_are_the_middle_share_of_each_patch() {
        // Patch 1 is column 0 row 0: its cell is x 0..1/6, y 0..1/4, so 60 % leaves 20 % each side.
        let [l, t, r, b] = window_rect(0, 0.6);
        assert!((l - 0.2 / 6.0).abs() < 1e-12 && (r - 0.8 / 6.0).abs() < 1e-12);
        assert!((t - 0.2 / 4.0).abs() < 1e-12 && (b - 0.8 / 4.0).abs() < 1e-12);
        // Patch 24 is column 5 row 3.
        let [l, t, r, b] = window_rect(23, 1.0);
        assert!((l - 5.0 / 6.0).abs() < 1e-12 && (r - 1.0).abs() < 1e-12);
        assert!((t - 0.75).abs() < 1e-12 && (b - 1.0).abs() < 1e-12);
    }

    #[test]
    fn a_straight_charts_windows_sit_where_the_grid_puts_them() {
        // 600 x 400 chart at the origin: each patch cell is 100 x 100, the 60 % window 60 x 60.
        let q = Quad::from_diagonal([0.0, 0.0], [600.0, 400.0]);
        let w = window_corners(&q, 7, 0.6).unwrap(); // patch 8: column 1, row 1
        assert!(near(w[0], [120.0, 120.0]) && near(w[2], [180.0, 180.0]));
        assert!(near(w[1], [180.0, 120.0]) && near(w[3], [120.0, 180.0]));
    }

    /// A picture of `width` x `height` with the chart of `quad` painted in: every patch a flat colour of its own,
    /// found by sending each pixel's centre back onto the chart (independent of the sampling code).
    fn paint(width: u32, height: u32, quad: &Quad) -> Vec<f32> {
        let h = quad.homography().unwrap();
        let mut px = vec![0.02f32; (width * height * 4) as usize];
        for y in 0..height {
            for x in 0..width {
                let Some([u, v]) = h.unmap([x as f64 + 0.5, y as f64 + 0.5]) else {
                    continue;
                };
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let index = (v * 4.0) as usize * 6 + (u * 6.0) as usize;
                let at = ((y * width + x) * 4) as usize;
                let [r, g, b] = patch_colour(index);
                px[at..at + 4].copy_from_slice(&[r, g, b, 1.0]);
            }
        }
        px
    }

    fn patch_colour(index: usize) -> [f32; 3] {
        let i = index as f32;
        [0.1 + 0.03 * i, 0.9 - 0.03 * i, 0.3 + 0.01 * i]
    }

    fn assert_every_patch_reads_its_colour(read: &[Option<PatchReading>; PATCHES], what: &str) {
        for (index, reading) in read.iter().enumerate() {
            let r = reading.unwrap_or_else(|| panic!("{what}: patch {} read nothing", index + 1));
            for c in 0..3 {
                assert!(
                    (r.rgb[c] - patch_colour(index)[c] as f64).abs() < 1e-6,
                    "{what}: patch {} channel {c}: {:?}",
                    index + 1,
                    r.rgb
                );
            }
        }
    }

    #[test]
    fn a_straight_chart_gives_24_windows_and_their_averages() {
        let q = Quad::from_diagonal([60.0, 40.0], [660.0, 440.0]);
        let px = paint(720, 480, &q);
        let read = read_chart(&px, 720 * 4, [720, 480], [0, 0], &q, DEFAULT_WINDOW);
        assert_every_patch_reads_its_colour(&read, "straight");
        // 100 x 100 pixel patches, 60 % window: 60 x 60 pixels, none left out.
        assert!(read.iter().all(|r| {
            let r = r.unwrap();
            r.covered == 3600 && r.used == 3600
        }));
    }

    #[test]
    fn a_rotated_chart_gives_the_same_averages() {
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let turn = |p: Point| {
            [
                360.0 + (p[0] - 300.0) * c - (p[1] - 200.0) * s,
                300.0 + (p[0] - 300.0) * s + (p[1] - 200.0) * c,
            ]
        };
        let q = Quad {
            corners: [[0.0, 0.0], [600.0, 0.0], [600.0, 400.0], [0.0, 400.0]].map(turn),
        };
        let px = paint(720, 600, &q);
        let read = read_chart(&px, 720 * 4, [720, 600], [0, 0], &q, DEFAULT_WINDOW);
        assert_every_patch_reads_its_colour(&read, "rotated");
    }

    #[test]
    fn a_skewed_chart_gives_the_same_averages() {
        let q = Quad {
            corners: [[200.0, 40.0], [520.0, 70.0], [640.0, 440.0], [60.0, 400.0]],
        };
        let px = paint(720, 480, &q);
        let read = read_chart(&px, 720 * 4, [720, 480], [0, 0], &q, DEFAULT_WINDOW);
        assert_every_patch_reads_its_colour(&read, "skewed");
    }

    #[test]
    fn a_region_copied_from_the_picture_reads_the_same_as_the_whole_picture() {
        let q = Quad::from_diagonal([60.0, 40.0], [660.0, 440.0]);
        let px = paint(720, 480, &q);
        // The region from (50, 30), 620 x 430, copied row by row as the GPU copy does (with padded rows).
        let (w, h, row) = (620usize, 430usize, 640usize * 4);
        let mut region = vec![9.0f32; row * h];
        for y in 0..h {
            let src = ((30 + y) * 720 + 50) * 4;
            region[y * row..y * row + w * 4].copy_from_slice(&px[src..src + w * 4]);
        }
        let read = read_chart(
            &region,
            row,
            [w as u32, h as u32],
            [50, 30],
            &q,
            DEFAULT_WINDOW,
        );
        assert_every_patch_reads_its_colour(&read, "region");
    }

    fn fill(px: &mut [f32], width: usize, cell: [usize; 4], value: f32) {
        for y in cell[1]..cell[3] {
            for x in cell[0]..cell[2] {
                let at = (y * width + x) * 4;
                px[at..at + 3].copy_from_slice(&[value; 3]);
            }
        }
    }

    #[test]
    fn the_window_share_changes_the_area_averaged() {
        let q = Quad::from_diagonal([60.0, 40.0], [660.0, 440.0]);
        let mut px = paint(720, 480, &q);
        // Patch 1's cell is x 60..160, y 40..140. Paint its whole cell grey 0.8, then its middle 60 % (x 80..140,
        // y 60..120) back to the patch's own colour.
        fill(&mut px, 720, [60, 40, 160, 140], 0.8);
        let own = patch_colour(0)[0];
        for y in 60..120usize {
            for x in 80..140usize {
                let at = (y * 720 + x) * 4;
                px[at..at + 3].copy_from_slice(&patch_colour(0));
            }
        }
        let at = |share: f64| read_chart(&px, 720 * 4, [720, 480], [0, 0], &q, share)[0].unwrap();
        assert_eq!(at(0.6).covered, 3600);
        assert!((at(0.6).rgb[0] - own as f64).abs() < 1e-6);
        // The whole patch: 10000 pixels, 3600 of its own colour and 6400 grey.
        let whole = at(1.0);
        assert_eq!(whole.covered, 10000);
        let expected = (3600.0 * own as f64 + 6400.0 * 0.8) / 10000.0;
        assert!((whole.rgb[0] - expected).abs() < 1e-6, "{:?}", whole.rgb);
        // A smaller window covers fewer pixels: 30 % of 100 is 30 x 30.
        assert_eq!(at(0.3).covered, 900);
    }

    #[test]
    fn clipped_and_non_finite_pixels_are_left_out_and_a_mostly_clipped_patch_reads_nothing() {
        let q = Quad::from_diagonal([0.0, 0.0], [600.0, 400.0]);
        let mut px = paint(600, 400, &q);
        // Patch 1's 60 x 60 window is x 20..80, y 20..80: blow its left 15 columns to 1.0; the other 45 are
        // averaged on their own.
        fill(&mut px, 600, [20, 20, 35, 80], 1.0);
        // Patch 2 (window x 120..180, y 20..80): 15 crushed columns, a NaN and an infinity.
        fill(&mut px, 600, [120, 20, 135, 80], 0.0);
        let nan = (30 * 600 + 150) * 4;
        px[nan] = f32::NAN;
        px[nan + 4 + 1] = f32::INFINITY;
        // Patch 3 (window x 220..280, y 20..80): more than half blown.
        fill(&mut px, 600, [220, 20, 280, 55], 1.0);
        // Patch 4: all blown.
        fill(&mut px, 600, [300, 0, 400, 100], 1.0);
        let read = read_chart(&px, 600 * 4, [600, 400], [0, 0], &q, 0.6);
        let p1 = read[0].unwrap();
        assert_eq!((p1.used, p1.covered), (45 * 60, 3600));
        assert!((p1.rgb[0] - patch_colour(0)[0] as f64).abs() < 1e-6);
        let p2 = read[1].unwrap();
        assert_eq!(p2.used, 45 * 60 - 2);
        assert!(p2.rgb.iter().all(|v| v.is_finite()));
        assert!((p2.rgb[1] - patch_colour(1)[1] as f64).abs() < 1e-6);
        assert!(read[2].is_none(), "mostly clipped reads nothing");
        assert!(read[3].is_none(), "wholly clipped reads nothing");
        assert!(read[4].is_some(), "the next patch is unaffected");
    }

    #[test]
    fn the_region_to_copy_is_the_box_round_the_windows_kept_inside_the_picture() {
        let q = Quad::from_diagonal([60.0, 40.0], [660.0, 440.0]);
        // The 60 % windows of a 600 x 400 chart reach 20 % in from every edge.
        assert_eq!(sample_region(&q, 0.6, [720, 480]), Some([80, 60, 560, 360]));
        assert_eq!(sample_region(&q, 1.0, [720, 480]), Some([60, 40, 600, 400]));
        // Partly off the picture: clamped; wholly off: nothing.
        assert_eq!(sample_region(&q, 1.0, [300, 200]), Some([60, 40, 240, 160]));
        assert_eq!(sample_region(&q, 1.0, [50, 30]), None);
    }

    #[test]
    fn a_window_outside_the_picture_reads_nothing() {
        let q = Quad::from_diagonal([-100.0, 0.0], [500.0, 400.0]);
        let px = vec![0.5f32; 600 * 400 * 4];
        let read = read_chart(&px, 600 * 4, [600, 400], [0, 0], &q, 0.6);
        assert!(
            read[0].is_none() && read[6].is_none(),
            "left column is off the picture"
        );
        assert!(read[1].is_some(), "windows inside still read");
    }
}

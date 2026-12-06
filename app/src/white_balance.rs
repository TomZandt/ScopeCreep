//! The colour picker behind the Vectorscope - White Balance Panel (#335, ADR 0066; the earlier readout of #315 and
//! why it was removed are in that ADR).
//!
//! Think of a pair of binoculars on a tripod and a notebook: the Channel Viewer holds the picker, a small box on the
//! picture that the colourist drags onto something that should be neutral (an 18 % grey card, a white wall), and
//! reads the box's pixels off the converted Output picture. The Panel is the notebook: it plots those pixels, one
//! dot each, on a Vectorscope plane. Nothing else is measured: no average, no bars, no number.
//!
//! This file holds the pure parts (the box, the cloud of its pixels, the greys of a placed chart as six clouds), the
//! small GPU read of a region of the picture, and the [`PickerHub`] that links Panels to Channel Viewers.
use crate::chart_quad::{PATCHES, Point, Quad, window_corners, window_rect};
use crate::chart_reference::FIRST_GREY;
use crate::display::PanelId;
use crate::settings::SettingDef;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The picker box size's setting key, a popover row of the Vectorscope - White Balance Panel.
pub const SIZE_KEY: &str = "wb-size";

/// The box size row (#345): a slider in source pixels, 32 by default. The earlier Small, Medium and Large read as
/// 16, 32 and 64.
pub const SIZE_DEF: SettingDef = SettingDef {
    key: SIZE_KEY,
    label: "Picker size",
    amount: Some(crate::white_balance_scale::BOX_AMOUNT),
    choices: &[],
};

/// How many source pixels the box covers: its side, even, from 8 to 128 (32 by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoxSize(u32);

impl Default for BoxSize {
    fn default() -> BoxSize {
        BoxSize::from_setting(None)
    }
}

impl BoxSize {
    /// A box `side` source pixels across (made even, and kept to the slider's range).
    pub fn new(side: u32) -> BoxSize {
        let amount = crate::white_balance_scale::BOX_AMOUNT;
        let side = (side / 2 * 2).clamp(amount.min as u32, amount.max as u32);
        BoxSize(side)
    }

    /// The size a stored setting names: a slider value, or (an earlier version) small, medium or large.
    pub fn from_setting(value: Option<&str>) -> BoxSize {
        BoxSize::new(crate::white_balance_scale::BOX_AMOUNT.read(value).round() as u32)
    }

    /// The box's side, in source pixels.
    pub fn side(self) -> u32 {
        self.0
    }

    /// Half the box's side, in source pixels.
    pub fn half(self) -> u32 {
        self.0 / 2
    }
}

/// The picture's centre as a share of its width and height: where the box starts on each launch.
pub const CENTRE: [f32; 2] = [0.5, 0.5];

/// The box on a `size` (width, height) picture with its middle at `centre` (a share of the picture, top left first),
/// as left, top, width, height in source pixels, top row first: wholly inside the picture, so a centre near an edge
/// gives the box that touches it.
pub fn region(size: [u32; 2], box_size: BoxSize, centre: [f32; 2]) -> [u32; 4] {
    let side = |n: u32| (2 * box_size.half()).min(n);
    let (w, h) = (side(size[0]), side(size[1]));
    let left = |at: f32, extent: u32, side: u32| {
        ((at * extent as f32 - side as f32 / 2.0).round().max(0.0) as u32).min(extent - side)
    };
    [
        left(centre[0], size[0], w),
        left(centre[1], size[1], h),
        w,
        h,
    ]
}

/// `centre` moved to where the box actually sits on a `size` picture (see [`region`]), so a drag past an edge has no
/// dead zone to come back across.
pub fn clamp_centre(size: [u32; 2], box_size: BoxSize, centre: [f32; 2]) -> [f32; 2] {
    let [x, y, w, h] = region(size, box_size, centre);
    [
        (x as f32 + w as f32 / 2.0) / size[0] as f32,
        (y as f32 + h as f32 / 2.0) / size[1] as f32,
    ]
}

/// Whether a pixel counts: a number, not at or below 0, not at or above 1 (a clipped pixel is not a colour: the
/// same rule the chart's windows use).
fn usable(p: &[f32]) -> bool {
    p.iter().all(|v| v.is_finite() && *v > 0.0 && *v < 1.0)
}

fn dot(weights: [f64; 3], p: &[f32]) -> [f32; 2] {
    let [cb, cr] = crate::vectorscope::chroma(weights, [p[0] as f64, p[1] as f64, p[2] as f64]);
    [cb as f32, cr as f32]
}

/// What the picker's box read: its usable pixels as Cb and Cr, and their average colour (what the Range readout's
/// lightness is taken from).
#[derive(Clone, Debug, PartialEq)]
pub struct BoxReading {
    pub points: Vec<[f32; 2]>,
    pub mean: [f64; 3],
}

/// The usable pixels of a `width` x `height` patch of RGBA float `pixels` (`row_floats` a row, top row first) as
/// Cb and Cr by the Vectorscope's own [`chroma`](crate::vectorscope::chroma) for the Measured Space's luma
/// `weights`, in the picture's order. `None` when fewer than half the patch's pixels are usable: a box of mostly
/// crushed or blown pixels says nothing about the cast.
pub fn box_cloud(
    pixels: &[f32],
    row_floats: usize,
    width: u32,
    height: u32,
    weights: [f64; 3],
) -> Option<Vec<[f32; 2]>> {
    box_reading(pixels, row_floats, width, height, weights).map(|r| r.points)
}

/// [`box_cloud`] with the average colour of the usable pixels.
pub fn box_reading(
    pixels: &[f32],
    row_floats: usize,
    width: u32,
    height: u32,
    weights: [f64; 3],
) -> Option<BoxReading> {
    let mut points = Vec::with_capacity((width * height) as usize);
    let mut sum = [0.0f64; 3];
    for y in 0..height as usize {
        for x in 0..width as usize {
            let at = y * row_floats + x * 4;
            let p = &pixels[at..at + 3];
            if usable(p) {
                for c in 0..3 {
                    sum[c] += p[c] as f64;
                }
                points.push(dot(weights, p));
            }
        }
    }
    let used = points.len() as u32;
    (used > 0 && used * 2 >= width * height).then(|| BoxReading {
        mean: sum.map(|s| s / used as f64),
        points,
    })
}

/// One grey of a placed chart: its pixels as Cb and Cr, and the average colour of those pixels (what its colour
/// delta E is taken from).
#[derive(Clone, Debug, PartialEq)]
pub struct GreyCloud {
    /// The patch's number, 19 to 24.
    pub number: usize,
    pub points: Vec<[f32; 2]>,
    pub mean: [f64; 3],
}

/// The part of a `size` picture the six greys' sample windows lie in (left, top, width, height in source pixels):
/// all that has to be copied off the GPU for them. `None` when no window touches the picture.
pub fn grey_region(quad: &Quad, share: f64, size: [u32; 2]) -> Option<[u32; 4]> {
    let corners: Vec<Point> = (FIRST_GREY - 1..PATCHES)
        .map(|i| window_corners(quad, i, share))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect();
    let [l, t, r, b] = bounds(&corners);
    let clamp = |v: f64, extent: u32| v.clamp(0.0, extent as f64) as u32;
    let (l, t) = (clamp(l.floor(), size[0]), clamp(t.floor(), size[1]));
    let (r, b) = (clamp(r.ceil(), size[0]), clamp(b.ceil(), size[1]));
    (r > l && b > t).then_some([l, t, r - l, b - t])
}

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

/// The clouds of the six greys (patches 19 to 24, one entry each, in that order) of `quad`'s sample windows, `share`
/// of each patch, from RGBA float `pixels`: a region of the picture of `size` whose top left is source pixel `origin`,
/// `row_floats` floats a row, top row first. Each cloud has the pixels the chart's own reading uses (the same
/// windows, the same clipped-pixel rule, at least half usable), so the clouds and the chart's numbers agree. A
/// window that reaches outside the region has no cloud.
pub fn grey_clouds(
    pixels: &[f32],
    row_floats: usize,
    size: [u32; 2],
    origin: [u32; 2],
    quad: &Quad,
    share: f64,
    weights: [f64; 3],
) -> Vec<Option<GreyCloud>> {
    let Some(h) = quad.homography() else {
        return vec![None; PATCHES - FIRST_GREY + 1];
    };
    let region = [
        origin[0] as f64,
        origin[1] as f64,
        (origin[0] + size[0]) as f64,
        (origin[1] + size[1]) as f64,
    ];
    (FIRST_GREY - 1..PATCHES)
        .map(|index| {
            let corners = window_corners(quad, index, share)?;
            let [left, top, right, bottom] = bounds(&corners);
            if left < region[0] || top < region[1] || right > region[2] || bottom > region[3] {
                return None;
            }
            let rect = window_rect(index, share);
            let (mut points, mut sum, mut covered) = (Vec::new(), [0.0f64; 3], 0u32);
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
                    if !usable(p) {
                        continue;
                    }
                    for c in 0..3 {
                        sum[c] += p[c] as f64;
                    }
                    points.push(dot(weights, p));
                }
            }
            let used = points.len() as u32;
            (used > 0 && used * 2 >= covered).then(|| GreyCloud {
                number: index + 1,
                mean: sum.map(|s| s / used as f64),
                points,
            })
        })
        .collect()
}

/// Copy `region` (left, top, width, height in source pixels, top row first) out of a picture `texture` of `size` that
/// is already on the GPU, and when the GPU has finished it (no waiting here) hand the pixels, top row first, to
/// `reading`, then its answer to `deliver`. `bottom_up` is the Sender's flip: the texture's first row is the
/// picture's bottom.
#[allow(clippy::too_many_arguments)]
pub fn read_region<T: Send + 'static>(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    texture: &wgpu::Texture,
    size: [u32; 2],
    bottom_up: bool,
    region: [u32; 4],
    reading: impl FnOnce(&[f32], usize) -> T + Send + 'static,
    deliver: impl FnOnce(T) + Send + 'static,
) {
    let [x, y, w, h] = region;
    if w == 0 || h == 0 {
        return;
    }
    let row = if bottom_up { size[1] - y - h } else { y };
    let row_bytes = (w * 16).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("white balance region"),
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
    let mapped = buffer.clone();
    encoder.map_buffer_on_submit(&buffer, wgpu::MapMode::Read, .., move |result| {
        if result.is_err() {
            return;
        }
        let answer = {
            let range = mapped.get_mapped_range(..).expect("mapped");
            let floats: &[f32] = bytemuck::cast_slice(&range);
            let row_floats = row_bytes as usize / 4;
            if bottom_up {
                let flipped: Vec<f32> = (0..h as usize)
                    .rev()
                    .flat_map(|r| floats[r * row_floats..(r + 1) * row_floats].iter().copied())
                    .collect();
                reading(&flipped, row_floats)
            } else {
                reading(floats, row_floats)
            }
        };
        mapped.unmap();
        deliver(answer);
    });
}

/// What the Panel says to link to: the first Channel Viewer on the page, or one by its key (ADR 0039).
pub const FIRST: &str = "first";

/// The Channel Viewer keys a Panel can name in its popover (`Channel Viewer`, `Channel Viewer 2`, ...): a setting's
/// choices are fixed words, so the first eight are listed and the popover offers those that are on the page.
pub const SOURCE_KEYS: [&str; 8] = [
    "Channel Viewer",
    "Channel Viewer 2",
    "Channel Viewer 3",
    "Channel Viewer 4",
    "Channel Viewer 5",
    "Channel Viewer 6",
    "Channel Viewer 7",
    "Channel Viewer 8",
];

/// What one Panel asked of the picker.
#[derive(Clone, Debug)]
struct Link {
    source: String,
    /// The Panel plots the picker (its Chart chip is off): the Channel Viewer it links to shows the box.
    picking: bool,
    size: BoxSize,
}

#[derive(Debug)]
struct ViewerPicker {
    centre: [f32; 2],
    cloud: Option<BoxReading>,
    /// The picture's width in source pixels, as the last frame said.
    width: Option<u32>,
    /// Bumped when the picker goes off or moves, so a read still in flight for the old one is dropped.
    epoch: u64,
}

impl Default for ViewerPicker {
    fn default() -> ViewerPicker {
        ViewerPicker {
            centre: CENTRE,
            cloud: None,
            width: None,
            epoch: 0,
        }
    }
}

#[derive(Default)]
struct HubState {
    /// The Channel Viewers shown now (this page), in Panel order, with their keys.
    viewers: Vec<(PanelId, String)>,
    /// The Vectorscope - White Balance Panels shown now.
    scopes: Vec<PanelId>,
    links: BTreeMap<PanelId, Link>,
    pickers: BTreeMap<PanelId, ViewerPicker>,
}

impl HubState {
    /// The Channel Viewer a shown Panel links to: the one it names while that is on the page, else the first one
    /// shown; `None` with no Channel Viewer on the page.
    fn target(&self, scope: PanelId) -> Option<PanelId> {
        let link = self.links.get(&scope)?;
        self.viewers
            .iter()
            .find(|(_, key)| *key == link.source)
            .or_else(|| self.viewers.first())
            .map(|(id, _)| *id)
    }
}

/// The picker's shared state: which Channel Viewer each Vectorscope - White Balance Panel plots, where each viewer's
/// box is, and the pixels it read. Cheap to clone: the display set, every Channel Viewer and every Panel hold the
/// same one. Display state of the running app, never saved (as the Loupe's position is not).
#[derive(Clone, Default)]
pub struct PickerHub(Arc<Mutex<HubState>>);

impl PickerHub {
    /// Tell the hub which Channel Viewers and which Vectorscope - White Balance Panels are shown (on the page in
    /// view), in Panel order. Called by the display set whenever they change.
    pub(crate) fn set_shown(&self, viewers: Vec<(PanelId, String)>, scopes: Vec<PanelId>) {
        let mut s = self.0.lock().unwrap();
        s.viewers = viewers;
        s.scopes = scopes;
    }

    /// The keys of the Channel Viewers on the page, in Panel order.
    pub fn viewer_keys(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .viewers
            .iter()
            .map(|(_, key)| key.clone())
            .collect()
    }

    /// The key of Channel Viewer `viewer` (what a Panel's source names), if it is on the page.
    pub fn key_of(&self, viewer: PanelId) -> Option<String> {
        self.0
            .lock()
            .unwrap()
            .viewers
            .iter()
            .find(|(id, _)| *id == viewer)
            .map(|(_, key)| key.clone())
    }

    /// Panel `scope` links to the Channel Viewer called `source` ([`FIRST`] or a key) and plots its picker while
    /// `picking`, with a box of `size`.
    pub fn link(&self, scope: PanelId, source: &str, picking: bool, size: BoxSize) {
        self.0.lock().unwrap().links.insert(
            scope,
            Link {
                source: source.to_string(),
                picking,
                size,
            },
        );
    }

    /// The Channel Viewer Panel `scope` plots: what it names while that is on the page, else the first on the page.
    pub fn target(&self, scope: PanelId) -> Option<PanelId> {
        self.0.lock().unwrap().target(scope)
    }

    /// The box size Channel Viewer `viewer` draws its picker at, `None` while no shown Panel that is plotting the
    /// picker links to it: the picker is on a viewer only while a Panel reads it.
    pub fn picker(&self, viewer: PanelId) -> Option<BoxSize> {
        let s = self.0.lock().unwrap();
        s.scopes
            .iter()
            .filter(|scope| s.target(**scope) == Some(viewer))
            .filter_map(|scope| s.links.get(scope).filter(|l| l.picking))
            .map(|l| l.size)
            .next()
    }

    /// Where the box on `viewer` is, as a share of the picture (top left first).
    pub fn centre(&self, viewer: PanelId) -> [f32; 2] {
        self.0
            .lock()
            .unwrap()
            .pickers
            .get(&viewer)
            .map_or(CENTRE, |p| p.centre)
    }

    /// Put the box on `viewer` at `centre` (as far as the picture allows). The cloud follows the next read.
    pub fn set_centre(&self, viewer: PanelId, centre: [f32; 2]) {
        let mut s = self.0.lock().unwrap();
        let p = s.pickers.entry(viewer).or_default();
        p.centre = centre;
        p.epoch += 1;
    }

    /// The pixels the box on `viewer` read last, as Cb and Cr; `None` before the first read, while the box is mostly
    /// clipped or while no Panel plots the picker.
    pub fn cloud(&self, viewer: PanelId) -> Option<Vec<[f32; 2]>> {
        self.0
            .lock()
            .unwrap()
            .pickers
            .get(&viewer)
            .and_then(|p| p.cloud.as_ref().map(|c| c.points.clone()))
    }

    /// The average colour of the pixels the box on `viewer` read last (Output code), for the Range readout.
    pub fn mean(&self, viewer: PanelId) -> Option<[f64; 3]> {
        self.0
            .lock()
            .unwrap()
            .pickers
            .get(&viewer)
            .and_then(|p| p.cloud.as_ref().map(|c| c.mean))
    }

    /// The width of the picture `viewer` shows, in source pixels, once a frame has said.
    pub fn picture_width(&self, viewer: PanelId) -> Option<u32> {
        self.0
            .lock()
            .unwrap()
            .pickers
            .get(&viewer)
            .and_then(|p| p.width)
    }

    /// `viewer`'s picture is `width` source pixels wide.
    pub fn set_picture_width(&self, viewer: PanelId, width: u32) {
        self.0
            .lock()
            .unwrap()
            .pickers
            .entry(viewer)
            .or_default()
            .width = Some(width);
    }

    /// The epoch to hand [`PickerHub::deliver`] with a read of `viewer`'s box started now.
    pub fn epoch(&self, viewer: PanelId) -> u64 {
        self.0
            .lock()
            .unwrap()
            .pickers
            .get(&viewer)
            .map_or(0, |p| p.epoch)
    }

    /// A read of `viewer`'s box started at `epoch` finished: kept unless the box moved or went off since.
    pub fn deliver(&self, viewer: PanelId, epoch: u64, cloud: Option<BoxReading>) {
        let mut s = self.0.lock().unwrap();
        let p = s.pickers.entry(viewer).or_default();
        if p.epoch == epoch {
            p.cloud = cloud;
        }
    }

    /// The picker on `viewer` went off: forget its cloud and drop any read in flight.
    pub fn clear(&self, viewer: PanelId) {
        let mut s = self.0.lock().unwrap();
        if let Some(p) = s.pickers.get_mut(&viewer) {
            p.cloud = None;
            p.epoch += 1;
        }
    }
}

//! The White Balance readout (spec #315, ticket #316; investigation #313): a box on the Channel Viewer's picture
//! and three bars from a centre zero that say how far each channel is from the others under it.
//!
//! The box averages its patch of the converted Output picture (the Measured Space) and reports each channel as its
//! difference from the patch's own average, in codes of the Scopes' scale (876 at video Levels, 1023 at data
//! Levels). A neutral patch reads 0, 0, 0 at any brightness; a warm wall reads red above zero and blue below; the
//! three sum to zero. Clipped pixels (any channel at or below 0, at or above 1, or not finite) are left out, and a
//! box with fewer than half its pixels usable reads nothing. It is a measurement only: nothing is written to
//! Resolve and no Temp or Tint is named.
//!
//! This file holds the pure parts (the average, the numbers, the layout of the readout) and the small GPU read of
//! the box ([`Probe`]), which copies only the box out of the frame, never the picture.
use crate::display::ScaleText;
use crate::gpu_frame::GpuFrame;
use crate::settings::{Choice, SettingDef, Settings};
use crate::style;
use std::sync::{Arc, Mutex};

/// Whether the White Balance chip is on in `settings`.
pub fn is_on(settings: &Settings) -> bool {
    settings
        .get(crate::toolbar::WHITE_BALANCE_SETTING)
        .is_some_and(|v| v == "on")
}

/// The box size's setting key, a popover row as the Loupe's size is.
pub const SIZE_KEY: &str = "white_balance_size";

/// The box size row of a Picture View's settings menu: medium unless chosen.
pub const SIZE_SETTING: SettingDef = SettingDef {
    key: SIZE_KEY,
    label: "White Balance box size",
    amount: None,
    choices: &[
        Choice {
            value: "medium",
            text: "Medium",
        },
        Choice {
            value: "small",
            text: "Small",
        },
        Choice {
            value: "large",
            text: "Large",
        },
    ],
};

/// How many source pixels the box averages: small 16, medium 32 or large 64 pixels a side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BoxSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl BoxSize {
    /// The size a stored setting names; medium for none or anything else.
    pub fn from_setting(value: Option<&str>) -> BoxSize {
        match value {
            Some("small") => BoxSize::Small,
            Some("large") => BoxSize::Large,
            _ => BoxSize::Medium,
        }
    }

    pub fn of(settings: &Settings) -> BoxSize {
        BoxSize::from_setting(settings.get(SIZE_KEY).map(String::as_str))
    }

    /// Half the box's side, in source pixels (the box is wholly inside the picture).
    pub fn half(self) -> u32 {
        match self {
            BoxSize::Small => 8,
            BoxSize::Medium => 16,
            BoxSize::Large => 32,
        }
    }
}

/// The number of codes a bar's full length stands for.
pub const BAR_FULL_CODES: f64 = 40.0;

/// Every channel within this many codes of zero reads "Neutral".
pub const NEUTRAL_CODES: f64 = 1.0;

/// The span of the Scopes' code scale: black to white at the project's Levels.
pub fn span(levels: crate::colour_setup::Levels) -> f64 {
    let (black, white) = levels.black_and_white();
    (white - black) as f64
}

/// What the box reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Each channel minus the patch's average, in codes; the three sum to zero.
    pub offset: [f64; 3],
}

impl Reading {
    /// Every channel is within a code of zero.
    pub fn neutral(&self) -> bool {
        self.offset.iter().all(|v| v.abs() <= NEUTRAL_CODES)
    }

    /// The number shown for channel `i`: whole codes with a sign, "0" for none.
    pub fn number(&self, i: usize) -> String {
        let codes = self.offset[i].round() as i32;
        if codes == 0 {
            "0".to_string()
        } else {
            format!("{codes:+}")
        }
    }
}

/// Reads RGBA float `pixels` (`row_floats` per row) of a `width` x `height` patch. `None` when fewer than half the
/// patch's pixels are usable: a patch of mostly crushed or blown pixels says nothing about the cast.
pub fn read(
    pixels: &[f32],
    row_floats: usize,
    width: u32,
    height: u32,
    span: f64,
) -> Option<Reading> {
    let (mut sum, mut used) = ([0.0f64; 3], 0u32);
    for y in 0..height as usize {
        for x in 0..width as usize {
            let at = y * row_floats + x * 4;
            let p = &pixels[at..at + 3];
            if p.iter().any(|v| !v.is_finite() || *v <= 0.0 || *v >= 1.0) {
                continue;
            }
            for c in 0..3 {
                sum[c] += p[c] as f64;
            }
            used += 1;
        }
    }
    let of = width * height;
    if used == 0 || used * 2 < of {
        return None;
    }
    let mean = sum.map(|s| s / used as f64);
    let grey = (mean[0] + mean[1] + mean[2]) / 3.0;
    Some(Reading {
        offset: mean.map(|m| (m - grey) * span),
    })
}

/// The picture's centre as a share of its width and height: where the box starts on each launch.
pub const CENTRE: [f32; 2] = [0.5, 0.5];

/// The box on a `size` (width, height) picture with its middle at `centre` (a share of the picture, top left
/// first), as left, top, width, height in source pixels, top row first: wholly inside the picture, so a centre near
/// an edge gives the box that touches it.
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

/// Where the box is on screen: `region` (see [`region`]) of a `size` picture shown as `view` places it. `None`
/// when it is not wholly inside the part of the picture that is drawn.
pub fn screen_box(view: &crate::zoom::View, size: [u32; 2], region: [u32; 4]) -> Option<[f32; 4]> {
    let [vl, vt, vw, vh] = view.visible;
    let [wl, wt, wr, wb] = view.window;
    let at = |source: f32, extent: f32| source / extent;
    let (u0, u1) = (
        at(region[0] as f32, size[0] as f32),
        at((region[0] + region[2]) as f32, size[0] as f32),
    );
    let (v0, v1) = (
        at(region[1] as f32, size[1] as f32),
        at((region[1] + region[3]) as f32, size[1] as f32),
    );
    let x = |u: f32| vl + (u - wl) / (wr - wl) * vw;
    let y = |v: f32| vt + (v - wt) / (wb - wt) * vh;
    let rect = [x(u0), y(v0), x(u1) - x(u0), y(v1) - y(v0)];
    let slack = 0.01;
    (rect[0] >= vl - slack
        && rect[1] >= vt - slack
        && rect[0] + rect[2] <= vl + vw + slack
        && rect[1] + rect[3] <= vt + vh + slack
        && rect[2] > 0.0
        && rect[3] > 0.0)
        .then_some(rect)
}

/// A rectangle of the readout, left, top, width, height in device pixels, and its colour.
pub type Piece = ([f32; 4], style::Rgb);

/// The readout drawn on the picture: what the Panel draws and says, laid out once for both.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The backdrop behind everything (its alpha is [`style::WB_BACKDROP_ALPHA`]).
    pub backdrop: [f32; 4],
    /// The centre zero: a thin line down the three tracks.
    pub zero: [f32; 4],
    /// The bars, R then G then B, each in its channel's colour; a bar with no length is not in the list.
    pub bars: Vec<Piece>,
    /// The channel letters, the numbers (none while "Neutral") and the word Neutral.
    pub texts: Vec<ScaleText>,
}

/// The channels' colours, R G B.
pub const CHANNEL_COLOURS: [style::Rgb; 3] = [style::CHANNEL_R, style::CHANNEL_G, style::CHANNEL_B];

/// The readout for `reading` in the bottom left of `area` (left, top, width, height, device pixels) at `scale`
/// device pixels per logical pixel. `None` when it does not fit.
pub fn layout(area: [f32; 4], scale: f32, reading: &Reading) -> Option<Layout> {
    let line = style::TYPE_SCALE * style::TYPE_SCALE_LINE * scale;
    let (pad, gap) = (style::SPACE_WB_PAD * scale, style::SPACE_WB_GAP * scale);
    let (letter, number) = (
        style::SPACE_WB_LETTER * scale,
        style::SPACE_WB_NUMBER * scale,
    );
    let half = style::SPACE_WB_TRACK_HALF * scale;
    let row_gap = style::SPACE_WB_ROW_GAP * scale;
    let width = pad + letter + gap + 2.0 * half + gap + number + pad;
    let height = pad * 2.0 + 3.0 * line + 2.0 * row_gap;
    let margin = style::SPACE_MARGIN * scale;
    if area[2] < width + 2.0 * margin || area[3] < height + 2.0 * margin {
        return None;
    }
    let left = (area[0] + margin).round();
    let top = (area[1] + area[3] - margin - height).round();
    let centre = left + pad + letter + gap + half;
    let thickness = (style::SPACE_WB_BAR * scale).min(line);
    let rule = style::LINE_WEIGHT * scale;
    let mut bars = Vec::new();
    let mut texts = Vec::new();
    for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
        let row = top + pad + i as f32 * (line + row_gap);
        let middle = row + line / 2.0;
        texts.push(ScaleText {
            text: name.to_string(),
            left: left + pad,
            top: middle,
            width: letter,
            right_aligned: false,
            centred: true,
        });
        let share = (reading.offset[i] / BAR_FULL_CODES).clamp(-1.0, 1.0) as f32;
        let length = (share.abs() * half).round();
        if length >= 1.0 {
            let x = if share > 0.0 { centre } else { centre - length };
            bars.push((
                [x, (middle - thickness / 2.0).round(), length, thickness],
                CHANNEL_COLOURS[i],
            ));
        }
        if !reading.neutral() {
            texts.push(ScaleText {
                text: reading.number(i),
                left: centre + half + gap,
                top: middle,
                width: number,
                right_aligned: true,
                centred: false,
            });
        }
    }
    if reading.neutral() {
        texts.push(ScaleText {
            text: "Neutral".to_string(),
            left: centre + half + gap,
            top: top + pad + line + row_gap + line / 2.0,
            width: number,
            right_aligned: true,
            centred: false,
        });
    }
    Some(Layout {
        backdrop: [left, top, width, height],
        zero: [
            (centre - rule / 2.0).round(),
            top + pad,
            rule.max(1.0),
            3.0 * line + 2.0 * row_gap,
        ],
        bars,
        texts,
    })
}

struct Shared {
    reading: Option<Reading>,
    /// Where the box is, as a share of the picture: display state, never saved, the centre on each launch.
    centre: [f32; 2],
}

impl Default for Shared {
    fn default() -> Shared {
        Shared {
            reading: None,
            centre: CENTRE,
        }
    }
}

/// The small GPU read of the box. Cheap to clone: the Feed thread records, the window thread looks.
#[derive(Clone)]
pub struct Probe {
    device: wgpu::Device,
    shared: Arc<Mutex<Shared>>,
}

impl Probe {
    pub fn new(device: &wgpu::Device) -> Probe {
        Probe {
            device: device.clone(),
            shared: Arc::new(Mutex::new(Shared::default())),
        }
    }

    /// The latest reading, `None` before the first, or when the last box was mostly clipped.
    pub fn reading(&self) -> Option<Reading> {
        self.shared.lock().unwrap().reading
    }

    /// Where the box is, as a share of the picture (top left first).
    pub fn centre(&self) -> [f32; 2] {
        self.shared.lock().unwrap().centre
    }

    /// Put the box's middle at `centre` (as far as the picture allows). The reading follows the next record.
    pub fn set_centre(&self, centre: [f32; 2]) {
        self.shared.lock().unwrap().centre = centre;
    }

    /// Forget the reading (the readout was switched off).
    pub fn clear(&self) {
        self.shared.lock().unwrap().reading = None;
    }

    /// Record into `encoder`, after the frame is on the GPU, a copy of the box out of `frame`; the reading follows
    /// when the GPU has finished it (no waiting here). `span` is the code scale of the Levels.
    pub fn record(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame: &GpuFrame,
        span: f64,
        box_size: BoxSize,
    ) {
        self.record_texture(
            encoder,
            &frame.texture,
            [frame.width, frame.height],
            frame.bottom_up,
            span,
            box_size,
        );
    }

    /// As [`record`](Self::record) for a picture already on the GPU, as when the box moves with no new frame.
    pub fn record_texture(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        texture: &wgpu::Texture,
        size: [u32; 2],
        bottom_up: bool,
        span: f64,
        box_size: BoxSize,
    ) {
        let [x, y, w, h] = region(size, box_size, self.centre());
        if w == 0 || h == 0 {
            return;
        }
        // The texture's first row is the picture's bottom when the Sender wrote it so.
        let row = if bottom_up { size[1] - y - h } else { y };
        let row_bytes = (w * 16).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("white balance box"),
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
            let reading = {
                let range = mapped.get_mapped_range(..).expect("mapped");
                let floats: &[f32] = bytemuck::cast_slice(&range);
                read(floats, row_bytes as usize / 4, w, h, span)
            };
            mapped.unmap();
            shared.lock().unwrap().reading = reading;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(rgb: [f32; 3], n: u32) -> Vec<f32> {
        (0..n * n)
            .flat_map(|_| [rgb[0], rgb[1], rgb[2], 1.0])
            .collect()
    }

    #[test]
    fn the_numbers_are_whole_codes_with_a_sign_and_zero_has_none() {
        let r = Reading {
            offset: [12.6, -0.4, -12.2],
        };
        assert_eq!([r.number(0), r.number(1), r.number(2)], ["+13", "0", "-12"]);
    }

    #[test]
    fn neutral_is_within_one_code_on_every_channel() {
        let near = |o: [f64; 3]| Reading { offset: o }.neutral();
        assert!(near([1.0, -0.5, -0.5]));
        assert!(!near([1.2, -0.6, -0.6]));
    }

    #[test]
    fn the_box_is_at_the_centre_and_never_bigger_than_the_picture() {
        let m = BoxSize::Medium;
        assert_eq!(region([64, 64], m, CENTRE), [16, 16, 32, 32]);
        assert_eq!(region([1920, 1080], m, CENTRE), [944, 524, 32, 32]);
        assert_eq!(region([10, 6], m, CENTRE), [0, 0, 10, 6]);
        assert_eq!(
            region([1920, 1080], BoxSize::Small, CENTRE),
            [952, 532, 16, 16]
        );
        assert_eq!(
            region([1920, 1080], BoxSize::Large, CENTRE),
            [928, 508, 64, 64]
        );
    }

    #[test]
    fn a_blown_quarter_does_not_skew_and_a_mostly_blown_patch_reads_nothing() {
        let mut px = patch([0.5, 0.5, 0.5], 8);
        for p in px.chunks_mut(4).take(16) {
            p[..3].copy_from_slice(&[1.0, 1.0, 1.0]);
        }
        let r = read(&px, 32, 8, 8, 876.0).unwrap();
        assert!(r.offset.iter().all(|v| v.abs() < 1e-6));
        let blown = patch([1.0; 3], 8);
        assert!(read(&blown, 32, 8, 8, 876.0).is_none());
    }

    #[test]
    fn the_readout_fits_or_is_left_out_and_neutral_replaces_the_numbers() {
        let warm = Reading {
            offset: [17.5, 0.0, -17.5],
        };
        let area = [0.0, 0.0, 600.0, 400.0];
        let l = layout(area, 1.0, &warm).unwrap();
        let words: Vec<&str> = l.texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(words, ["R", "+18", "G", "0", "B", "-18"]);
        assert_eq!(l.bars.len(), 2, "no bar for a channel at zero");
        assert!(layout([0.0, 0.0, 100.0, 60.0], 1.0, &warm).is_none());
        let n = layout(area, 1.0, &Reading { offset: [0.0; 3] }).unwrap();
        let words: Vec<&str> = n.texts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(words, ["R", "G", "B", "Neutral"]);
        assert!(n.bars.is_empty());
    }
}

//! PROTOTYPE for investigation #313 (white balance readout). Not wired into the Window.
//!
//! A patch of the picture is averaged and each channel is reported as its difference from the patch's own
//! average, on the Scopes' code scale. A neutral patch reads 0, 0, 0 whatever its brightness; a warm wall reads
//! red above zero and blue below. The values are the Output picture's encoded values (the Measured Space).

/// Where the picker sits and how big it is: a centre as a share of the picture (0,0 top left) and a half width
/// in source pixels (a 16 x 16 box is a half of 8).
#[derive(Clone, Copy, Debug)]
pub struct Picker {
    pub centre: (f32, f32),
    pub half: u32,
}

/// The span of the Scopes' code scale: black to white is 876 codes at video levels, 1023 at data levels.
pub const VIDEO_SPAN: f64 = 876.0;
pub const DATA_SPAN: f64 = 1023.0;

/// What the picker reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Each channel minus the patch's average, in codes; the three sum to zero.
    pub offset: [f64; 3],
    /// The patch's average R, G, B (encoded 0 to 1).
    pub mean: [f64; 3],
    /// Pixels averaged, and pixels in the box; clipped pixels are left out.
    pub used: u32,
    pub of: u32,
}

/// Reads the box from RGBA float `pixels` (`row_floats` per row, first row the bottom when `bottom_up`).
/// `None` when fewer than half the box's pixels are usable: a patch of mostly crushed or blown pixels says
/// nothing about the cast.
pub fn read(
    pixels: &[f32],
    row_floats: usize,
    width: u32,
    height: u32,
    bottom_up: bool,
    picker: Picker,
    span: f64,
) -> Option<Reading> {
    if width == 0 || height == 0 {
        return None;
    }
    let cx = (picker.centre.0.clamp(0.0, 1.0) * (width - 1) as f32).round() as i64;
    let cy = (picker.centre.1.clamp(0.0, 1.0) * (height - 1) as f32).round() as i64;
    let half = picker.half as i64;
    let (mut sum, mut used, mut of) = ([0.0f64; 3], 0u32, 0u32);
    for y in (cy - half).max(0)..(cy + half).min(height as i64) {
        let row = if bottom_up { height as i64 - 1 - y } else { y } as usize;
        for x in (cx - half).max(0)..(cx + half).min(width as i64) {
            of += 1;
            let at = row * row_floats + x as usize * 4;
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
    if used == 0 || used * 2 < of {
        return None;
    }
    let mean = sum.map(|s| s / used as f64);
    let grey = (mean[0] + mean[1] + mean[2]) / 3.0;
    Some(Reading {
        offset: mean.map(|m| (m - grey) * span),
        mean,
        used,
        of,
    })
}

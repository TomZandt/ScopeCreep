//! The chart reference of the Vectorscope's Chart mode: X-Rite's two ColorChecker Classic datasets, the targets
//! each Colour Setup puts them at, and delta E 2000 between a measured patch and its target (#326, spec #322,
//! ADR 0065). No drawing and no GPU: the maths the Chart mode's display and error readout stand on.
//!
//! Think of a reference as a recipe for a colour, not a photo of it: "this much red, lit by D50". Each Colour Setup
//! cooks that recipe the way it cooks the picture (the same Output Conversion), so the target is what a perfect
//! chart would look like in the picture the colourist is looking at. The tables and the Lab to scene-linear maths
//! are the accuracy crate's (one copy); the Output Conversion is [`Method::reference`], the f64 maths the app's
//! GPU conversion is proven against; Cb/Cr is [`crate::vectorscope::chroma`], the Vectorscope's own.
use crate::colour_setup::{ColourSetup, OutputSpace};
use crate::measurement::MeasuredSpace;
use crate::output_conversion::{Method, Plan};
use crate::vectorscope::chroma;
pub use scopecreep_accuracy::colorchecker::Edition;
use scopecreep_accuracy::colorchecker::{D50_XYZ, lab_table, lab_to_xyz, linear_rgb};
use scopecreep_accuracy::colour::{
    AP1, Chromaticities, DWG, P3_D65, REC709, REC2020, V3, rgb_to_xyz, vmul,
};
use scopecreep_accuracy::pipeline::{Encoding, Pipeline};
use scopecreep_accuracy::transfer;

/// One patch of a chart edition: its number (1 to 24, left to right and top to bottom), its name and its reference
/// colour, CIE L*a*b* under D50 (2 degrees), as X-Rite publishes it.
#[derive(Clone, Debug, PartialEq)]
pub struct ReferencePatch {
    pub number: usize,
    pub name: &'static str,
    pub lab: [f64; 3],
}

impl ReferencePatch {
    /// The patch's light as linear RGB in the primaries `c`: D50 Lab to XYZ, Bradford to `c`'s white. Not
    /// clipped: cyan is outside Rec.709 and stays negative.
    pub fn linear(&self, c: &Chromaticities) -> V3 {
        linear_rgb(lab_to_xyz(self.lab, D50_XYZ), c)
    }
}

/// The 24 patches of `edition`, in chart order.
pub fn reference_patches(edition: Edition) -> Vec<ReferencePatch> {
    lab_table(edition)
        .iter()
        .enumerate()
        .map(|(i, (name, lab))| ReferencePatch {
            number: i + 1,
            name,
            lab: *lab,
        })
        .collect()
}

/// CIEDE2000 colour difference between two CIE L*a*b* colours (kL = kC = kH = 1), after Sharma, Wu and Dalal,
/// "The CIEDE2000 colour-difference formula: implementation notes, supplementary test data, and mathematical
/// observations" (2005). Checked against their published pairs.
pub fn delta_e_2000(lab1: [f64; 3], lab2: [f64; 3]) -> f64 {
    let [l1, a1, b1] = lab1;
    let [l2, a2, b2] = lab2;
    let (c1, c2) = (a1.hypot(b1), a2.hypot(b2));
    let c_bar7 = ((c1 + c2) / 2.0).powi(7);
    let g = 0.5 * (1.0 - (c_bar7 / (c_bar7 + 25f64.powi(7))).sqrt());
    let (a1p, a2p) = ((1.0 + g) * a1, (1.0 + g) * a2);
    let (c1p, c2p) = (a1p.hypot(b1), a2p.hypot(b2));
    let hue = |b: f64, a: f64| {
        if a == 0.0 && b == 0.0 {
            0.0
        } else {
            b.atan2(a).to_degrees().rem_euclid(360.0)
        }
    };
    let (h1p, h2p) = (hue(b1, a1p), hue(b2, a2p));

    let dl = l2 - l1;
    let dc = c2p - c1p;
    let dh_deg = if c1p * c2p == 0.0 {
        0.0
    } else if (h2p - h1p).abs() <= 180.0 {
        h2p - h1p
    } else if h2p - h1p > 180.0 {
        h2p - h1p - 360.0
    } else {
        h2p - h1p + 360.0
    };
    let dh = 2.0 * (c1p * c2p).sqrt() * (dh_deg / 2.0).to_radians().sin();

    let l_bar = (l1 + l2) / 2.0;
    let c_bar = (c1p + c2p) / 2.0;
    let h_bar = if c1p * c2p == 0.0 {
        h1p + h2p
    } else if (h1p - h2p).abs() <= 180.0 {
        (h1p + h2p) / 2.0
    } else if h1p + h2p < 360.0 {
        (h1p + h2p + 360.0) / 2.0
    } else {
        (h1p + h2p - 360.0) / 2.0
    };
    let t = 1.0 - 0.17 * (h_bar - 30.0).to_radians().cos()
        + 0.24 * (2.0 * h_bar).to_radians().cos()
        + 0.32 * (3.0 * h_bar + 6.0).to_radians().cos()
        - 0.20 * (4.0 * h_bar - 63.0).to_radians().cos();
    let d_theta = 30.0 * (-((h_bar - 275.0) / 25.0).powi(2)).exp();
    let c_bar_p7 = c_bar.powi(7);
    let rc = 2.0 * (c_bar_p7 / (c_bar_p7 + 25f64.powi(7))).sqrt();
    let sl = 1.0 + 0.015 * (l_bar - 50.0).powi(2) / (20.0 + (l_bar - 50.0).powi(2)).sqrt();
    let sc = 1.0 + 0.045 * c_bar;
    let sh = 1.0 + 0.015 * c_bar * t;
    let rt = -(2.0 * d_theta).to_radians().sin() * rc;
    ((dl / sl).powi(2) + (dc / sc).powi(2) + (dh / sh).powi(2) + rt * (dc / sc) * (dh / sh)).sqrt()
}

/// Why a Colour Setup has no targets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChartError {
    /// The app does not convert this Colour Setup (or measures it in a space it cannot place), so there is no
    /// Output Conversion to pass the reference through. Says why, in the label's words.
    Unsupported(String),
    /// The measured neutral 5 is not a luma this Output can show (zero, negative, not a number, above 1, or above what its
    /// peak reaches), so no exposure fits it.
    ExposureOutOfRange,
}

/// One target: where a perfect patch lands in the Output picture.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartTarget {
    pub number: usize,
    pub name: &'static str,
    /// The Output code values, not clipped (cyan keeps a negative red in Rec.709).
    pub output: V3,
    /// The Vectorscope's own Cb and Cr of `output` ([`crate::vectorscope::chroma`]).
    pub cb: f64,
    pub cr: f64,
}

/// How a patch becomes Output code values.
#[derive(Clone, Debug)]
enum Render {
    /// Scene-referred light in the Timeline Colour Space's primaries, encoded as the Sender's frame is, then
    /// through the Output Conversion's own maths.
    Converted {
        encode: fn(f64) -> f64,
        pipeline: Pipeline,
    },
    /// The Feed already is the Output Colour Space: light in the Output's primaries, encoded the way the Output is.
    AsSent { encoding: SentEncoding },
}

/// The encodings a picture shown as sent can have.
#[derive(Clone, Copy, Debug)]
enum SentEncoding {
    Power(f64),
    Srgb,
    Pq,
}

const PQ: Encoding = Encoding::Pq {
    nits_per_unit: 100.0,
};

impl SentEncoding {
    fn encode(self, linear: f64) -> f64 {
        match self {
            SentEncoding::Power(g) => Encoding::SignedGamma(g).encode(linear),
            SentEncoding::Pq => PQ.encode(linear),
            SentEncoding::Srgb => {
                let a = linear.abs();
                let e = if a < 0.0031308 {
                    12.92 * a
                } else {
                    1.055 * a.powf(1.0 / 2.4) - 0.055
                };
                e.copysign(linear)
            }
        }
    }

    /// Code value back to display light, 1.0 = 100 nit reference white.
    fn decode(self, code: f64) -> f64 {
        match self {
            SentEncoding::Power(g) => Encoding::SignedGamma(g).decode(code),
            SentEncoding::Pq => PQ.decode(code),
            SentEncoding::Srgb => {
                let a = code.abs();
                let l = if a <= 0.04045 {
                    a / 12.92
                } else {
                    ((a + 0.055) / 1.055).powf(2.4)
                };
                l.copysign(code)
            }
        }
    }
}

/// The 24 targets of a chart edition in a Colour Setup, with the exposure that anchors them (ADR 0065).
///
/// Each reference patch is a scene-referred colour: D50 Lab to XYZ, Bradford to the working space's white, no
/// clipping, at an exposure fitted so that neutral 5 (patch 22) shows the luma that was measured for it, then
/// through the same Output Conversion as the picture. One exposure for all 24 patches and no per-channel gain, so
/// a colour cast stays visible while an exposure error never reads as colour.
#[derive(Clone, Debug)]
pub struct ChartTargets {
    pub edition: Edition,
    pub plan: Plan,
    /// The fitted exposure, in stops over true reflectance (0 = a chart exposed as the reference says).
    pub exposure_stops: f64,
    pub patches: Vec<ChartTarget>,
    render: Render,
    /// The Output's primaries, to take an Output colour to Lab for delta E.
    output_primaries: Chromaticities,
}

/// Which Output primaries a Measured Space has, `None` where the app has no chromaticities to give.
fn primaries_of(space: MeasuredSpace) -> Option<Chromaticities> {
    match space {
        MeasuredSpace::Rec709 => Some(REC709),
        MeasuredSpace::P3D65 => Some(P3_D65),
        MeasuredSpace::Rec2020 | MeasuredSpace::Rec2100Pq => Some(REC2020),
        MeasuredSpace::P3Dci | MeasuredSpace::Rec2100Hlg => None,
    }
}

/// How the Output encodes a picture shown as sent, `None` for an Output the chart cannot place.
fn sent_encoding(output: &OutputSpace) -> Option<SentEncoding> {
    match output {
        OutputSpace::Rec709Gamma24 | OutputSpace::Rec709Bt1886 | OutputSpace::Rec2020Gamma24 => {
            Some(SentEncoding::Power(2.4))
        }
        OutputSpace::P3D65 => Some(SentEncoding::Power(2.6)),
        OutputSpace::Srgb => Some(SentEncoding::Srgb),
        OutputSpace::Rec2100Pq | OutputSpace::Rec2100Pq1000 => Some(SentEncoding::Pq),
        _ => None,
    }
}

impl ChartTargets {
    /// The targets of `edition` in `setup` (`None`: not known, so Rec.709 Gamma 2.4 is assumed, as the Scopes
    /// assume Rec.709), for a Vectorscope that measures with `weights` (the Measurement's luma weights), anchored
    /// on the luma `neutral5_luma` (0 to 1, from the same weights, on the Output code values) measured for neutral 5.
    pub fn render(
        edition: Edition,
        setup: Option<&ColourSetup>,
        weights: [f64; 3],
        neutral5_luma: f64,
    ) -> Result<ChartTargets, ChartError> {
        let plan = Plan::for_setup(setup);
        let cannot_place = |s: &ColourSetup| {
            ChartError::Unsupported(format!(
                "the Output Colour Space {} cannot be placed",
                s.output
            ))
        };
        // How a patch is rendered, the Output's primaries, and the primaries its light is built in.
        let (render, output_primaries, working) = match (&plan, setup) {
            (Plan::Unsupported(why), _) => return Err(ChartError::Unsupported(why.clone())),
            (Plan::Unknown, _) | (Plan::Convert { .. }, None) => (
                Render::AsSent {
                    encoding: SentEncoding::Power(2.4),
                },
                REC709,
                REC709,
            ),
            (Plan::Convert { method, .. }, Some(setup)) => {
                let output = plan
                    .measured_space(Some(setup))
                    .and_then(primaries_of)
                    .ok_or_else(|| cannot_place(setup))?;
                match method {
                    Method::Unchanged => {
                        let encoding = sent_encoding(&setup.output_space)
                            .ok_or_else(|| cannot_place(setup))?;
                        (Render::AsSent { encoding }, output, output)
                    }
                    Method::FromDwg(_) => (
                        Render::Converted {
                            encode: transfer::di_encode,
                            pipeline: method.reference(),
                        },
                        output,
                        DWG,
                    ),
                    Method::FromAcescct(_) => (
                        Render::Converted {
                            encode: transfer::acescct_encode,
                            pipeline: method.reference(),
                        },
                        output,
                        AP1,
                    ),
                }
            }
        };
        let patches = reference_patches(edition);
        let lights: Vec<V3> = patches.iter().map(|p| p.linear(&working)).collect();
        let gain = render.fit_gain(lights[21], weights, neutral5_luma)?;
        let targets = patches
            .iter()
            .zip(&lights)
            .map(|(p, light)| {
                let output = render.output(light.map(|l| l * gain));
                let [cb, cr] = chroma(weights, output);
                ChartTarget {
                    number: p.number,
                    name: p.name,
                    output,
                    cb,
                    cr,
                }
            })
            .collect();
        Ok(ChartTargets {
            edition,
            plan,
            exposure_stops: gain.log2(),
            patches: targets,
            render,
            output_primaries,
        })
    }

    /// CIE L*a*b* of an Output colour (code values): decoded to display light (1.0 = 100 nit reference white),
    /// to XYZ in the Output's primaries, with the Output's white at Y = 1 as the Lab white. Both a measured patch
    /// and its target go through this, so only their difference matters.
    pub fn lab(&self, output: V3) -> [f64; 3] {
        let linear = output.map(|c| self.render.decode(c));
        let m = rgb_to_xyz(&self.output_primaries);
        let xyz = vmul(linear, &m);
        let white = vmul([1.0; 3], &m);
        let f = |t: f64| {
            if t.abs() > 216.0 / 24389.0 {
                t.cbrt()
            } else {
                (24389.0 / 27.0 * t + 16.0) / 116.0
            }
        };
        let (fx, fy, fz) = (
            f(xyz[0] / white[0]),
            f(xyz[1] / white[1]),
            f(xyz[2] / white[2]),
        );
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    /// Delta E 2000 between patch `number` (1 to 24) as measured (Output code values of its sample) and its target.
    pub fn delta_e(&self, number: usize, measured: V3) -> f64 {
        delta_e_2000(
            self.lab(measured),
            self.lab(self.patches[number - 1].output),
        )
    }
}

/// The tolerance the target boxes stand for, in delta E 2000 (ADR 0065: about 2).
pub const TOLERANCE_DE: f64 = 2.0;

/// How far apart X-Rite's two editions put patch `number` (1 to 24), in delta E 2000: the doubt in the reference
/// itself, which a target box is never drawn tighter than.
pub fn edition_doubt(number: usize) -> f64 {
    let (classic, legacy) = (
        lab_table(Edition::Classic)[number - 1].1,
        lab_table(Edition::Legacy)[number - 1].1,
    );
    delta_e_2000(classic, legacy)
}

impl ChartTargets {
    /// The tolerance of patch `number` in delta E 2000: [`TOLERANCE_DE`], or the editions' doubt if that is more.
    pub fn tolerance(&self, number: usize) -> f64 {
        TOLERANCE_DE.max(edition_doubt(number))
    }

    /// Half the side of patch `number`'s target box, in Cb/Cr for `weights`: how far a colour can move from the target
    /// at the same luma, along Cb or Cr either way, before it is [`ChartTargets::tolerance`] delta E 2000 away
    /// (the mean of the four ways). The box is a square on a plot that has no lightness, so lightness is held.
    pub fn box_half(&self, number: usize, weights: [f64; 3]) -> f64 {
        let target = self.patches[number - 1].output;
        let tolerance = self.tolerance(number);
        let y = weights[0] * target[0] + weights[1] * target[1] + weights[2] * target[2];
        let rgb_at = |cb: f64, cr: f64| {
            let b = y + 2.0 * (1.0 - weights[2]) * cb;
            let r = y + 2.0 * (1.0 - weights[0]) * cr;
            [r, (y - weights[0] * r - weights[2] * b) / weights[1], b]
        };
        let [cb0, cr0] = chroma(weights, target);
        let reference = self.lab(target);
        let reach = |dcb: f64, dcr: f64| {
            let (mut lo, mut hi) = (0.0, 0.5);
            for _ in 0..30 {
                let mid = (lo + hi) / 2.0;
                let de = delta_e_2000(
                    reference,
                    self.lab(rgb_at(cb0 + dcb * mid, cr0 + dcr * mid)),
                );
                if de < tolerance {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            (lo + hi) / 2.0
        };
        [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
            .iter()
            .map(|(a, b)| reach(*a, *b))
            .sum::<f64>()
            / 4.0
    }
}

impl Render {
    /// Output code values of linear light (already at the fitted exposure) in the working primaries.
    fn output(&self, light: V3) -> V3 {
        match self {
            Render::Converted { encode, pipeline } => pipeline.apply(light.map(encode)),
            Render::AsSent { encoding } => light.map(|l| encoding.encode(l)),
        }
    }

    fn decode(&self, code: f64) -> f64 {
        match self {
            Render::Converted { pipeline, .. } => pipeline.decode(code),
            Render::AsSent { encoding } => encoding.decode(code),
        }
    }

    /// The gain on linear light at which neutral 5's light, rendered, has luma `target` (bisection on the log of
    /// the gain: every Output here is non-decreasing in exposure for a neutral).
    fn fit_gain(&self, neutral5: V3, weights: [f64; 3], target: f64) -> Result<f64, ChartError> {
        let luma_at = |log2_gain: f64| {
            let gain = log2_gain.exp2();
            let rgb = self.output(neutral5.map(|l| l * gain));
            weights[0] * rgb[0] + weights[1] * rgb[1] + weights[2] * rgb[2]
        };
        let (mut lo, mut hi) = (-40.0, 40.0);
        if !(target > 0.0 && target <= 1.0) || luma_at(lo) > target || luma_at(hi) < target {
            return Err(ChartError::ExposureOutOfRange);
        }
        for _ in 0..80 {
            let mid = (lo + hi) / 2.0;
            if luma_at(mid) < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(((lo + hi) / 2.0).exp2())
    }
}

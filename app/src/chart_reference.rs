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
        decode: fn(f64) -> f64,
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

/// The 24 targets of a chart edition in a Colour Setup (ADR 0065).
///
/// Each reference patch is a scene-referred colour: D50 Lab to XYZ, Bradford to the working space's white, no
/// clipping, at one fixed nominal exposure (true reflectance, 0 stops: neutral 5 at its own reference luma), then
/// through the same Output Conversion as the picture. The targets depend on the chart edition and the Colour Setup
/// and on nothing that was measured, so they stay put while the colourist grades: the dots move to them.
#[derive(Clone, Debug)]
pub struct ChartTargets {
    pub edition: Edition,
    pub plan: Plan,
    pub patches: Vec<ChartTarget>,
    render: Render,
    /// The scene light of each of the six greys, in the working primaries (for the band either side of a grey's
    /// target).
    grey_lights: Vec<V3>,
    /// The scene light of all 24 patches in the working primaries, where the recovery of a measured patch's scene
    /// colour starts from.
    lights: Vec<V3>,
    /// For each of the six greys, the Output's luminance at a range of scene gains (see [`Self::scene_stops`]).
    scene: Vec<Vec<(f64, f64)>>,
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
    /// assume Rec.709), for a Vectorscope that measures with `weights` (the Measurement's luma weights), at the
    /// fixed nominal exposure.
    pub fn render(
        edition: Edition,
        setup: Option<&ColourSetup>,
        weights: [f64; 3],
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
                            decode: transfer::di_decode,
                            pipeline: method.reference(),
                        },
                        output,
                        DWG,
                    ),
                    Method::FromAcescct(_) => (
                        Render::Converted {
                            encode: transfer::acescct_encode,
                            decode: transfer::acescct_decode,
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
        let targets = patches
            .iter()
            .zip(&lights)
            .map(|(p, light)| {
                let output = render.output(*light);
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
        let mut made = ChartTargets {
            edition,
            plan,
            patches: targets,
            render,
            grey_lights: (FIRST_GREY..=24).map(|n| lights[n - 1]).collect(),
            lights: lights.clone(),
            scene: Vec::new(),
            output_primaries,
        };
        made.scene = (FIRST_GREY..=24)
            .map(|number| made.scene_table(lights[number - 1]))
            .collect();
        Ok(made)
    }

    /// CIE L*a*b* of an Output colour (code values): decoded to display light (1.0 = 100 nit reference white),
    /// to XYZ in the Output's primaries, with the Output's white at Y = 1 as the Lab white. Both a measured patch
    /// and its target go through this, so only their difference matters.
    pub fn lab(&self, output: V3) -> [f64; 3] {
        self.lab_of_light(output.map(|c| self.render.decode(c)))
    }

    /// CIE L*a*b* of display light in the Output's primaries (1.0 = 100 nit reference white).
    fn lab_of_light(&self, linear: V3) -> [f64; 3] {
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

/// What a grey's stops mean (ADR 0065, "Scene and display stops").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Stops {
    /// The exposure change in stops that, put through the Output Conversion, gives the measured luminance: what
    /// one would dial in as Resolve's Offset or a camera's exposure. The default.
    #[default]
    Scene,
    /// Stops of the light on the screen after the Output Conversion's tone curve.
    Display,
}

/// A grey's exposure error, and whether the scene meaning was asked for but is not available for it (the display
/// value is given then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopsRead {
    pub stops: f64,
    pub fell_back: bool,
}

/// Scene gains the table runs over, in stops either side of the nominal exposure, and its step.
const SCENE_RANGE: (f64, f64) = (-14.0, 10.0);
const SCENE_STEP: f64 = 1.0 / 16.0;

impl ChartTargets {
    /// The Output's luminance of a patch of scene `light` at each scene gain of the table, as (log2 luminance, stops
    /// of gain), keeping only points where the luminance rises (a tone curve flat at its peak, or below its black,
    /// cannot be inverted there).
    fn scene_table(&self, light: V3) -> Vec<(f64, f64)> {
        let mut out: Vec<(f64, f64)> = Vec::new();
        let steps = ((SCENE_RANGE.1 - SCENE_RANGE.0) / SCENE_STEP).round() as usize;
        for i in 0..=steps {
            let stops = SCENE_RANGE.0 + i as f64 * SCENE_STEP;
            let gain = 2f64.powf(stops);
            let y = self.luminance(self.render.output(light.map(|l| l * gain)));
            if y.is_finite() && y > 0.0 {
                let y = y.log2();
                if out.last().is_none_or(|(last, _)| y > *last + 1e-9) {
                    out.push((y, stops));
                }
            }
        }
        out
    }

    /// Exposure error of grey `number` (19 to 24) in the meaning asked for. Scene: the gain on the scene light that
    /// the Output Conversion turns into the measured luminance, found by inverting the (monotonic) luminance
    /// against gain, so it holds for any Colour Setup whose forward maths the app runs, tone curve included.
    /// `None` when there is nothing to read; the display value, flagged, when the scene one cannot be found (the
    /// measured luminance is beyond what the Output can show or below what it keeps).
    pub fn stops_in(&self, number: usize, measured: V3, meaning: Stops) -> Option<StopsRead> {
        let display = self.stops(number, measured)?;
        if meaning == Stops::Display || number < FIRST_GREY {
            return Some(StopsRead {
                stops: display,
                fell_back: false,
            });
        }
        let table = &self.scene[number - FIRST_GREY];
        let y = self.luminance(measured).log2();
        let scene = table.windows(2).find_map(|w| {
            let ((y0, s0), (y1, s1)) = (w[0], w[1]);
            (y >= y0 && y <= y1).then(|| s0 + (s1 - s0) * (y - y0) / (y1 - y0))
        });
        Some(match scene {
            Some(stops) => StopsRead {
                stops,
                fell_back: false,
            },
            None => StopsRead {
                stops: display,
                fell_back: true,
            },
        })
    }
}

/// The tolerance on a grey patch's exposure, in stops: beyond it the grey is flagged.
pub const STOPS_TOLERANCE: f64 = 0.3;

/// The first of the six grey patches (19 to 24), whose reading is exposure in stops, not colour.
pub const FIRST_GREY: usize = 19;

/// The tolerance the target boxes stand for, in delta E 2000 (ADR 0065: about 2).
pub const TOLERANCE_DE: f64 = 2.0;

impl ChartTargets {
    /// Delta E 2000 of patch `number` on colour alone: the measured patch's display light is scaled (one gain on all
    /// three channels, as an exposure change would) until its luminance is the target's, so only hue and saturation
    /// differ and an exposure change in Resolve leaves it unchanged. Exposure error is the greys' stops
    /// ([`Self::stops`]). A patch with no luminance to scale is compared as it is.
    ///
    /// This is exact for an Output that is a scaling of light (a power law or PQ after a matrix: Rec.709, DaVinci
    /// Wide Gamut, P3, Rec.2020, PQ). Through ACES 2.0 it is not, so [`Self::colour_delta_es`] undoes the exposure
    /// in scene space first; this is what it falls back to.
    pub fn colour_delta_e(&self, number: usize, measured: V3) -> f64 {
        let target = self.patches[number - 1].output;
        let light = measured.map(|c| self.render.decode(c));
        let (want, seen) = (self.luminance(target), self.luminance(measured));
        let gain = if want > 0.0 && seen > 0.0 {
            want / seen
        } else {
            1.0
        };
        delta_e_2000(self.lab(target), self.lab_of_light(light.map(|l| l * gain)))
    }

    /// The Output colour grey `number` (19 to 24) has when it is `stops` off its target, in the meaning chosen: the
    /// inverse of [`Self::stops_in`], so the band `±`[`STOPS_TOLERANCE`] is exactly where a reading stops being
    /// flagged. `None` for a patch that is not a grey or has no luminance to move.
    pub fn grey_at(&self, number: usize, stops: f64, meaning: Stops) -> Option<V3> {
        if !(FIRST_GREY..=24).contains(&number) {
            return None;
        }
        let target = self.patches[number - 1].output;
        let gain = 2f64.powf(stops);
        if meaning == Stops::Scene {
            let light = self.grey_lights[number - FIRST_GREY];
            if self.luminance(target) > 0.0 {
                return Some(self.render.output(light.map(|l| l * gain)));
            }
            return None;
        }
        // Display stops: scale the target's code until its display luminance is `gain` times the target's.
        let want = self.luminance(target) * gain;
        if self.luminance(target) <= 0.0 {
            return None;
        }
        let scaled = |k: f64| target.map(|c| c * k);
        let (mut lo, mut hi) = (0.0, 4.0);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if self.luminance(scaled(mid)) < want {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(scaled((lo + hi) / 2.0))
    }

    /// Display luminance (Y, 1.0 = 100 nit reference white) of an Output colour.
    fn luminance(&self, output: V3) -> f64 {
        let linear = output.map(|c| self.render.decode(c));
        vmul(linear, &rgb_to_xyz(&self.output_primaries))[1]
    }

    /// Exposure error of patch `number` in stops: the measured patch's display luminance against the target's,
    /// `log2(measured / target)`, negative when under. `None` when either is not above zero. On the Output's light,
    /// so a tone-mapped Output shows less than the scene's stops.
    pub fn stops(&self, number: usize, measured: V3) -> Option<f64> {
        let target = self.luminance(self.patches[number - 1].output);
        let seen = self.luminance(measured);
        (target > 0.0 && seen > 0.0).then(|| (seen / target).log2())
    }
}

/// Newton's method gives up after this many steps, and a patch whose Output code is this close to the display's
/// ceiling or floor is taken as clipped.
const INVERSE_STEPS: usize = 60;
const CLIP_MARGIN: f64 = 1e-6;

fn det3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// `a * x = b` by Cramer's rule, `None` when `a` is singular.
fn solve3(a: [[f64; 3]; 3], b: V3) -> Option<V3> {
    let det = det3(a);
    if det.abs() < 1e-14 {
        return None;
    }
    Some(std::array::from_fn(|k| {
        let mut m = a;
        for (row, value) in m.iter_mut().zip(b) {
            row[k] = value;
        }
        det3(m) / det
    }))
}

impl ChartTargets {
    /// The exposure of the chart in scene stops: the median of the greys' scene stops (a median, so a glared or
    /// damaged grey cannot move it). `None` when no grey has a scene reading, which the screen stops it falls back
    /// to are not (those are not what Resolve's Offset dials).
    pub fn chart_exposure(&self, measured: &[Option<V3>]) -> Option<f64> {
        crate::vectorscope_chart::median(
            (FIRST_GREY..=24)
                .filter_map(|n| measured.get(n - 1).copied().flatten().map(|m| (n, m)))
                .filter_map(|(n, m)| self.stops_in(n, m, Stops::Scene))
                .filter(|read| !read.fell_back)
                .map(|read| read.stops),
        )
    }

    /// The colour delta E 2000 of all 24 patches (`None` for a patch that was not measured), each on colour alone and
    /// unmoved by the chart's exposure (ADR 0065, "Colour does not move with exposure").
    ///
    /// Through ACES 2.0 a stop of exposure is not a scaling of the Output's light: its tone scale acts on lightness,
    /// its chroma compression and gamut mapping depend on lightness, so the same colour comes out less saturated
    /// brighter. Scaling the display light until its luminance matches therefore leaves the colour moving. So the
    /// exposure is undone where it was applied: the one gain on scene light the greys read
    /// ([`Self::chart_exposure`]) is divided out of each measured patch's recovered scene colour, the result goes
    /// forward through the same Output Conversion, and that is compared with the fixed target (luminance matched as
    /// before, so it stays colour only). A pure exposure change then leaves every number where it was, and a real
    /// cast still shows. Where the scene colour cannot be recovered (a patch clipped at the display's ceiling or
    /// floor, no solution found, or no grey to read the exposure from) the patch is [`Self::colour_delta_e`], the
    /// scaling of display light, which is exact for every Output that is a scaling of light.
    pub fn colour_delta_es(&self, measured: &[Option<V3>]) -> Vec<Option<f64>> {
        let exposure = self.chart_exposure(measured);
        (1..=24)
            .map(|n| {
                let m = measured.get(n - 1).copied().flatten()?;
                Some(self.colour_delta_e_at(n, m, exposure))
            })
            .collect()
    }

    /// [`Self::colour_delta_e`], with the chart's exposure (scene stops) undone in scene space first when it is known
    /// and the Output Conversion is not a scaling of light.
    pub fn colour_delta_e_at(&self, number: usize, measured: V3, exposure: Option<f64>) -> f64 {
        match exposure.and_then(|stops| self.undo_exposure(number, measured, stops)) {
            Some(undone) => self.colour_delta_e(number, undone),
            None => self.colour_delta_e(number, measured),
        }
    }

    /// The Output colour patch `number` would have if the chart were `stops` lower in scene exposure: the scene colour
    /// that gives `measured` through the Output Conversion (found by Newton's method on the forward maths, from the
    /// patch's own scene colour at that exposure, so no per-transform inverse is needed), divided by the gain, and
    /// forward again. `None` unless the Output is ACES 2.0 and the colour was recovered cleanly.
    fn undo_exposure(&self, number: usize, measured: V3, stops: f64) -> Option<V3> {
        let Render::Converted {
            encode,
            decode,
            pipeline: pipeline @ Pipeline::Aces2(_),
        } = &self.render
        else {
            return None;
        };
        if measured
            .iter()
            .any(|c| !c.is_finite() || *c >= 1.0 - CLIP_MARGIN || *c <= CLIP_MARGIN)
        {
            return None;
        }
        let gain = 2f64.powf(stops);
        let mut x = self.lights[number - 1].map(|l| encode(l * gain));
        for _ in 0..INVERSE_STEPS {
            let at = pipeline.apply(x);
            let residual = [
                at[0] - measured[0],
                at[1] - measured[1],
                at[2] - measured[2],
            ];
            if residual.iter().all(|r| r.abs() < 1e-9) {
                let scene = x.map(decode);
                return Some(pipeline.apply(scene.map(|l| encode(l / gain))));
            }
            let mut jacobian = [[0.0; 3]; 3];
            for k in 0..3 {
                let h = 1e-5;
                let (mut up, mut down) = (x, x);
                up[k] += h;
                down[k] -= h;
                let (fu, fd) = (pipeline.apply(up), pipeline.apply(down));
                for j in 0..3 {
                    jacobian[j][k] = (fu[j] - fd[j]) / (2.0 * h);
                }
            }
            let step = solve3(jacobian, residual)?;
            for k in 0..3 {
                x[k] -= step[k];
            }
            if x.iter().any(|v| !v.is_finite()) {
                return None;
            }
        }
        None
    }
}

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
        self.chroma_reach(
            self.patches[number - 1].output,
            weights,
            self.tolerance(number),
        )
    }

    /// The Output colour `dcb` and `dcr` (Cb and Cr for `weights`) away from `centre`, at the same luma.
    fn offset_rgb(centre: V3, weights: [f64; 3], dcb: f64, dcr: f64) -> V3 {
        let y = weights[0] * centre[0] + weights[1] * centre[1] + weights[2] * centre[2];
        let [cb0, cr0] = chroma(weights, centre);
        let b = y + 2.0 * (1.0 - weights[2]) * (cb0 + dcb);
        let r = y + 2.0 * (1.0 - weights[0]) * (cr0 + dcr);
        [r, (y - weights[0] * r - weights[2] * b) / weights[1], b]
    }

    /// How far, in Cb or Cr for `weights`, an Output colour can move from `centre` at the same luma, along Cb or Cr
    /// either way, before it is `delta_e` delta E 2000 away (the mean of the four ways). Lightness is held, so the
    /// answer is for the lightness of `centre`: the same Cb/Cr is a different delta E on a darker or lighter grey.
    pub fn chroma_reach(&self, centre: V3, weights: [f64; 3], delta_e: f64) -> f64 {
        let reference = self.lab(centre);
        let reach = |dcb: f64, dcr: f64| {
            let (mut lo, mut hi) = (0.0, 0.5);
            for _ in 0..30 {
                let mid = (lo + hi) / 2.0;
                let de = delta_e_2000(
                    reference,
                    self.lab(Self::offset_rgb(centre, weights, dcb * mid, dcr * mid)),
                );
                if de < delta_e {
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

    /// The inverse of [`ChartTargets::chroma_reach`]: the delta E 2000 whose reach from `centre` is `radius` (found by
    /// bisection, so the two always agree). Grows without bound with `radius`; capped at 200.
    pub fn delta_e_at_chroma(&self, centre: V3, weights: [f64; 3], radius: f64) -> f64 {
        let (mut lo, mut hi) = (0.0, 200.0);
        for _ in 0..40 {
            let mid = (lo + hi) / 2.0;
            if self.chroma_reach(centre, weights, mid) < radius {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo + hi) / 2.0
    }
}

impl Render {
    /// Output code values of linear light in the working primaries.
    fn output(&self, light: V3) -> V3 {
        match self {
            Render::Converted {
                encode, pipeline, ..
            } => pipeline.apply(light.map(encode)),
            Render::AsSent { encoding } => light.map(|l| encoding.encode(l)),
        }
    }

    fn decode(&self, code: f64) -> f64 {
        match self {
            Render::Converted { pipeline, .. } => pipeline.decode(code),
            Render::AsSent { encoding } => encoding.decode(code),
        }
    }
}

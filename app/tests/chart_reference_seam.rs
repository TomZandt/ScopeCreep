//! The chart reference's targets proven at the Feed seam (#326, spec #322, ADR 0065): a synthetic ColorChecker goes
//! in through the synthetic Feed writer with a Colour Setup, the app's Feed monitor hands it to the GPU as the app
//! does, the Output Conversion makes the picture, and the test reads the picture back, averages the middle 60 % of
//! each patch as the Vectorscope's chart mode will, and compares it with the targets. The chart comes from #52's
//! `ColorChecker` and the exposure and cast are applied to its linear light, so the expected side is not the
//! module's own route. Needs a GPU.
mod common;
use common::Rig;
use scopecreep::chart_reference::{ChartTargets, Edition, reference_patches};
use scopecreep::colour_setup::ColourSetup;
use scopecreep::measurement::LumaWeights;
use scopecreep::output_conversion::{self, OutputConversion};
use scopecreep::vectorscope::chroma;
use scopecreep_accuracy::colorchecker::{ColorChecker, Frame, TimelineSpace};
use scopecreep_accuracy::colour::{AP1, DWG, REC709, V3};
use scopecreep_accuracy::transfer;

const WIDTH: u32 = 600;
const HEIGHT: u32 = 400;

struct Bench {
    rig: Rig,
    conversion: OutputConversion,
}

fn poll(rig: &mut Rig, conversion: &mut OutputConversion) {
    rig.poll(|encoder, gpu_frame| {
        conversion
            .convert(encoder, gpu_frame)
            .expect("GPU memory for the converted picture");
    });
    let setup = rig.monitor.status().colour_setup().map(|c| c.setup);
    conversion.follow(setup.as_ref(), rig.uploader.frame(), |_, _| {});
}

impl Bench {
    fn new(name: &str, colour_setup: &str) -> Bench {
        let mut rig = Rig::with_colour_setup(name, Some(colour_setup));
        let mut conversion = OutputConversion::new(&rig.device, &rig.queue);
        poll(&mut rig, &mut conversion);
        Bench { rig, conversion }
    }

    /// Resolve plays one frame and the app has a moment to take it.
    fn play(&mut self, pixels: &[f32]) {
        let conversion = &mut self.conversion;
        self.rig
            .play(WIDTH, HEIGHT, pixels, |rig| poll(rig, conversion));
    }

    /// The Colour Setup and the luma weights the app measures with.
    fn setup_and_weights(&self) -> (ColourSetup, [f64; 3]) {
        let known = self.rig.monitor.status().colour_setup();
        let weights =
            output_conversion::measurement(known.clone(), LumaWeights::FromPrimaries).weights();
        (known.unwrap().setup, weights)
    }

    /// The mean Output code values of each patch's middle 60 %, from the picture the app shows.
    fn measured_patches(&self) -> Vec<V3> {
        let shown = self
            .conversion
            .read_shown(self.rig.uploader.frame().expect("a frame was shown"));
        let layout = ColorChecker::new(TimelineSpace::AcesCg).frame(WIDTH, HEIGHT);
        (1..=24)
            .map(|n| {
                let r = layout.patch_rect(n);
                let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
                let (x0, x1) = (r.x0 + w / 5, r.x1 - w / 5);
                let (y0, y1) = (r.y0 + h / 5, r.y1 - h / 5);
                let mut sum = [0.0f64; 3];
                for y in y0..y1 {
                    for x in x0..x1 {
                        let p = shown[(y * WIDTH + x) as usize];
                        for c in 0..3 {
                            sum[c] += p[c] as f64;
                        }
                    }
                }
                let count = ((x1 - x0) * (y1 - y0)) as f64;
                sum.map(|s| s / count)
            })
            .collect()
    }
}

/// A chart picture whose patches are `lights` (linear, in the Timeline Colour Space's primaries) encoded by
/// `encode`, laid out as #52's chart (RGBA, bottom row first).
fn chart_frame(lights: &[V3], encode: impl Fn(f64) -> f64) -> Vec<f32> {
    let layout: Frame = ColorChecker::new(TimelineSpace::AcesCg).frame(WIDTH, HEIGHT);
    let mut pixels = vec![0.0f32; (WIDTH * HEIGHT * 4) as usize];
    for px in pixels.as_chunks_mut::<4>().0 {
        *px = [
            encode(0.0) as f32,
            encode(0.0) as f32,
            encode(0.0) as f32,
            1.0,
        ];
    }
    for (i, light) in lights.iter().enumerate() {
        let r = layout.patch_rect(i + 1);
        for y in r.y0..r.y1 {
            let row = HEIGHT - 1 - y;
            for x in r.x0..r.x1 {
                let at = ((row * WIDTH + x) * 4) as usize;
                for c in 0..3 {
                    pixels[at + c] = encode(light[c]) as f32;
                }
            }
        }
    }
    pixels
}

const REC709_YRGB: &str = "science=yrgb\ntimeline=Rec.709 Gamma 2.4\noutput=Rec.709 Gamma 2.4\n";
const DWG_REC709: &str =
    "science=rcm\ntimeline=DaVinci WG/Intermediate\noutput=Rec.709 Gamma 2.4\n";
const DWG_PQ: &str = "science=rcm\ntimeline=DaVinci WG/Intermediate\noutput=Rec.2100 ST2084\n";
const DWG_TONE_MAPPED: &str = "science=rcm\ntimeline=DaVinci WG/Intermediate\noutput=Rec.709 Gamma 2.4\ntone_mapping=Luminance Mapping\n";
const ACES_REC709: &str =
    "science=aces\ntimeline=ACEScct\noutput=Rec.709 BT.1886\naces_version=2.0\n";
const ACES_PQ: &str =
    "science=aces\ntimeline=ACEScct\noutput=Rec.2100 ST2084 (1000 nit)\naces_version=2.0\n";

/// Plays a chart of `edition` in `setup` at `stops` over true reflectance with `cast` on its linear light and
/// returns the worst delta E of the 24 patches against the fixed targets, and the
/// worst Cb/Cr distance, with the delta E of each patch.
fn read_chart(
    name: &str,
    setup: &str,
    space: TimelineSpace,
    edition: Edition,
    stops: f64,
    cast: [f64; 3],
) -> (Vec<f64>, f64, ChartTargets) {
    let mut b = Bench::new(name, setup);
    let (primaries, encode): (_, fn(f64) -> f64) = match space {
        TimelineSpace::AcesCct => (AP1, transfer::acescct_encode),
        TimelineSpace::DavinciIntermediate => (DWG, transfer::di_encode),
        _ => (REC709, |l| l.signum() * l.abs().powf(1.0 / 2.4)),
    };
    let gain = 2f64.powf(stops);
    let lights: Vec<V3> = reference_patches(edition)
        .iter()
        .map(|p| {
            let l = p.linear(&primaries);
            [0, 1, 2].map(|c| l[c] * gain * cast[c])
        })
        .collect();
    b.play(&chart_frame(&lights, encode));
    let (colour_setup, weights) = b.setup_and_weights();
    let measured = b.measured_patches();
    let targets = ChartTargets::render(edition, Some(&colour_setup), weights)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let errors = (1..=24)
        .map(|n| targets.delta_e(n, measured[n - 1]))
        .collect();
    let off = measured
        .iter()
        .zip(&targets.patches)
        .map(|(m, t)| {
            let [cb, cr] = chroma(weights, *m);
            (cb - t.cb).hypot(cr - t.cr)
        })
        .fold(0.0, f64::max);
    (errors, off, targets)
}

fn assert_on_target(name: &str, setup: &str, space: TimelineSpace, edition: Edition, stops: f64) {
    let (errors, off, targets) = read_chart(name, setup, space, edition, stops, [1.0; 3]);
    for (i, de) in errors.iter().enumerate() {
        assert!(
            *de < 0.02,
            "{name} at {stops} stops, patch {} {}: delta E {de:.3}",
            i + 1,
            targets.patches[i].name
        );
    }
    // The Vectorscope's own plot: every cluster sits on its target's Cb/Cr to a fifth of a percent.
    assert!(off < 2e-3, "{name} at {stops} stops: Cb/Cr off by {off:.5}");
}

#[test]
fn a_chart_reads_delta_e_about_zero_in_rec709() {
    assert_on_target(
        "cr-709",
        REC709_YRGB,
        TimelineSpace::Rec709Gamma24,
        Edition::Classic,
        0.0,
    );
}

#[test]
fn a_chart_reads_delta_e_about_zero_from_davinci_wide_gamut_to_rec2100_pq() {
    assert_on_target(
        "cr-pq",
        DWG_PQ,
        TimelineSpace::DavinciIntermediate,
        Edition::Classic,
        0.0,
    );
}

#[test]
fn a_chart_reads_delta_e_about_zero_from_aces_2_to_rec709() {
    assert_on_target(
        "cr-aces",
        ACES_REC709,
        TimelineSpace::AcesCct,
        Edition::Classic,
        0.0,
    );
}

#[test]
fn a_chart_reads_delta_e_about_zero_from_aces_2_to_rec2100_pq() {
    assert_on_target(
        "cr-aces-pq",
        ACES_PQ,
        TimelineSpace::AcesCct,
        Edition::Classic,
        0.0,
    );
}

#[test]
fn a_stop_of_exposure_in_an_aces_2_project_leaves_the_colour_numbers_where_they_were() {
    // The user's run (#338): ACES 2.0, ACEScct timeline, Output Rec.709, +1 stop of Offset moved the overall Colour
    // readout from 1.0 to 2.9 while the scene stops read +1.0. Here the GPU's picture of a chart with a small cast
    // at -1, 0 and +1 stops: every colour number within 0.3 delta E of its value at 0 stops (the GPU's f32
    // conversion against the f64 maths), and the median of the 18 colours too.
    let read = |stops: f64| -> (Vec<Option<f64>>, ChartTargets) {
        let mut b = Bench::new("cr-aces-exposure", ACES_REC709);
        let cast = [1.03, 1.0, 0.985];
        let gain = 2f64.powf(stops);
        let lights: Vec<V3> = reference_patches(Edition::Classic)
            .iter()
            .map(|p| {
                let l = p.linear(&AP1);
                [0, 1, 2].map(|c| l[c] * gain * cast[c])
            })
            .collect();
        b.play(&chart_frame(&lights, transfer::acescct_encode));
        let (setup, weights) = b.setup_and_weights();
        let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        let measured: Vec<Option<V3>> = b.measured_patches().into_iter().map(Some).collect();
        (targets.colour_delta_es(&measured), targets)
    };
    let median = |v: &[Option<f64>]| {
        let mut m: Vec<f64> = v[..18].iter().flatten().copied().collect();
        m.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (m[8] + m[9]) / 2.0
    };
    let (base, _) = read(0.0);
    for stops in [-1.0, 1.0] {
        let (moved, _) = read(stops);
        for n in 0..24 {
            let (a, c) = (base[n].unwrap(), moved[n].unwrap());
            assert!(
                (a - c).abs() < 0.3,
                "{stops} stops, patch {}: {c:.3} vs {a:.3}",
                n + 1
            );
        }
        assert!(
            (median(&base) - median(&moved)).abs() < 0.3,
            "{stops} stops: median {:.3} vs {:.3}",
            median(&moved),
            median(&base)
        );
    }
}

#[test]
fn a_tone_mapped_davinci_setup_gets_targets_too() {
    assert_on_target(
        "cr-tone",
        DWG_TONE_MAPPED,
        TimelineSpace::DavinciIntermediate,
        Edition::Classic,
        0.0,
    );
}

#[test]
fn a_chart_at_the_wrong_exposure_is_off_the_fixed_targets() {
    for (name, setup, space) in [
        ("cr-wx-709", DWG_REC709, TimelineSpace::DavinciIntermediate),
        ("cr-wx-aces", ACES_REC709, TimelineSpace::AcesCct),
        ("cr-wx-pq", DWG_PQ, TimelineSpace::DavinciIntermediate),
    ] {
        for stops in [-1.5, 0.8] {
            let (errors, off, _) = read_chart(
                &format!("{name}{stops}"),
                setup,
                space,
                Edition::Classic,
                stops,
                [1.0; 3],
            );
            let worst = errors.iter().cloned().fold(0.0, f64::max);
            assert!(
                worst > 3.0,
                "{name} at {stops} stops: worst delta E {worst}"
            );
            assert!(off > 5e-3, "{name} at {stops} stops: Cb/Cr off by {off:.5}");
        }
    }
}

#[test]
fn a_legacy_chart_lands_on_legacy_targets_and_is_told_from_classic() {
    assert_on_target(
        "cr-legacy",
        DWG_REC709,
        TimelineSpace::DavinciIntermediate,
        Edition::Legacy,
        0.0,
    );
    // The same Legacy chart against Classic targets reads the editions' difference (research note: delta E 2000
    // 0.18 to 1.95 on the Lab values; the Output moves it a little).
    let mut b = Bench::new("cr-legacy-vs-classic", DWG_REC709);
    let lights: Vec<V3> = reference_patches(Edition::Legacy)
        .iter()
        .map(|p| p.linear(&DWG))
        .collect();
    b.play(&chart_frame(&lights, transfer::di_encode));
    let (setup, weights) = b.setup_and_weights();
    let measured = b.measured_patches();
    let classic = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
    let errors: Vec<f64> = (1..=24)
        .map(|n| classic.delta_e(n, measured[n - 1]))
        .collect();
    let worst = errors.iter().cloned().fold(0.0, f64::max);
    assert!(worst > 1.0 && worst < 4.0, "{errors:?}");
}

#[test]
fn a_chart_with_a_cast_reads_the_delta_e_the_f64_maths_expects() {
    // 10 % more red in linear light, DaVinci Wide Gamut to Rec.709. The expected delta E per patch is the same
    // chart through the f64 published maths (the accuracy suite's pipeline) against the same targets; the GPU
    // Output Conversion is exact to about 1e-4, so the two agree to a couple of hundredths of a delta E.
    let cast = [1.1, 1.0, 1.0];
    let (errors, _, targets) = read_chart(
        "cr-cast",
        DWG_REC709,
        TimelineSpace::DavinciIntermediate,
        Edition::Classic,
        0.0,
        cast,
    );
    let setup = ColourSetup::from_feed(&scopecreep_feed::SentColourSetup::new(
        scopecreep_feed::Provenance::Manual,
        DWG_REC709,
    ))
    .unwrap();
    let method = output_conversion::Plan::for_setup(Some(&setup))
        .method()
        .unwrap();
    for (i, p) in reference_patches(Edition::Classic).iter().enumerate() {
        let l = p.linear(&DWG);
        let coded = [0, 1, 2].map(|c| transfer::di_encode(l[c] * cast[c]));
        let expected = targets.delta_e(i + 1, method.reference().apply(coded));
        assert!(
            (errors[i] - expected).abs() < 0.02,
            "patch {}: GPU {:.3}, f64 {expected:.3}",
            i + 1,
            errors[i]
        );
    }
    // A real cast is a real error: red 10 % up is seen by delta E on the bright neutrals.
    assert!(errors[18] > 3.0, "white: {}", errors[18]);
}

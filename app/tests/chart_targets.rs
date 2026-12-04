//! The colour-managed targets of the chart reference (#326, spec #322, ADR 0065), pure maths: for every Colour
//! Setup the app converts, a chart of any exposure lands on its targets, a cast reads the delta E it should, and
//! the targets are what ADR 0065 says (scene-referred, unclipped, neutral 5 anchored, through the same Output
//! Conversion). The expected values come from the research note's tables, from a stdlib Python re-derivation of the
//! cast case and from #52's chart code, never from `chart_reference` itself. The GPU side is
//! `chart_reference_seam.rs`.
mod chart_tables;
use chart_tables::CLASSIC;
use scopecreep::chart_reference::{ChartError, ChartTargets, Edition, reference_patches};
use scopecreep::colour_setup::{ColourSetup, KnownColourSetup, Provenance, Science};
use scopecreep::measurement::LumaWeights;
use scopecreep::output_conversion::{Method, Plan, measurement};
use scopecreep::vectorscope::chroma;
use scopecreep_accuracy::colorchecker::{ColorChecker, TimelineSpace};
use scopecreep_accuracy::colour::REC709;
use scopecreep_accuracy::transfer;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

fn setup(
    science: Science,
    timeline: &str,
    output: &str,
    tone: Option<&str>,
    aces: Option<&str>,
) -> ColourSetup {
    ColourSetup::new(
        Some(science),
        timeline.into(),
        output.into(),
        tone.map(String::from),
        None,
        aces.map(String::from),
        None,
    )
}

/// The luma weights the Vectorscope measures with for this Colour Setup.
fn weights_of(setup: &ColourSetup) -> [f64; 3] {
    let known = KnownColourSetup {
        setup: setup.clone(),
        provenance: Provenance::Manual,
    };
    measurement(Some(known), LumaWeights::FromPrimaries).weights()
}

fn rec709_yrgb() -> ColourSetup {
    setup(
        Science::Yrgb,
        "Rec.709 Gamma 2.4",
        "Rec.709 Gamma 2.4",
        None,
        None,
    )
}

/// The Colour Setups the app converts, each with the Timeline Colour Space a chart is built in for it.
fn setups() -> Vec<(&'static str, ColourSetup, TimelineSpace)> {
    let dwg = "DaVinci WG/Intermediate";
    let managed = Science::ColourManaged;
    let di = TimelineSpace::DavinciIntermediate;
    let cct = TimelineSpace::AcesCct;
    vec![
        ("Rec.709 YRGB", rec709_yrgb(), TimelineSpace::Rec709Gamma24),
        (
            "DWG to Rec.709",
            setup(managed.clone(), dwg, "Rec.709 Gamma 2.4", None, None),
            di,
        ),
        (
            "DWG to P3-D65",
            setup(managed.clone(), dwg, "P3-D65", None, None),
            di,
        ),
        (
            "DWG to Rec.2100 PQ",
            setup(managed.clone(), dwg, "Rec.2100 ST2084", None, None),
            di,
        ),
        (
            "DWG to Rec.2020",
            setup(managed.clone(), dwg, "Rec.2020 Gamma 2.4", None, None),
            di,
        ),
        (
            "DWG to Rec.709 with tone mapping",
            setup(
                managed,
                dwg,
                "Rec.709 Gamma 2.4",
                Some("Luminance Mapping"),
                None,
            ),
            di,
        ),
        (
            "ACES 2.0 to Rec.709",
            setup(
                Science::Aces,
                "ACEScct",
                "Rec.709 BT.1886",
                None,
                Some("2.0"),
            ),
            cct,
        ),
        (
            "ACES (version assumed) to Rec.709",
            setup(Science::Aces, "ACEScct", "Rec.709 BT.1886", None, None),
            cct,
        ),
        (
            "ACES 2.0 to P3-D65",
            setup(Science::Aces, "ACEScct", "P3-D65", None, Some("2.0")),
            cct,
        ),
        (
            "ACES 2.0 to Rec.2100 PQ 1000",
            setup(
                Science::Aces,
                "ACEScct",
                "Rec.2100 ST2084 (1000 nit)",
                None,
                Some("2.0"),
            ),
            cct,
        ),
    ]
}

/// The Output code values of each Classic patch when Resolve plays the chart `stops` over true reflectance with
/// `cast` per channel on the linear light, by the f64 maths of the accuracy suite. A different route from the
/// module's: the chart is #52's `ColorChecker`, the conversion is the Colour Setup's plan.
fn measured_chart(
    setup: &ColourSetup,
    space: TimelineSpace,
    stops: f64,
    cast: [f64; 3],
) -> Vec<[f64; 3]> {
    let plan = Plan::for_setup(Some(setup));
    let gain = 2f64.powf(stops);
    ColorChecker::new(space)
        .patches()
        .iter()
        .map(|p| match plan.method() {
            Some(method) if method != Method::Unchanged => {
                // Linear light in the Timeline Colour Space's primaries, encoded as the Sender's frame is.
                let encode = |l: f64| match space {
                    TimelineSpace::AcesCct => transfer::acescct_encode(l),
                    _ => transfer::di_encode(l),
                };
                let coded = [0, 1, 2].map(|c| encode(p.linear[c] * gain * cast[c]));
                method.reference().apply(coded)
            }
            _ => [0, 1, 2].map(|c| {
                let l = p.rec709_linear[c] * gain * cast[c];
                l.signum() * l.abs().powf(1.0 / 2.4)
            }),
        })
        .collect()
}

fn luma(weights: [f64; 3], rgb: [f64; 3]) -> f64 {
    weights[0] * rgb[0] + weights[1] * rgb[1] + weights[2] * rgb[2]
}

#[test]
fn a_chart_at_any_exposure_lands_on_its_targets_in_every_colour_setup() {
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        for stops in [-2.0, -0.4, 0.0, 0.7, 1.5] {
            let picture = measured_chart(&setup, space, stops, [1.0; 3]);
            let targets = ChartTargets::render(
                Edition::Classic,
                Some(&setup),
                weights,
                luma(weights, picture[21]),
            )
            .unwrap_or_else(|e| panic!("{name} at {stops} stops: {e:?}"));
            for (p, target) in picture.iter().zip(&targets.patches) {
                let de = targets.delta_e(target.number, *p);
                assert!(
                    de < 0.01,
                    "{name} at {stops} stops, patch {} {}: delta E {de:.4}",
                    target.number,
                    target.name
                );
            }
        }
    }
}

#[test]
fn neutral_5_renders_to_the_measured_luma_and_the_fit_reports_its_stops() {
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    // True reflectance through Gamma 2.4, from the research note's linear Rec.709 for patch 22.
    let true_reflectance = luma(weights, CLASSIC[21].linear.map(|l| l.powf(1.0 / 2.4)));
    let at_true =
        ChartTargets::render(Edition::Classic, Some(&setup), weights, true_reflectance).unwrap();
    assert!(
        close(at_true.exposure_stops, 0.0, 2e-3),
        "{}",
        at_true.exposure_stops
    );
    // One stop up: twice the linear light.
    let up = luma(
        weights,
        CLASSIC[21].linear.map(|l| (2.0 * l).powf(1.0 / 2.4)),
    );
    let one_up = ChartTargets::render(Edition::Classic, Some(&setup), weights, up).unwrap();
    assert!(
        close(one_up.exposure_stops, 1.0, 2e-3),
        "{}",
        one_up.exposure_stops
    );
    for t in [&at_true, &one_up] {
        let want = if std::ptr::eq(t, &at_true) {
            true_reflectance
        } else {
            up
        };
        assert!(close(luma(weights, t.patches[21].output), want, 1e-9));
    }
    // Patch 1's Cb/Cr at true reflectance: the research note's linear Rec.709, through Gamma 2.4.
    let rgb = CLASSIC[0].linear.map(|l| l.powf(1.0 / 2.4));
    let want = chroma(weights, rgb);
    let got = &at_true.patches[0];
    assert!(
        close(got.cb, want[0], 1e-3) && close(got.cr, want[1], 1e-3),
        "({}, {}) is not {want:?}",
        got.cb,
        got.cr
    );
}

#[test]
fn the_targets_are_not_clipped_so_cyan_keeps_its_negative_red() {
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let t = ChartTargets::render(Edition::Classic, Some(&setup), weights, 0.5).unwrap();
    assert_eq!(t.patches[17].name, "cyan");
    assert!(t.patches[17].output[0] < 0.0, "{:?}", t.patches[17].output);
    // And the same light in Rec.2020 or P3 is inside the gamut: nothing negative.
    let wide = setup_dwg_to("Rec.2020 Gamma 2.4");
    let t = ChartTargets::render(Edition::Classic, Some(&wide), weights_of(&wide), 0.5).unwrap();
    assert!(t.patches[17].output.iter().all(|c| *c > 0.0));
}

fn setup_dwg_to(output: &str) -> ColourSetup {
    setup(
        Science::ColourManaged,
        "DaVinci WG/Intermediate",
        output,
        None,
        None,
    )
}

#[test]
fn a_chart_with_a_cast_reads_the_expected_delta_e_per_patch() {
    // A warm cast: 10 % more red in linear light, a Classic chart, Rec.709 Gamma 2.4 in and out. The per-patch
    // delta E 2000 is re-derived in an independent stdlib Python script (own Lab, Bradford, matrices and
    // CIEDE2000; Lab of an Output colour taken with the Output's white at Y = 1), neutral 5 anchored.
    const EXPECTED: [f64; 24] = [
        1.6035, 1.8950, 1.3560, 1.3790, 1.7948, 0.6508, 1.7803, 0.7258, 1.4468, 1.1150, 1.4758,
        2.3939, 0.3936, 0.5287, 1.2766, 2.4985, 1.5146, 0.6202, 5.1138, 4.4176, 3.8110, 3.0266,
        2.4026, 1.6772,
    ];
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let picture = measured_chart(&setup, TimelineSpace::Rec709Gamma24, 0.0, [1.1, 1.0, 1.0]);
    let targets = ChartTargets::render(
        Edition::Classic,
        Some(&setup),
        weights,
        luma(weights, picture[21]),
    )
    .unwrap();
    for (i, want) in EXPECTED.iter().enumerate() {
        let got = targets.delta_e(i + 1, picture[i]);
        assert!(
            close(got, *want, 2e-3),
            "patch {}: delta E {got:.4} is not {want}",
            i + 1
        );
    }
}

#[test]
fn a_legacy_chart_read_against_classic_targets_shows_the_difference_between_the_editions() {
    // Same scene lit with the Legacy data; Classic targets: each patch is off by about the editions' delta E
    // 2000 (0.18 to 1.95), a little more or less where exposure anchoring and the Output re-weigh it.
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let legacy: Vec<[f64; 3]> = reference_patches(Edition::Legacy)
        .iter()
        .map(|p| {
            p.linear(&REC709)
                .map(|l| l.signum() * l.abs().powf(1.0 / 2.4))
        })
        .collect();
    let classic = ChartTargets::render(
        Edition::Classic,
        Some(&setup),
        weights,
        luma(weights, legacy[21]),
    )
    .unwrap();
    let legacy_targets = ChartTargets::render(
        Edition::Legacy,
        Some(&setup),
        weights,
        luma(weights, legacy[21]),
    )
    .unwrap();
    let mut worst = 0.0f64;
    for (i, p) in legacy.iter().enumerate() {
        assert!(legacy_targets.delta_e(i + 1, *p) < 1e-6, "patch {}", i + 1);
        let de = classic.delta_e(i + 1, *p);
        assert!(de < 4.0, "patch {}: {de}", i + 1);
        worst = worst.max(de);
    }
    assert!(worst > 1.0, "the editions should be told apart: {worst}");
}

#[test]
fn a_colour_setup_with_no_conversion_has_no_targets_and_says_why() {
    let aces1 = setup(
        Science::Aces,
        "ACEScct",
        "Rec.709 BT.1886",
        None,
        Some("1.3"),
    );
    match ChartTargets::render(Edition::Classic, Some(&aces1), weights_of(&aces1), 0.5) {
        Err(ChartError::Unsupported(why)) => assert!(why.contains("1.3"), "{why}"),
        other => panic!("{other:?}"),
    }
    let hlg = setup(Science::Yrgb, "Rec.2100 HLG", "Rec.2100 HLG", None, None);
    assert!(matches!(
        ChartTargets::render(Edition::Classic, Some(&hlg), weights_of(&hlg), 0.5),
        Err(ChartError::Unsupported(_))
    ));
}

#[test]
fn a_neutral_5_luma_the_output_cannot_show_is_an_error_not_a_guess() {
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    for luma in [0.0, -0.1, 1.2, f64::NAN] {
        assert_eq!(
            ChartTargets::render(Edition::Classic, Some(&setup), weights, luma).err(),
            Some(ChartError::ExposureOutOfRange),
            "{luma}"
        );
    }
}

#[test]
fn an_unknown_colour_setup_assumes_rec709_gamma_24_like_the_waveform_does() {
    let weights = weights_of(&rec709_yrgb());
    let t = ChartTargets::render(Edition::Classic, None, weights, 0.5).unwrap();
    assert_eq!(t.plan, Plan::Unknown);
    let reference =
        ChartTargets::render(Edition::Classic, Some(&rec709_yrgb()), weights, 0.5).unwrap();
    for (a, b) in t.patches.iter().zip(&reference.patches) {
        assert!(close(a.cb, b.cb, 1e-3) && close(a.cr, b.cr, 1e-3));
    }
}

#[test]
fn a_target_box_reaches_about_two_delta_e_and_is_never_tighter_than_the_editions_differ() {
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights, 0.5).unwrap();
    for n in 1..=24 {
        let t = &targets.patches[n - 1];
        // Independent of box_half: step the colour along Cb at the same luma and read the delta E.
        let half = targets.box_half(n, weights);
        let y = weights[0] * t.output[0] + weights[1] * t.output[1] + weights[2] * t.output[2];
        let step = |d: f64| {
            let b = t.output[2] + 2.0 * (1.0 - weights[2]) * d;
            let g = t.output[1] - (weights[2] * (b - t.output[2])) / weights[1];
            let moved = [t.output[0], g, b];
            let y2 = weights[0] * moved[0] + weights[1] * moved[1] + weights[2] * moved[2];
            assert!((y - y2).abs() < 1e-9);
            targets.delta_e(n, moved)
        };
        let tolerance = targets.tolerance(n);
        let de = (step(half) + step(-half)) / 2.0;
        assert!(
            half > 0.0 && de > tolerance * 0.5 && de < tolerance * 2.0,
            "patch {n}: half {half}, delta E {de}"
        );
        assert!(tolerance >= 2.0);
    }
}

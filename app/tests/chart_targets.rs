//! The colour-managed targets of the chart reference (#326, spec #322, ADR 0065), pure maths: for every Colour
//! Setup the app converts, a chart at the nominal exposure lands on its targets, a chart at another exposure does
//! not (the targets are fixed), a cast reads the delta E it should, and the targets are what ADR 0065 says
//! (scene-referred, unclipped, at true reflectance, through the same Output Conversion). The expected values come from the research note's tables, from a stdlib Python re-derivation of the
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
fn a_chart_at_the_nominal_exposure_lands_on_its_targets_in_every_colour_setup() {
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        let picture = measured_chart(&setup, space, 0.0, [1.0; 3]);
        let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        for (p, target) in picture.iter().zip(&targets.patches) {
            let de = targets.delta_e(target.number, *p);
            assert!(
                de < 0.01,
                "{name}, patch {} {}: delta E {de:.4}",
                target.number,
                target.name
            );
        }
    }
}

#[test]
fn the_targets_are_fixed_and_a_change_of_exposure_moves_the_chart_off_them() {
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        // Made twice, they are the same: nothing that was measured goes into them.
        let a = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        let b = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        assert_eq!(a.patches, b.patches, "{name}");
        // A chart a stop over, or under, is off its targets: the exposure error shows in delta E and in Cb/Cr.
        for stops in [-1.0, 1.0] {
            let picture = measured_chart(&setup, space, stops, [1.0; 3]);
            let worst = (1..=24)
                .map(|n| a.delta_e(n, picture[n - 1]))
                .fold(0.0, f64::max);
            assert!(
                worst > 5.0,
                "{name} at {stops} stops: worst delta E {worst}"
            );
            let moved = (0..24)
                .filter(|i| {
                    let [cb, cr] = chroma(weights, picture[*i]);
                    (cb - a.patches[*i].cb).hypot(cr - a.patches[*i].cr) > 1e-3
                })
                .count();
            assert!(moved >= 12, "{name} at {stops} stops: {moved} dots moved");
        }
    }
}

#[test]
fn neutral_5_is_at_its_reference_luma_with_no_exposure_applied() {
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let t = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
    // True reflectance through Gamma 2.4, from the research note's linear Rec.709 for patch 22.
    let true_reflectance = luma(weights, CLASSIC[21].linear.map(|l| l.powf(1.0 / 2.4)));
    assert!(close(
        luma(weights, t.patches[21].output),
        true_reflectance,
        1e-3
    ));
    // Patch 1's Cb/Cr at true reflectance: the research note's linear Rec.709, through Gamma 2.4.
    let rgb = CLASSIC[0].linear.map(|l| l.powf(1.0 / 2.4));
    let want = chroma(weights, rgb);
    let got = &t.patches[0];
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
    let t = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
    assert_eq!(t.patches[17].name, "cyan");
    assert!(t.patches[17].output[0] < 0.0, "{:?}", t.patches[17].output);
    // And the same light in Rec.2020 or P3 is inside the gamut: nothing negative.
    let wide = setup_dwg_to("Rec.2020 Gamma 2.4");
    let t = ChartTargets::render(Edition::Classic, Some(&wide), weights_of(&wide)).unwrap();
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
    // CIEDE2000; Lab of an Output colour taken with the Output's white at Y = 1).
    const EXPECTED: [f64; 24] = [
        1.7428, 2.0901, 1.3223, 1.3878, 1.8302, 0.4953, 2.0415, 0.6587, 1.8312, 1.1934, 1.4987,
        2.5276, 0.3025, 0.3355, 1.6210, 2.5805, 1.8322, 0.3351, 5.1255, 4.4358, 3.8309, 3.0611,
        2.4156, 1.6870,
    ];
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let picture = measured_chart(&setup, TimelineSpace::Rec709Gamma24, 0.0, [1.1, 1.0, 1.0]);
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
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
fn colour_is_read_with_lightness_removed_and_the_greys_also_read_exposure_in_stops() {
    // The same warm cast: every patch's colour delta E with its luminance scaled to its target's (the greys'
    // is the white-balance cast check), and the greys' exposure error in stops (log2 of measured over target
    // luminance). Re-derived in the same independent stdlib Python script.
    const COLOUR: [f64; 24] = [
        1.5249, 1.8106, 1.3206, 1.3694, 1.7871, 0.5017, 1.5688, 0.6705, 0.9268, 1.0860, 1.4643,
        2.3309, 0.3139, 0.3323, 0.5954, 2.4758, 1.2100, 0.3340, 5.0801, 4.3885, 3.7858, 3.0067,
        2.3864, 1.6659,
    ];
    const STOPS: [f64; 6] = [0.0303, 0.0301, 0.0298, 0.0303, 0.0296, 0.0302];
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
    let picture = measured_chart(&setup, TimelineSpace::Rec709Gamma24, 0.0, [1.1, 1.0, 1.0]);
    for (i, want) in COLOUR.iter().enumerate() {
        let got = targets.colour_delta_e(i + 1, picture[i]);
        assert!(
            close(got, *want, 2e-3),
            "patch {}: {got:.4} is not {want}",
            i + 1
        );
    }
    for (i, want) in STOPS.iter().enumerate() {
        let got = targets.stops(19 + i, picture[18 + i]).unwrap();
        assert!(
            close(got, *want, 2e-3),
            "patch {}: {got:.4} is not {want}",
            19 + i
        );
    }
}

#[test]
fn an_exposure_change_leaves_every_colour_number_alone_and_moves_the_stops() {
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        // Cast on the chart, so the colour numbers are not all zero; then the same chart at other exposures.
        let base = measured_chart(&setup, space, 0.0, [1.1, 1.0, 0.95]);
        let colour: Vec<f64> = (1..=24)
            .map(|n| targets.colour_delta_e(n, base[n - 1]))
            .collect();
        assert!(colour.iter().any(|c| *c > 0.5), "{name}");
        // A tone mapping or ACES rendering is not a scaling of the light, so its colour moves a little with
        // exposure by design; every other Output is exact.
        let exact = !(name.contains("ACES") || name.contains("tone mapping"));
        for stops in [-1.0, -0.4, 0.5] {
            let moved = measured_chart(&setup, space, stops, [1.1, 1.0, 0.95]);
            for n in 1..=24 {
                let got = targets.colour_delta_e(n, moved[n - 1]);
                if exact {
                    assert!(
                        close(got, colour[n - 1], 0.02),
                        "{name} at {stops} stops, patch {n}: {got:.4} vs {:.4}",
                        colour[n - 1]
                    );
                }
            }
            for n in 19..=24 {
                let before = targets.stops(n, base[n - 1]).unwrap();
                let change = targets.stops(n, moved[n - 1]).unwrap() - before;
                if exact {
                    assert!(
                        close(change, stops, 0.01),
                        "{name} patch {n}: {change} vs {stops}"
                    );
                } else {
                    assert!(
                        change * stops > 0.0,
                        "{name} patch {n}: {change} for {stops}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_legacy_chart_read_against_classic_targets_shows_the_difference_between_the_editions() {
    // Same scene lit with the Legacy data; Classic targets: each patch is off by about the editions' delta E
    // 2000 (0.18 to 1.95), a little more or less where the Output re-weighs it.
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let legacy: Vec<[f64; 3]> = reference_patches(Edition::Legacy)
        .iter()
        .map(|p| {
            p.linear(&REC709)
                .map(|l| l.signum() * l.abs().powf(1.0 / 2.4))
        })
        .collect();
    let classic = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
    let legacy_targets = ChartTargets::render(Edition::Legacy, Some(&setup), weights).unwrap();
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
    match ChartTargets::render(Edition::Classic, Some(&aces1), weights_of(&aces1)) {
        Err(ChartError::Unsupported(why)) => assert!(why.contains("1.3"), "{why}"),
        other => panic!("{other:?}"),
    }
    let hlg = setup(Science::Yrgb, "Rec.2100 HLG", "Rec.2100 HLG", None, None);
    assert!(matches!(
        ChartTargets::render(Edition::Classic, Some(&hlg), weights_of(&hlg)),
        Err(ChartError::Unsupported(_))
    ));
}

#[test]
fn an_unknown_colour_setup_assumes_rec709_gamma_24_like_the_waveform_does() {
    let weights = weights_of(&rec709_yrgb());
    let t = ChartTargets::render(Edition::Classic, None, weights).unwrap();
    assert_eq!(t.plan, Plan::Unknown);
    let reference = ChartTargets::render(Edition::Classic, Some(&rec709_yrgb()), weights).unwrap();
    for (a, b) in t.patches.iter().zip(&reference.patches) {
        assert!(close(a.cb, b.cb, 1e-3) && close(a.cr, b.cr, 1e-3));
    }
}

#[test]
fn a_target_box_reaches_about_two_delta_e_and_is_never_tighter_than_the_editions_differ() {
    let setup = rec709_yrgb();
    let weights = weights_of(&setup);
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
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

#[test]
fn scene_stops_are_the_exposure_change_and_display_stops_are_not_through_a_tone_curve() {
    use scopecreep::chart_reference::Stops;
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        // The others scale the light at these levels: the two meanings agree. ACES applies a tone scale and compresses.
        let scales_light = !name.contains("ACES");
        for applied in [-2.0, -1.0, -0.5, 0.5, 1.0] {
            let picture = measured_chart(&setup, space, applied, [1.0; 3]);
            let mut checked = 0;
            let mut apart = 0.0f64;
            for number in 19..=24 {
                let rgb = picture[number - 1];
                let scene = targets.stops_in(number, rgb, Stops::Scene).unwrap();
                let display = targets.stops_in(number, rgb, Stops::Display).unwrap();
                assert!(!display.fell_back, "{name}");
                if scene.fell_back {
                    // Nothing to invert (a white pushed past the Output's peak): the display value, said so.
                    assert_eq!(scene.stops, display.stops, "{name} patch {number}");
                    continue;
                }
                checked += 1;
                assert!(
                    close(scene.stops, applied, 0.01),
                    "{name} patch {number}, {applied} applied: scene {}",
                    scene.stops
                );
                if scales_light {
                    assert!(close(display.stops, applied, 1e-6), "{name} patch {number}");
                } else if applied.abs() >= 1.0 {
                    apart = apart.max((display.stops - applied).abs());
                }
            }
            assert!(checked >= 3, "{name}, {applied}: {checked} greys inverted");
            if !scales_light && applied.abs() >= 1.0 {
                // The display value is not the exposure change anywhere along the greys: that is why Scene is the default.
                assert!(
                    apart > 0.1,
                    "{name}, {applied}: display within {apart} of the scene"
                );
            }
        }
    }
}

#[test]
fn a_luminance_beyond_the_outputs_peak_has_no_scene_stops_and_falls_back_to_display() {
    use scopecreep::chart_reference::Stops;
    let setup = setup(
        Science::Aces,
        "ACEScct",
        "Rec.709 BT.1886",
        None,
        Some("2.0"),
    );
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights_of(&setup)).unwrap();
    // Display white is above the peak the tone curve gives a scene gain within the table.
    let read = targets.stops_in(22, [1.0; 3], Stops::Scene).unwrap();
    assert!(read.fell_back || read.stops > 3.0, "{read:?}");
    let display = targets.stops_in(22, [1.0; 3], Stops::Display).unwrap();
    assert!(!display.fell_back && display.stops > 2.0);
}

/// Every patch of a chart as the batch API takes it.
fn some(chart: &[[f64; 3]]) -> Vec<Option<[f64; 3]>> {
    chart.iter().map(|p| Some(*p)).collect()
}

/// A patch whose Output colour has a channel at the display's ceiling or floor: a clipped picture holds nothing to
/// undo an exposure change from.
fn clipped(rgb: [f64; 3]) -> bool {
    rgb.iter().any(|c| *c >= 1.0 - 1e-6 || *c <= 1e-6)
}

fn median_of(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (v[v.len() / 2 - 1] + v[v.len() / 2]) / 2.0
}

#[test]
fn a_pure_exposure_change_moves_no_colour_number_in_any_colour_setup() {
    // Resolve's Offset or a camera's exposure is a gain on scene light. Undone in scene space (the exposure the
    // greys read, divided out of the recovered scene colour, then through the same Output Conversion), it leaves
    // each colour's delta E where it was, tone curve, chroma compression and gamut mapping included. The moved
    // charts come from the f64 forward maths with the gain applied before it: a different route from the module's
    // inversion. Stated tolerance: 0.05 dE per patch, 0.3 dE on the median of the 18 colours.
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        // Only through ACES 2.0 is the scene colour recovered, so only there can a clipped patch be lost; every
        // other Output is a scaling of light and exact.
        let aces = name.contains("ACES");
        let cast = [1.1, 1.0, 0.95];
        let base = targets.colour_delta_es(&some(&measured_chart(&setup, space, 0.0, cast)));
        assert!(
            base[..18].iter().flatten().any(|c| *c > 0.5),
            "{name}: no cast read"
        );
        for stops in [-2.0, -1.0, 1.0, 2.0] {
            let moved_chart = measured_chart(&setup, space, stops, cast);
            let moved = targets.colour_delta_es(&some(&moved_chart));
            let mut lost = 0;
            for n in 0..24 {
                if aces && clipped(moved_chart[n]) {
                    lost += 1;
                    continue;
                }
                let (a, b) = (base[n].unwrap(), moved[n].unwrap());
                assert!(
                    close(a, b, 0.05),
                    "{name} at {stops} stops, patch {}: {b:.4} vs {a:.4}",
                    n + 1
                );
            }
            assert!(lost <= 2, "{name} at {stops}: {lost} clipped patches");
            let median_before = median_of(base[..18].iter().flatten().copied().collect());
            let median_after = median_of(moved[..18].iter().flatten().copied().collect());
            assert!(
                close(median_before, median_after, 0.3),
                "{name} at {stops}: median {median_after:.3} vs {median_before:.3}"
            );
        }
    }
}

#[test]
fn at_the_nominal_exposure_the_scene_space_numbers_are_the_gain_scaled_ones() {
    // With no exposure to undo the new reading is the earlier one (the display light scaled until its luminance is
    // the target's): a cast of a few percent moves the greys' exposure by a few hundredths of a stop, so 0.15 dE.
    for (name, setup, space) in setups() {
        let weights = weights_of(&setup);
        let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights).unwrap();
        let chart = measured_chart(&setup, space, 0.0, [1.1, 1.0, 0.95]);
        let now = targets.colour_delta_es(&some(&chart));
        for n in 0..24 {
            let before = targets.colour_delta_e(n + 1, chart[n]);
            assert!(
                close(now[n].unwrap(), before, 0.15),
                "{name} patch {}: {:.4} vs {before:.4}",
                n + 1,
                now[n].unwrap()
            );
        }
    }
}

#[test]
fn a_real_cast_reads_the_independent_delta_e_at_any_exposure_in_a_dwg_output() {
    // DaVinci Wide Gamut to Rec.709, 10 % more red and 5 % less blue in linear light, colour only. Re-derived in an
    // independent stdlib Python script (own Lab, Bradford, DWG and Rec.709 matrices from their chromaticities and
    // CIEDE2000, checked on Sharma's published pair); the same numbers at 0, +1 and -2 stops.
    const EXPECTED: [f64; 24] = [
        2.3618, 3.0019, 3.4844, 3.2683, 4.4060, 3.5108, 1.9630, 2.6083, 2.5162, 2.5042, 3.6059,
        3.0231, 1.8834, 2.2836, 2.1137, 3.9111, 2.7034, 1.7740, 8.5859, 7.6837, 6.7821, 5.4278,
        4.3994, 3.1361,
    ];
    let setup = setup_dwg_to("Rec.709 Gamma 2.4");
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights_of(&setup)).unwrap();
    for stops in [0.0, 1.0, -2.0] {
        let chart = measured_chart(
            &setup,
            TimelineSpace::DavinciIntermediate,
            stops,
            [1.1, 1.0, 0.95],
        );
        let got = targets.colour_delta_es(&some(&chart));
        for (n, want) in EXPECTED.iter().enumerate() {
            assert!(
                close(got[n].unwrap(), *want, 3e-3),
                "{stops} stops, patch {}: {:.4} is not {want}",
                n + 1,
                got[n].unwrap()
            );
        }
    }
}

#[test]
fn where_the_scene_colour_cannot_be_recovered_the_gain_scaled_number_is_given() {
    // A patch that is not there reads nothing; a chart with no readable grey has no exposure to undo, so every
    // colour is the earlier gain-scaled number; a clipped patch is too.
    let (_, setup, space) = setups()
        .into_iter()
        .find(|(n, _, _)| *n == "ACES 2.0 to Rec.709")
        .unwrap();
    let targets = ChartTargets::render(Edition::Classic, Some(&setup), weights_of(&setup)).unwrap();
    let chart = measured_chart(&setup, space, 2.0, [1.1, 1.0, 0.95]);
    let mut readings = some(&chart);
    readings[3] = None;
    assert!(targets.colour_delta_es(&readings)[3].is_none());
    for r in readings.iter_mut().skip(18) {
        *r = None;
    }
    let got = targets.colour_delta_es(&readings);
    for n in 0..18 {
        if n != 3 {
            assert!(
                close(
                    got[n].unwrap(),
                    targets.colour_delta_e(n + 1, chart[n]),
                    1e-9
                ),
                "patch {}",
                n + 1
            );
        }
    }
    // Orange at +2 stops has its red at the ceiling of Rec.709: the earlier number, not an invented one.
    let full = targets.colour_delta_es(&some(&chart));
    assert!(clipped(chart[6]));
    assert!(close(
        full[6].unwrap(),
        targets.colour_delta_e(7, chart[6]),
        1e-9
    ));
}

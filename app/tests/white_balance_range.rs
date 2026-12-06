//! What the Vectorscope - White Balance Panel's Range means in delta E 2000 (#345, ADR 0066): the plot's edge is a
//! Cb/Cr distance, and how many delta E that is depends on the lightness of the grey, so it is measured here through
//! the Output Conversion the Panel already uses (`ChartTargets`), at a dark, a mid and a light grey. Run with
//! `--nocapture` to print the table that docs/research/white-balance-vectorscope.md records.
use scopecreep::chart_reference::{ChartTargets, Edition};

const W709: [f64; 3] = [0.2126, 0.7152, 0.0722];

fn targets() -> ChartTargets {
    // No Colour Setup known: Rec.709 Gamma 2.4 as sent, as the Scopes assume.
    ChartTargets::render(Edition::Classic, None, W709).expect("targets")
}

/// A neutral grey as Output code values, the way the picker's average lightness gives one.
fn grey(code: f64) -> [f64; 3] {
    [code; 3]
}

#[test]
fn the_same_cb_cr_is_a_different_delta_e_on_a_darker_or_lighter_grey() {
    let t = targets();
    let at = |code: f64, edge: f64| t.delta_e_at_chroma(grey(code), W709, edge);
    let (dark, mid, light) = (at(0.15, 0.025), at(0.5, 0.025), at(0.85, 0.025));
    println!("edge 0.025: dark {dark:.2}  mid {mid:.2}  light {light:.2}");
    // Lightness-aware: the three are not the same number, and none is zero.
    assert!(dark > 0.5 && mid > 0.5 && light > 0.5);
    assert!((dark - mid).abs() > 0.5 && (light - mid).abs() > 0.5);
}

#[test]
fn reach_and_delta_e_are_each_others_inverse_at_each_grey() {
    let t = targets();
    for code in [0.15, 0.5, 0.85] {
        for de in [0.25, 1.0, 2.0, 5.0] {
            let r = t.chroma_reach(grey(code), W709, de);
            let back = t.delta_e_at_chroma(grey(code), W709, r);
            assert!((back - de).abs() < 1e-6, "grey {code}, {de}: {back}");
        }
    }
}

/// The table docs/research/white-balance-vectorscope.md records: the delta E 2000 of a Cb/Cr edge on a dark, a mid
/// and a light grey (Output code 0.15, 0.5, 0.85, about L* 9, 51 and 86). The expected numbers are from an
/// independent CIEDE2000 written in Python (the mean over the four ways, Rec.709 Gamma 2.4), not from this crate.
#[test]
fn the_edges_in_delta_e_at_a_dark_a_mid_and_a_light_grey() {
    let t = targets();
    // (edge, dark, mid, light), the independent figures to two decimals.
    let table = [
        (0.0025, 1.09, 0.86, 0.78),
        (0.005, 2.12, 1.69, 1.52),
        (0.01, 4.04, 3.25, 2.95),
        (0.025, 8.66, 7.32, 6.70),
        (0.1, 18.42, 19.14, 18.21),
    ];
    for (edge, dark, mid, light) in table {
        for (code, want) in [(0.15, dark), (0.5, mid), (0.85, light)] {
            let got = t.delta_e_at_chroma(grey(code), W709, edge);
            println!("edge {edge}: grey {code}: {got:.2} (independent {want:.2})");
            assert!(
                (got - want).abs() <= 0.03 * want,
                "edge {edge} at grey {code}: {got:.3} against {want}"
            );
        }
    }
}

// ---- Tolerance and Range as a zoom against it (#345) ----

use scopecreep::white_balance_scale::{
    BOX_AMOUNT, FULL_EDGE, PickerBox, TOLERANCE_AMOUNT, ZOOM_AMOUNT, Zoom, readout, saved_full,
};

const MID: Option<[f64; 3]> = Some([0.5, 0.5, 0.5]);

fn read(
    t: &ChartTargets,
    mean: Option<[f64; 3]>,
    tolerance: f64,
    zoom: f32,
    full: bool,
) -> scopecreep::white_balance_scale::Readout {
    readout(
        Some(t),
        W709,
        mean,
        tolerance,
        Zoom { times: zoom, full },
        PickerBox {
            side: 32,
            picture_width: Some(1920),
        },
    )
}

#[test]
fn the_tolerance_slider_is_in_delta_e_and_defaults_to_one() {
    assert_eq!(TOLERANCE_AMOUNT.default, 1.0);
    assert!(TOLERANCE_AMOUNT.unit.contains("ΔE"));
    assert!(TOLERANCE_AMOUNT.min < 1.0 && TOLERANCE_AMOUNT.max >= 5.0);
}

#[test]
fn the_range_slider_is_a_zoom_from_one_and_a_quarter_times_the_tolerance_and_defaults_to_two() {
    assert_eq!(ZOOM_AMOUNT.min, 1.25);
    assert_eq!(ZOOM_AMOUNT.default, 2.0);
    assert!(
        ZOOM_AMOUNT.unit.contains('×'),
        "the number box reads as a multiple of the circle"
    );
    assert_eq!(FULL_EDGE, 0.66);
}

#[test]
fn the_old_presets_read_as_zooms_that_gave_about_those_edges_on_a_mid_grey() {
    // Close (0.025) is 8.6 times, and Wide (0.1) 34 times, the 0.0029 that is 1 delta E on a mid grey (measured above); Wide is past the slider.
    assert!((ZOOM_AMOUNT.read(Some("close")) - 8.56).abs() < 0.3);
    assert_eq!(ZOOM_AMOUNT.read(Some("wide")), ZOOM_AMOUNT.max);
    assert_eq!(ZOOM_AMOUNT.read(Some("3.5")), 3.5);
    assert_eq!(ZOOM_AMOUNT.read(Some("far")), 2.0);
}

#[test]
fn the_edge_is_n_times_the_tolerance_in_delta_e_at_the_pickers_own_lightness() {
    let t = targets();
    for code in [0.15, 0.5, 0.85] {
        for tolerance in [0.5, 1.0, 2.0] {
            for zoom in [1.25f32, 2.0, 3.5, 8.0] {
                let r = read(&t, Some([code; 3]), tolerance, zoom, false);
                let circle = t.chroma_reach(grey(code), W709, tolerance);
                assert!(
                    (r.circle - circle).abs() < 1e-12,
                    "the circle is the tolerance in Cb/Cr"
                );
                let want = zoom as f64 * tolerance;
                assert_eq!(r.edge_delta_e, Some(want));
                // The plot is drawn to the Cb/Cr that is that many delta E on that grey.
                assert!(
                    (t.delta_e_at_chroma(grey(code), W709, r.edge) - want).abs() < 1e-6,
                    "grey {code}, tolerance {tolerance}, zoom {zoom}"
                );
            }
        }
    }
}

#[test]
fn the_circle_is_always_on_the_plot_whatever_the_zoom() {
    let t = targets();
    for zoom in [1.25f32, 2.0, 5.0, 20.0] {
        let r = read(&t, MID, 1.0, zoom, false);
        assert!(
            r.circle <= r.edge / 1.25 + 1e-12 && r.circle > 0.0,
            "zoom {zoom}"
        );
    }
    // Full too: the circle is a speck on the Vectorscope's plane, but it is there and inside it.
    let full = read(&t, MID, 1.0, 2.0, true);
    assert_eq!(full.edge, FULL_EDGE);
    assert!(full.circle > 0.0 && full.circle < full.edge);
    assert_eq!(full.edge_delta_e, None);
}

#[test]
fn the_circle_stays_the_same_share_of_the_plot_when_the_tolerance_changes() {
    let t = targets();
    for tolerance in [0.5, 1.0, 2.0] {
        let r = read(&t, MID, tolerance, 2.0, false);
        // About a half (delta E is a little sublinear in Cb/Cr, so a hair off), whatever the tolerance.
        assert!(
            (r.circle / r.edge - 0.5).abs() < 0.04,
            "tolerance {tolerance}: {}",
            r.circle / r.edge
        );
    }
    // The plot rescales: a bigger tolerance is a wider plot.
    assert!(read(&t, MID, 2.0, 2.0, false).edge > read(&t, MID, 1.0, 2.0, false).edge);
}

#[test]
fn the_readout_follows_the_pickers_own_lightness() {
    let t = targets();
    let edge = |code: f64| read(&t, Some([code; 3]), 1.0, 2.0, false).edge;
    // One delta E is a smaller Cb/Cr on a darker grey (0.0023 dark, 0.0029 mid, 0.0032 light).
    assert!(edge(0.15) < edge(0.5) && edge(0.5) < edge(0.85));
    // No box read yet: a mid grey.
    assert_eq!(read(&t, None, 1.0, 2.0, false).edge, edge(0.5));
}

#[test]
fn the_readout_says_the_circle_and_the_edge_in_delta_e_first_then_cb_cr_then_the_box() {
    let t = targets();
    let text = read(&t, MID, 1.0, 2.0, false).text();
    assert!(
        text.starts_with("Circle = 1.0 ΔE  ·  Edge = 2.0 ΔE"),
        "{text}"
    );
    assert!(text.contains("Cb/Cr ±0.0060"), "{text}");
    assert!(text.ends_with("Box 32 px, 1.7 % of the width"), "{text}");
    assert!(text.find("Cb/Cr").unwrap() < text.find("Box").unwrap());
    let wide = read(&t, MID, 2.0, 2.0, false).text();
    assert!(
        wide.starts_with("Circle = 2.0 ΔE  ·  Edge = 4.0 ΔE"),
        "{wide}"
    );
    let full = read(&t, MID, 1.0, 2.0, true).text();
    assert!(
        full.starts_with("Circle = 1.0 ΔE  ·  Full: the Vectorscope's plane"),
        "{full}"
    );
}

#[test]
fn the_box_readout_is_pixels_and_a_share_of_the_picture_width() {
    let t = targets();
    let at = |side, width| {
        readout(
            Some(&t),
            W709,
            MID,
            1.0,
            Zoom {
                times: 2.0,
                full: false,
            },
            PickerBox {
                side,
                picture_width: width,
            },
        )
        .box_text()
    };
    assert_eq!(
        at(32, Some(1920)).as_deref(),
        Some("Box 32 px, 1.7 % of the width")
    );
    assert_eq!(
        at(64, Some(3840)).as_deref(),
        Some("Box 64 px, 1.7 % of the width")
    );
    assert_eq!(at(32, None).as_deref(), Some("Box 32 px"));
}

#[test]
fn the_box_slider_is_in_source_pixels_and_the_old_sizes_read_as_theirs() {
    assert_eq!((BOX_AMOUNT.unit, BOX_AMOUNT.default), (" px", 32.0));
    for (stored, side) in [("small", 16.0), ("medium", 32.0), ("large", 64.0)] {
        assert_eq!(BOX_AMOUNT.read(Some(stored)), side, "{stored}");
    }
    assert!(BOX_AMOUNT.min <= 8.0 && BOX_AMOUNT.max >= 128.0 && BOX_AMOUNT.step == 2.0);
}

#[test]
fn a_saved_full_range_turns_the_full_switch_on_and_is_not_a_zoom() {
    assert!(saved_full(Some("full")));
    assert!(!saved_full(Some("close")));
    assert!(!saved_full(Some("3.5")));
    assert!(!saved_full(None));
    // The slider itself keeps its default for it: Full is the switch's, not the slider's end stop.
    assert_eq!(ZOOM_AMOUNT.read(Some("full")), ZOOM_AMOUNT.default);
}

#[test]
fn a_wide_edge_is_capped_at_the_full_planes_radius_without_saying_full() {
    let t = targets();
    // 20 times a 5 delta E circle is far past what the plot can show: the edge stops, the switch is still off.
    let r = read(&t, MID, 5.0, 20.0, false);
    assert!(r.edge >= 0.49 && r.edge <= FULL_EDGE, "{}", r.edge);
    assert!(!r.zoom.full, "no hidden switch to Full");
    let de = r.edge_delta_e.expect("the true edge in delta E is given");
    assert!(de < 100.0, "not the 100 asked for: {de}");
    assert!(
        (de - t.delta_e_at_chroma(grey(0.5), W709, r.edge)).abs() < 1e-6,
        "the edge is what the capped radius is in delta E: {de}"
    );
    assert!(r.text().contains("Edge = "), "{}", r.text());
    assert!(!r.text().contains("Full"), "{}", r.text());
    // Short of the cap the edge is still the asked-for delta E.
    let r = read(&t, MID, 5.0, 4.0, false);
    assert_eq!(r.edge_delta_e, Some(20.0));
    assert!(!r.zoom.full);
}

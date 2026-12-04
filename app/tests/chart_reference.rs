//! The chart reference and its colour-managed targets (#326, spec #322, ADR 0065), pure maths: the two X-Rite
//! tables against the tables of the research note, delta E 2000 against the published test pairs, and the targets
//! of every Colour Setup the app converts. Expected values come from the research note (its tables are copied
//! into `chart_tables`, never produced by this crate) and from Sharma, Wu and Dalal's published test data, never
//! from the code under test. The GPU side is `chart_reference_seam.rs`.
mod chart_tables;
use chart_tables::{CLASSIC, DELTA_E_CLASSIC_VS_LEGACY, LEGACY, Row};
use scopecreep::chart_reference::{Edition, delta_e_2000, reference_patches};
use scopecreep::vectorscope::chroma;
use scopecreep_accuracy::colour::{REC709, luma_weights};

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

/// IEC 61966-2-1 sRGB encoding, sign-symmetric (the research note's convention for the negative cyan red).
fn srgb(l: f64) -> f64 {
    let a = l.abs();
    let e = if a < 0.0031308 {
        12.92 * a
    } else {
        1.055 * a.powf(1.0 / 2.4) - 0.055
    };
    e.copysign(l)
}

fn assert_edition_matches(edition: Edition, table: &[Row; 24]) {
    let patches = reference_patches(edition);
    assert_eq!(patches.len(), 24);
    let weights = luma_weights(&REC709);
    for (patch, row) in patches.iter().zip(table) {
        let n = patch.number;
        assert_eq!(patch.name, row.name, "{edition:?} patch {n}");
        assert_eq!(patch.lab, row.lab, "{edition:?} patch {n} Lab");
        let linear = patch.linear(&REC709);
        for c in 0..3 {
            assert!(
                close(linear[c], row.linear[c], 5.1e-5),
                "{edition:?} patch {n} {}: linear Rec.709 {linear:?} is not {:?}",
                row.name,
                row.linear
            );
        }
        let encoded = linear.map(srgb);
        for c in 0..3 {
            assert!(
                close(encoded[c], row.srgb[c], 5.1e-5),
                "{edition:?} patch {n} {}: sRGB {encoded:?} is not {:?}",
                row.name,
                row.srgb
            );
        }
        let [cb, cr] = chroma(weights, encoded);
        assert!(
            close(cb, row.cb_cr[0], 1.1e-4) && close(cr, row.cb_cr[1], 1.1e-4),
            "{edition:?} patch {n} {}: Cb/Cr ({cb:.4}, {cr:.4}) is not {:?}",
            row.name,
            row.cb_cr
        );
    }
}

#[test]
fn the_classic_table_is_x_rites_after_november_2014_data_in_the_research_notes_numbers() {
    assert_edition_matches(Edition::Classic, &CLASSIC);
}

#[test]
fn the_legacy_table_is_x_rites_before_november_2014_data_in_the_research_notes_numbers() {
    assert_edition_matches(Edition::Legacy, &LEGACY);
}

#[test]
fn patches_are_numbered_left_to_right_and_top_to_bottom_with_the_neutrals_last() {
    for edition in [Edition::Classic, Edition::Legacy] {
        let patches = reference_patches(edition);
        let numbers: Vec<usize> = patches.iter().map(|p| p.number).collect();
        assert_eq!(numbers, (1..=24).collect::<Vec<_>>());
        // Row 4 is the grey scale, white 9.5 to black 2: lightness falls, chroma stays small (white 9.5 is the most coloured, 3.1).
        for pair in patches[18..24].windows(2) {
            assert!(pair[0].lab[0] > pair[1].lab[0], "{edition:?}");
        }
        for p in &patches[18..24] {
            assert!(p.lab[1].hypot(p.lab[2]) < 3.5, "{edition:?} {}", p.name);
        }
    }
}

#[test]
fn delta_e_2000_reproduces_sharma_wu_and_dalals_published_pairs() {
    // Sharma, Wu, Dalal (2005), "The CIEDE2000 colour-difference formula: implementation notes, supplementary test
    // data, and mathematical observations", Table 1 (kL = kC = kH = 1): pairs 1, 2, 3, 17, 18, 19, 20, 21, 22, 23,
    // 7, 8, 10 and 25.
    let pairs: [([f64; 3], [f64; 3], f64); 14] = [
        ([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425),
        ([50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615),
        ([50.0, 2.8361, -74.0200], [50.0, 0.0, -82.7485], 3.4412),
        ([50.0, 2.5, 0.0], [50.0, 0.0, -2.5], 4.3065),
        ([50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492),
        ([50.0, 2.5, 0.0], [61.0, -5.0, 29.0], 22.8977),
        ([50.0, 2.5, 0.0], [56.0, -27.0, -3.0], 31.9030),
        ([50.0, 2.5, 0.0], [58.0, 24.0, 15.0], 19.4535),
        ([50.0, 2.5, 0.0], [50.0, 3.1736, 0.5854], 1.0000),
        ([50.0, 2.5, 0.0], [50.0, 3.2972, 0.0], 1.0000),
        (
            [60.2574, -34.0099, 36.2677],
            [60.4626, -34.1751, 39.4387],
            1.2644,
        ),
        (
            [63.0109, -31.0961, -5.8663],
            [62.8187, -29.7946, -4.0864],
            1.2630,
        ),
        (
            [22.7233, 20.0904, -46.694],
            [23.0331, 14.973, -42.5619],
            2.0373,
        ),
        ([2.0776, 0.0795, -1.135], [0.9033, -0.0636, -0.5514], 0.9082),
    ];
    for (a, b, want) in pairs {
        let got = delta_e_2000(a, b);
        assert!(
            close(got, want, 5e-5),
            "{a:?} vs {b:?}: {got} is not {want}"
        );
        let back = delta_e_2000(b, a);
        assert!(close(got, back, 1e-9), "not symmetric for {a:?} {b:?}");
    }
}

#[test]
fn classic_and_legacy_targets_differ_by_the_research_notes_delta_e_2000() {
    let classic = reference_patches(Edition::Classic);
    let legacy = reference_patches(Edition::Legacy);
    for (c, l) in classic.iter().zip(&legacy) {
        let de = delta_e_2000(c.lab, l.lab);
        let want = DELTA_E_CLASSIC_VS_LEGACY[c.number - 1];
        assert!(
            close(de, want, 0.006),
            "patch {} {}: {de:.3} is not {want}",
            c.number,
            c.name
        );
    }
    let all: Vec<f64> = classic
        .iter()
        .zip(&legacy)
        .map(|(c, l)| delta_e_2000(c.lab, l.lab))
        .collect();
    let (lo, hi) = (
        all.iter().cloned().fold(f64::MAX, f64::min),
        all.iter().cloned().fold(0.0, f64::max),
    );
    assert!(
        close(lo, 0.18, 0.006) && close(hi, 1.95, 0.006),
        "{lo} {hi}"
    );
}

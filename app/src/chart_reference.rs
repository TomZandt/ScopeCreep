//! The chart reference of the Vectorscope's Chart mode: X-Rite's two ColorChecker Classic datasets, the targets
//! each Colour Setup puts them at, and delta E 2000 between a measured patch and its target (#326, spec #322,
//! ADR 0065). No drawing and no GPU: the maths the Chart mode's display and error readout stand on.
//!
//! Think of a reference as a recipe for a colour, not a photo of it: "this much red, lit by D50". Each Colour Setup
//! cooks that recipe the way it cooks the picture (the same Output Conversion), so the target is what a perfect
//! chart would look like in the picture the colourist is looking at. The tables and the Lab to scene-linear maths
//! are the accuracy crate's (one copy); the Output Conversion is [`Method::reference`], the f64 maths the app's
//! GPU conversion is proven against; Cb/Cr is [`crate::vectorscope::chroma`], the Vectorscope's own.
pub use scopecreep_accuracy::colorchecker::Edition;
use scopecreep_accuracy::colorchecker::{D50_XYZ, lab_table, lab_to_xyz, linear_rgb};
use scopecreep_accuracy::colour::{Chromaticities, V3};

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

//! Neutrals' Cast mode (#325, spec #323), proven at the Feed seam: synthetic frames go in as Resolve's would, the
//! Panel draws into a target and the tests read the pixels back. The expected hue comes from the Vectorscope's own
//! Cb/Cr maths. Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::display::{Display, DisplayContext};
use scopecreep::highlight_neutrals::HighlightNeutrals;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::settings::PanelSettings;
use scopecreep::vectorscope::chroma;

const REC709: [f64; 3] = [0.2126, 0.7152, 0.0722];
const DWG_REC709: &str = "timeline=DaVinci WG/Intermediate\noutput=Rec.709 Gamma 2.4\n";
const REC2100_PQ: &str = "timeline=DaVinci WG/Intermediate\noutput=Rec.2100 ST2084\n";

struct Bench {
    rig: Rig,
    conversion: OutputConversion,
    display: HighlightNeutrals,
}

fn poll(rig: &mut Rig, conversion: &mut OutputConversion, display: &HighlightNeutrals) {
    rig.poll(|encoder, gpu_frame| {
        let shown = conversion
            .convert(encoder, gpu_frame)
            .expect("GPU memory for the converted picture");
        display.on_frame(encoder, shown);
    });
    let setup = rig.monitor.status().colour_setup().map(|c| c.setup);
    conversion.follow(setup.as_ref(), rig.uploader.frame(), |encoder, shown| {
        display.on_frame(encoder, shown)
    });
}

impl Bench {
    fn new(name: &str, setup: Option<&str>) -> Bench {
        let mut rig = Rig::with_colour_setup(name, setup);
        let mut conversion = OutputConversion::new(&rig.device, &rig.queue);
        let display = HighlightNeutrals::new(&rig.device, &rig.queue, TARGET, false);
        poll(&mut rig, &mut conversion, &display);
        let b = Bench {
            rig,
            conversion,
            display,
        };
        b.configure(&[]);
        b
    }

    /// The Panel's settings as saved: `(key, value)` pairs.
    fn configure(&self, saved: &[(&str, &str)]) {
        let mut settings = PanelSettings::default();
        for (key, value) in saved {
            settings.set(self.display.name(), key, value);
        }
        let known = self.rig.monitor.status().colour_setup();
        let context = DisplayContext {
            colour_label: known
                .as_ref()
                .map_or(String::new(), |c| c.setup.timeline.clone()),
            colour_setup: known,
            settings: settings.resolve(self.display.name(), self.display.setting_defs()),
            ..DisplayContext::default()
        };
        self.display.configure(&context);
    }

    fn play(&mut self, width: u32, height: u32, pixels: &[f32]) {
        let (conversion, display) = (&mut self.conversion, &self.display);
        self.rig
            .play(width, height, pixels, |rig| poll(rig, conversion, display));
    }

    fn centre(&self) -> [u8; 3] {
        let image = self.rig.render(64, 36, |pass| {
            self.display
                .draw(pass, [0.0, 0.0, 64.0, 36.0], [64.0, 36.0], 1.0)
        });
        let i = (18 * 64 + 32) * 4;
        [image[i], image[i + 1], image[i + 2]]
    }

    /// A flat frame of `rgb` shown, and the centre pixel drawn.
    fn show(&mut self, rgb: [f32; 3]) -> [u8; 3] {
        let pixels: Vec<f32> = (0..64 * 36)
            .flat_map(|_| [rgb[0], rgb[1], rgb[2], 1.0])
            .collect();
        self.play(64, 36, &pixels);
        self.centre()
    }
}

const CAST: [(&str, &str); 1] = [("cast", "on")];

/// The Vectorscope's hue angle (degrees, 0 at +Cb, counter-clockwise) of an encoded colour.
fn angle(rgb: [f64; 3]) -> f64 {
    let [cb, cr] = chroma(REC709, rgb);
    cr.atan2(cb).to_degrees()
}

fn turn(a: f64, b: f64) -> f64 {
    ((a - b + 540.0) % 360.0 - 180.0).abs()
}

fn to_f64(p: [u8; 3]) -> [f64; 3] {
    p.map(|v| v as f64 / 255.0)
}

/// Six casts of the same small size, as offsets from a grey: red, yellow, green, cyan, blue, magenta.
const CASTS: [(&str, [f32; 3]); 6] = [
    ("red", [2.0, -1.0, -1.0]),
    ("yellow", [1.0, 1.0, -2.0]),
    ("green", [-1.0, 2.0, -1.0]),
    ("cyan", [-2.0, 1.0, 1.0]),
    ("blue", [-1.0, -1.0, 2.0]),
    ("magenta", [1.0, -2.0, 1.0]),
];

#[test]
fn a_neutral_grey_stays_grey_and_each_cast_tints_at_the_vectorscopes_angle() {
    let mut b = Bench::new("cast-hues", None);
    b.configure(&CAST);
    for level in [0.2f32, 0.5, 0.8] {
        let grey = b.show([level; 3]);
        assert!(
            grey[0] == grey[1] && grey[1] == grey[2],
            "neutral {level} stays grey: {grey:?}"
        );
        for (name, off) in CASTS {
            let rgb = [0, 1, 2].map(|i| level + off[i] * 0.007);
            let shown = b.show(rgb);
            let want = angle(rgb.map(f64::from));
            let got = angle(to_f64(shown));
            assert!(
                turn(want, got) < 8.0,
                "{name} cast at {level}: wants {want:.1} deg, drawn {got:.1} deg ({shown:?})"
            );
            let [cb, cr] = chroma(REC709, to_f64(shown));
            assert!(
                cb.hypot(cr) > 0.03,
                "{name} cast at {level} is visible: {shown:?}"
            );
        }
    }
}

fn is_grey([r, g, b]: [u8; 3]) -> bool {
    r == g && g == b
}

fn is_green([r, g, b]: [u8; 3]) -> bool {
    g as i32 > r as i32 + 60 && g as i32 > b as i32 + 60
}

#[test]
fn with_cast_off_the_panel_is_the_green_rule_as_before() {
    let mut b = Bench::new("cast-off", None);
    for saved in [&[][..], &[("cast", "off")], &[("cast", "rubbish")]] {
        b.configure(saved);
        assert!(is_green(b.show([0.5, 0.5, 0.5])), "{saved:?}");
        assert!(is_green(b.show([0.51, 0.5, 0.49])), "{saved:?}");
        assert!(is_grey(b.show([0.9, 0.2, 0.2])), "{saved:?}");
    }
    // Cast on, off again: the same pixels as never turned on.
    b.configure(&[]);
    let before = b.show([0.5, 0.505, 0.49]);
    b.configure(&CAST);
    b.show([0.5, 0.505, 0.49]);
    b.configure(&[]);
    assert_eq!(b.show([0.5, 0.505, 0.49]), before);
}

#[test]
fn pixels_outside_the_tolerance_stay_grey_and_the_slider_keeps_its_meaning() {
    let mut b = Bench::new("cast-tolerance", None);
    b.configure(&CAST);
    // 4 % apart: outside the default 3 %, so the plain Luma grey; inside at 5 %.
    let off = [0.5, 0.5, 0.54];
    let out = b.show(off);
    assert!(is_grey(out), "{out:?}");
    let luma = (0.2126f32 * 0.5 + 0.7152 * 0.5 + 0.0722 * 0.54) * 255.0;
    assert!((out[0] as f32 - luma).abs() <= 1.0, "{out:?} vs {luma}");
    b.configure(&[("cast", "on"), ("tolerance", "5")]);
    let tinted = b.show(off);
    assert!(!is_grey(tinted), "{tinted:?}");
    assert!(
        tinted[2] > tinted[0] && tinted[2] > tinted[1],
        "blue: {tinted:?}"
    );
    b.configure(&[("cast", "on"), ("tolerance", "1")]);
    assert!(is_grey(b.show(off)));
}

/// Dark with a blue cast on the left, bright with a yellow cast on the right.
fn warm_highs_cool_lows() -> Vec<f32> {
    (0..36)
        .flat_map(|_| {
            (0..64).flat_map(|x| {
                if x < 32 {
                    [0.18, 0.18, 0.2, 1.0]
                } else {
                    [0.83, 0.83, 0.81, 1.0]
                }
            })
        })
        .collect()
}

#[test]
fn a_picture_cool_in_the_shadows_and_warm_in_the_highlights_tints_the_two_ends_apart() {
    let mut b = Bench::new("cast-split", None);
    b.configure(&CAST);
    b.play(64, 36, &warm_highs_cool_lows());
    let image = b.rig.render(64, 36, |pass| {
        b.display
            .draw(pass, [0.0, 0.0, 64.0, 36.0], [64.0, 36.0], 1.0)
    });
    let at = |x: usize| {
        let i = (18 * 64 + x) * 4;
        [image[i], image[i + 1], image[i + 2]]
    };
    let (low, high) = (at(10), at(50));
    assert!(low[2] > low[0] + 20, "shadows lean blue: {low:?}");
    assert!(high[0] > high[2] + 20, "highlights lean yellow: {high:?}");
    assert!(high[1] > high[2] + 20, "highlights lean yellow: {high:?}");
}

#[test]
fn the_amplification_slider_strengthens_the_tint_and_rubbish_falls_back_to_the_default() {
    let mut b = Bench::new("cast-gain", None);
    let strength = |b: &mut Bench, saved: &[(&str, &str)]| {
        b.configure(saved);
        let [cb, cr] = chroma(REC709, to_f64(b.show([0.505, 0.5, 0.49])));
        cb.hypot(cr)
    };
    let one = strength(&mut b, &[("cast", "on"), ("cast_gain", "1")]);
    let low = strength(&mut b, &[("cast", "on"), ("cast_gain", "2")]);
    let mid = strength(&mut b, &[("cast", "on"), ("cast_gain", "8")]);
    let high = strength(&mut b, &[("cast", "on"), ("cast_gain", "20")]);
    assert!(low < mid && mid < high, "{low} {mid} {high}");
    let default = strength(&mut b, &CAST);
    for rubbish in ["lots", "", "NaN"] {
        let s = strength(&mut b, &[("cast", "on"), ("cast_gain", rubbish)]);
        assert_eq!(s, default, "{rubbish:?} falls back to the default");
    }
    assert_eq!(
        strength(&mut b, &[("cast", "on"), ("cast_gain", "-5")]),
        one
    );
    let top = strength(&mut b, &[("cast", "on"), ("cast_gain", "100")]);
    assert_eq!(
        strength(&mut b, &[("cast", "on"), ("cast_gain", "1000")]),
        top
    );
}

#[test]
fn a_strong_amplification_is_held_to_a_sensible_maximum() {
    let mut b = Bench::new("cast-cap", None);
    b.configure(&[("cast", "on"), ("cast_gain", "100"), ("tolerance", "10")]);
    let [cb, cr] = chroma(REC709, to_f64(b.show([0.55, 0.5, 0.46])));
    assert!(cb.hypot(cr) <= 0.27, "{}", cb.hypot(cr));
}

#[test]
fn cast_is_a_toolbar_chip_and_the_amplification_is_in_the_popover() {
    let b = Bench::new("cast-toolbar", None);
    let defs = b.display.setting_defs();
    assert_eq!(
        defs.iter().map(|d| d.key).collect::<Vec<_>>(),
        ["tolerance", "cast", "cast_gain"]
    );
    let chips = b.display.toolbar_defs();
    assert_eq!(chips.len(), 1);
    assert_eq!(chips[0].key, "cast");
    assert_eq!(chips[0].chips[0].text, "Cast");
}

fn wide_gamut_to_pq(name: &str) -> Bench {
    let b = Bench::new(name, Some(REC2100_PQ));
    b.configure(&CAST);
    b
}

#[test]
fn in_a_wide_gamut_to_pq_project_grey_stays_grey_and_casts_tint_their_way() {
    let mut b = wide_gamut_to_pq("cast-pq");
    for level in [0.2f32, 0.4, 0.6] {
        let grey = b.show([level; 3]);
        assert!(is_grey(grey), "{level}: {grey:?}");
        let yellow = b.show([level + 0.004, level + 0.004, level - 0.008]);
        assert!(
            yellow[0] > yellow[2] + 10 && yellow[1] > yellow[2] + 10,
            "yellow at {level}: {yellow:?}"
        );
        let blue = b.show([level - 0.004, level - 0.004, level + 0.008]);
        assert!(
            blue[2] > blue[0] + 10 && blue[2] > blue[1] + 10,
            "blue at {level}: {blue:?}"
        );
    }
}

#[test]
fn rec709_projects_keep_the_hue_too() {
    let mut b = Bench::new("cast-709", Some(DWG_REC709));
    b.configure(&CAST);
    let grey = b.show([0.3; 3]);
    assert!(is_grey(grey), "{grey:?}");
    let magenta = b.show([0.3015, 0.297, 0.3015]);
    assert!(
        magenta[0] > magenta[1] + 10 && magenta[2] > magenta[1] + 10,
        "{magenta:?}"
    );
}

#[test]
fn the_label_says_which_mode_the_panel_is_in_and_the_amplification() {
    let mut b = Bench::new("cast-label", Some(DWG_REC709));
    b.show([0.5; 3]);
    let off = b.display.label();
    assert!(off.contains("green where"), "{off}");
    b.configure(&[("cast", "on"), ("cast_gain", "12")]);
    let on = b.display.label();
    assert!(on.starts_with("Neutrals"), "{on}");
    assert!(on.contains("Cast") && on.contains("12×"), "{on}");
    assert!(!on.contains("green"), "{on}");
    assert!(on.contains("within 3.0 %"), "{on}");
    assert!(on.contains("Output picture"), "{on}");
}

// ---- the cast is smoothed before it is amplified, so the tint shows the cast and not the grain

/// A deterministic noise in -1..1 for pixel (x, y) and channel c.
fn grain(x: u32, y: u32, c: u32) -> f32 {
    let mut h = x
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(y.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(c.wrapping_mul(0xC2B2_AE35));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 32767.5 - 1.0
}

const GW: u32 = 96;
const GH: u32 = 48;

/// A frame (bottom row first) of `base` plus the cast `offset`, left of column `split` and `offset_right` from it
/// on, with `noise` (the largest per-channel grain) on every pixel.
fn grainy(base: f32, offset: [f32; 3], offset_right: [f32; 3], split: u32, noise: f32) -> Vec<f32> {
    (0..GH)
        .flat_map(|y| {
            (0..GW).flat_map(move |x| {
                let o = if x < split { offset } else { offset_right };
                let n = |c: u32| grain(x, y, c) * noise;
                [
                    base + o[0] + n(0),
                    base + o[1] + n(1),
                    base + o[2] + n(2),
                    1.0,
                ]
            })
        })
        .collect()
}

/// What the Panel drew of a `GW` x `GH` frame, as rows of pixels.
fn drawn(b: &Bench) -> Vec<Vec<[u8; 3]>> {
    let image = b.rig.render(GW, GH, |pass| {
        b.display.draw(
            pass,
            [0.0, 0.0, GW as f32, GH as f32],
            [GW as f32, GH as f32],
            1.0,
        )
    });
    (0..GH)
        .map(|y| {
            (0..GW)
                .map(|x| {
                    let i = ((y * GW + x) * 4) as usize;
                    [image[i], image[i + 1], image[i + 2]]
                })
                .collect()
        })
        .collect()
}

fn spread_of(chromas: &[[f64; 2]]) -> f64 {
    let n = chromas.len() as f64;
    let mean = chromas
        .iter()
        .fold([0.0, 0.0], |a, c| [a[0] + c[0] / n, a[1] + c[1] / n]);
    (chromas
        .iter()
        .map(|c| (c[0] - mean[0]).powi(2) + (c[1] - mean[1]).powi(2))
        .sum::<f64>()
        / n)
        .sqrt()
}

fn mean_of(chromas: &[[f64; 2]]) -> [f64; 2] {
    let n = chromas.len() as f64;
    chromas
        .iter()
        .fold([0.0, 0.0], |a, c| [a[0] + c[0] / n, a[1] + c[1] / n])
}

#[test]
fn a_flat_cast_card_with_strong_grain_tints_smoothly_and_keeps_its_hue() {
    let mut b = Bench::new("cast-grain", None);
    b.configure(&[("cast", "on"), ("cast_gain", "20"), ("tolerance", "10")]);
    let offset = [-0.003, -0.003, 0.006];
    let pixels = grainy(0.45, offset, offset, GW, 0.01);
    b.rig.play(GW, GH, &pixels, |rig| {
        poll(rig, &mut b.conversion, &b.display)
    });
    let image = drawn(&b);
    // The tint each pixel would have with no smoothing: its own Cb/Cr times the amplification (the independent
    // expectation), and what is drawn, over the card's interior.
    let (mut raw, mut shown) = (Vec::new(), Vec::new());
    for y in 8..GH - 8 {
        for x in 8..GW - 8 {
            let i = ((GH - 1 - y) * GW + x) as usize * 4;
            let rgb = [0, 1, 2].map(|c| pixels[i + c] as f64);
            let [cb, cr] = chroma(REC709, rgb);
            raw.push([cb * 20.0, cr * 20.0]);
            let [cb, cr] = chroma(REC709, to_f64(image[y as usize][x as usize]));
            shown.push([cb, cr]);
        }
    }
    let (raw_spread, shown_spread) = (spread_of(&raw), spread_of(&shown));
    assert!(
        shown_spread < raw_spread * 0.4,
        "drawn tint varies {shown_spread:.4} against {raw_spread:.4} unsmoothed"
    );
    let (want, got) = (mean_of(&raw), mean_of(&shown));
    assert!(
        turn(
            want[1].atan2(want[0]).to_degrees(),
            got[1].atan2(got[0]).to_degrees()
        ) < 6.0,
        "mean hue {want:?} against {got:?}"
    );
}

#[test]
fn a_sharp_edge_between_two_casts_stays_sharp_to_within_a_few_pixels() {
    let mut b = Bench::new("cast-edge", None);
    b.configure(&[("cast", "on"), ("cast_gain", "20"), ("tolerance", "10")]);
    let (blue, yellow) = ([-0.004, -0.004, 0.008], [0.004, 0.004, -0.008]);
    let split = GW / 2;
    let pixels = grainy(0.45, blue, yellow, split, 0.004);
    b.rig.play(GW, GH, &pixels, |rig| {
        poll(rig, &mut b.conversion, &b.display)
    });
    let image = drawn(&b);
    let row = &image[GH as usize / 2];
    for (x, p) in row.iter().enumerate() {
        let x = x as u32;
        if x + 5 <= split {
            assert!(p[2] > p[0] + 10, "column {x} still blue: {p:?}");
        } else if x >= split + 5 && x < GW - 6 {
            assert!(p[0] > p[2] + 10, "column {x} already yellow: {p:?}");
        }
    }
}

#[test]
fn the_smoothing_does_not_pull_a_neighbouring_colour_into_the_tint() {
    // A saturated red block beside a blue-cast grey: the grey keeps its own blue tint right up to the block.
    let mut b = Bench::new("cast-neighbour", None);
    b.configure(&[("cast", "on"), ("cast_gain", "20")]);
    let split = GW / 2;
    let pixels: Vec<f32> = (0..GH)
        .flat_map(|_| {
            (0..GW).flat_map(move |x| {
                if x < split {
                    [0.45 - 0.003, 0.45 - 0.003, 0.45 + 0.006, 1.0]
                } else {
                    [0.9, 0.1, 0.1, 1.0]
                }
            })
        })
        .collect();
    b.rig.play(GW, GH, &pixels, |rig| {
        poll(rig, &mut b.conversion, &b.display)
    });
    let image = drawn(&b);
    let row = &image[GH as usize / 2];
    let far = row[10];
    for x in split - 4..split {
        let p = row[x as usize];
        assert!(
            (p[2] as i32 - far[2] as i32).abs() <= 2 && (p[0] as i32 - far[0] as i32).abs() <= 2,
            "column {x} keeps the tint {far:?}: {p:?}"
        );
    }
}

// ---- the near-neutral decision is smoothed too: grain does not flicker pixels in and out

fn green_share(
    image: &[Vec<[u8; 3]>],
    xs: std::ops::Range<usize>,
    ys: std::ops::Range<usize>,
) -> f64 {
    let (mut green, mut total) = (0, 0);
    for y in ys {
        for x in xs.clone() {
            total += 1;
            green += is_green(image[y][x]) as u32;
        }
    }
    green as f64 / total as f64
}

#[test]
fn a_flat_neutral_card_with_grain_reads_as_a_solid_green_block_with_cast_off() {
    let mut b = Bench::new("cast-off-grain", None);
    b.configure(&[]);
    // Grain of up to 2 % per channel: a pixel on its own is often more than the 3 % tolerance from neutral.
    let pixels = grainy(0.45, [0.0; 3], [0.0; 3], GW, 0.02);
    let off_neutral = (0..GW * GH)
        .filter(|i| {
            let p = &pixels[*i as usize * 4..*i as usize * 4 + 3];
            p.iter().cloned().fold(f32::MIN, f32::max) - p.iter().cloned().fold(f32::MAX, f32::min)
                > 0.03
        })
        .count();
    assert!(
        off_neutral as f64 > 0.1 * (GW * GH) as f64,
        "the grain pushes plenty of single pixels past the tolerance: {off_neutral}"
    );
    b.rig.play(GW, GH, &pixels, |rig| {
        poll(rig, &mut b.conversion, &b.display)
    });
    let image = drawn(&b);
    let share = green_share(&image, 8..GW as usize - 8, 8..GH as usize - 8);
    assert!(share > 0.99, "{share:.3} of the card is green");
}

#[test]
fn a_grey_card_beside_a_saturated_patch_keeps_its_hard_edge_in_both_modes() {
    for saved in [&[][..], &CAST[..]] {
        let mut b = Bench::new("cast-patch-edge", None);
        b.configure(saved);
        let split = GW / 2;
        // Neutral left, a saturated patch of the same brightness right, both grainy.
        let pixels: Vec<f32> = (0..GH)
            .flat_map(|y| {
                (0..GW).flat_map(move |x| {
                    let n = |c: u32| grain(x, y, c) * 0.01;
                    if x < split {
                        [0.45 + n(0), 0.45 + n(1), 0.45 + n(2), 1.0]
                    } else {
                        [0.62 + n(0), 0.40 + n(1), 0.30 + n(2), 1.0]
                    }
                })
            })
            .collect();
        b.rig.play(GW, GH, &pixels, |rig| {
            poll(rig, &mut b.conversion, &b.display)
        });
        let image = drawn(&b);
        let s = split as usize;
        // The patch is Luma grey right up to its edge; the card is tinted or green right up to it.
        for y in 8..GH as usize - 8 {
            for x in s + 1..s + 6 {
                let p = image[y][x];
                assert!(
                    p[0].abs_diff(p[1]) <= 1 && p[1].abs_diff(p[2]) <= 1,
                    "{saved:?}: patch pixel {x},{y} is grey: {p:?}"
                );
            }
        }
        let share_near_edge = if saved.is_empty() {
            green_share(&image, s - 3..s, 8..GH as usize - 8)
        } else {
            let tinted = (8..GH as usize - 8)
                .flat_map(|y| (s - 3..s).map(move |x| (x, y)))
                .filter(|(x, y)| {
                    let p = image[*y][*x];
                    p[0].abs_diff(p[2]) > 4
                })
                .count();
            tinted as f64 / (3.0 * (GH as f64 - 16.0))
        };
        assert!(
            share_near_edge > 0.8,
            "{saved:?}: card keeps its colour up to the edge ({share_near_edge:.2})"
        );
    }
}

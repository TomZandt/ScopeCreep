//! The Vectorscope's Chart mode (#329, spec #322, ADR 0065), driven at the Feed seam: a ColorChecker on a coloured
//! wall goes in through the synthetic Feed writer, the app's Display set measures and draws it as the window does,
//! and the tests read what the Vectorscope counted (the bins), drew (the pixels) and wrote (its numbers). Expected
//! positions come from the standard BT.709 Cb/Cr constants and the chart code of #52; the expected delta E of a
//! cast chart is the stdlib Python re-derivation of #326 (see `chart_targets.rs`), never this module's own maths.
//! Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::chart_overlay::VECTORSCOPE_PROMPT;
use scopecreep::chart_quad::{PATCHES, Quad};
use scopecreep::colour_setup::{ColourSetup, KnownColourSetup, Provenance, Science};
use scopecreep::display::{DisplayContext, DisplaySet, ScopeHandles};
use scopecreep::panel_grid::PanelLayout;
use scopecreep::settings::PanelSettings;
use scopecreep::vectorscope::{PlotSquare, SETTINGS, Zoom};
use scopecreep::vectorscope_chart::{ChartState, Ready};
use scopecreep_accuracy::colorchecker::{ColorChecker, Frame, TimelineSpace};
use scopecreep_accuracy::colour::{REC709, V3};

const V: &str = "Vectorscope";
const W: u32 = 600;
const H: u32 = 400;
const WALL: V3 = [0.62, 0.42, 0.22];

struct Bench {
    rig: Rig,
    set: DisplaySet,
    scopes: ScopeHandles,
    settings: PanelSettings,
    context: DisplayContext,
}

fn rec709_yrgb() -> DisplayContext {
    DisplayContext {
        colour_setup: Some(KnownColourSetup {
            setup: ColourSetup::new(
                Some(Science::Yrgb),
                "Rec.709 Gamma 2.4".into(),
                "Rec.709 Gamma 2.4".into(),
                None,
                None,
                None,
                None,
            ),
            provenance: Provenance::Manual,
        }),
        colour_label: "Rec.709".into(),
        ..DisplayContext::default()
    }
}

impl Bench {
    fn new(name: &str) -> Bench {
        let rig = Rig::new(name);
        let (set, scopes) =
            DisplaySet::standard_with_handles(&rig.device, &rig.queue, TARGET, false);
        let mut b = Bench {
            set,
            scopes,
            settings: PanelSettings::default(),
            context: rec709_yrgb(),
            rig,
        };
        b.settings.set(V, "plots", "100");
        b.reconfigure();
        b
    }

    fn reconfigure(&self) {
        self.set.configure(&self.context, &self.settings);
    }

    fn choose(&mut self, key: &str, value: &str) {
        self.settings.set(V, key, value);
        self.reconfigure();
    }

    fn index(&self) -> usize {
        self.set.names().iter().position(|n| *n == V).unwrap()
    }

    fn probe(&self) -> scopecreep::chart_quad::ChartProbe {
        self.set.chart_mode().probe(&self.rig.device)
    }

    /// The chart drawn over the whole picture (the frame is the chart's grid).
    fn draw_chart(&self) {
        self.probe()
            .set_quad(Some(Quad::from_diagonal([0.0, 0.0], [W as f64, H as f64])));
    }

    fn play(&mut self, pixels: &[f32]) {
        let set = &self.set;
        self.rig.play(W, H, pixels, |rig| {
            rig.poll(|encoder, frame| set.on_frame(encoder, frame))
        });
        // The chart's readings arrive when the GPU has finished its copy.
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn ready(&self) -> Ready {
        match self.scopes.vectorscope.chart_readout() {
            ChartState::Ready(r) => *r,
            other => panic!("not ready: {other:?}"),
        }
    }

    fn panel(&self, width: u32, height: u32) -> PanelLayout {
        PanelLayout::new([10.0, 10.0, width as f32 - 20.0, height as f32 - 20.0], 1.0)
    }

    fn render(&self, width: u32, height: u32) -> Vec<u8> {
        let panel = self.panel(width, height);
        self.rig.render(width, height, |pass| {
            self.set.draw(
                pass,
                self.index(),
                panel.content,
                [width as f32, height as f32],
                1.0,
            );
        })
    }

    fn texts(&self, width: u32, height: u32) -> Vec<String> {
        self.set
            .scale_texts(self.index(), self.panel(width, height).content, 1.0)
            .into_iter()
            .map(|t| t.text)
            .collect()
    }
}

fn weights() -> [f64; 3] {
    [0.2126, 0.7152, 0.0722]
}

fn cb_cr(rgb: V3) -> [f64; 2] {
    let w = weights();
    let y = w[0] * rgb[0] + w[1] * rgb[1] + w[2] * rgb[2];
    [(rgb[2] - y) / 1.8556, (rgb[0] - y) / 1.5748]
}

fn encode(l: f64) -> f64 {
    l.max(0.0).powf(1.0 / 2.4)
}

/// The chart as Output code values (Rec.709 Gamma 2.4 as sent), `stops` over true reflectance with `cast` on its
/// linear light, on the wall; and the code value each patch has.
fn chart(
    edition: scopecreep::chart_reference::Edition,
    stops: f64,
    cast: V3,
) -> (Vec<f32>, Vec<V3>) {
    let layout: Frame = ColorChecker::new(TimelineSpace::AcesCg).frame(W, H);
    let mut pixels = vec![0.0f32; (W * H * 4) as usize];
    for px in pixels.as_chunks_mut::<4>().0 {
        *px = [
            encode(WALL[0]) as f32,
            encode(WALL[1]) as f32,
            encode(WALL[2]) as f32,
            1.0,
        ];
    }
    let gain = 2f64.powf(stops);
    let mut codes = Vec::new();
    for (i, p) in scopecreep::chart_reference::reference_patches(edition)
        .iter()
        .enumerate()
    {
        let l = p.linear(&REC709);
        let code: V3 = [0, 1, 2].map(|c| encode((l[c] * gain * cast[c]).min(1.0)));
        codes.push(code);
        let r = layout.patch_rect(i + 1);
        for y in r.y0..r.y1 {
            let row = H - 1 - y;
            for x in r.x0..r.x1 {
                let at = ((row * W + x) * 4) as usize;
                for c in 0..3 {
                    pixels[at + c] = code[c] as f32;
                }
            }
        }
    }
    (pixels, codes)
}

use scopecreep::chart_reference::Edition;

fn pixel(image: &[u8], width: u32, at: [f32; 2]) -> [u8; 3] {
    let i = (at[1] as usize * width as usize + at[0] as usize) * 4;
    [image[i], image[i + 1], image[i + 2]]
}

/// The 100 % plot's square in a Panel drawn in Chart mode (the plots have the whole Panel).
fn chart_square(panel: &PanelLayout) -> PlotSquare {
    PlotSquare::new(panel.content, 1.0)
}

/// Cyan (patch 18) is outside Rec.709: its red is below zero in the picture, so its window reads clipped and says
/// nothing, where the target keeps its negative red.
const CYAN: usize = 17;
const MIN_BOX: f32 = scopecreep::style::SPACE_CHART_MIN_BOX;
const RW: u32 = 900;
const RH: u32 = 1100;

#[test]
fn the_chip_drives_chart_mode_and_a_chart_not_yet_drawn_says_so_briefly() {
    let mut b = Bench::new("vc-chip");
    assert!(!b.set.chart_mode().on());
    b.choose("chart", "on");
    assert!(b.set.chart_mode().on());
    let (pixels, _) = chart(Edition::Classic, 0.0, [1.0; 3]);
    b.play(&pixels);
    // Nothing of the picture is plotted without a chart, and the Panel says what to do.
    assert_eq!(b.scopes.vectorscope.plots().x1.total(), 0);
    assert_eq!(b.texts(RW, RH), VECTORSCOPE_PROMPT.to_vec());
    b.choose("chart", "off");
    assert!(!b.set.chart_mode().on());
    assert!(b.texts(RW, RH).is_empty());
}

#[test]
fn only_the_colours_inside_the_sample_windows_are_plotted() {
    let mut b = Bench::new("vc-windows");
    b.choose("chart", "on");
    b.draw_chart();
    let (pixels, codes) = chart(Edition::Classic, -1.0, [1.0; 3]);
    b.play(&pixels);
    let x1 = b.scopes.vectorscope.plots().x1;
    // 24 windows of 60 % of a 100 x 100 cell: 60 x 60 pixels each, and nothing else (not the wall, not the gaps).
    let total = x1.total() as f64;
    assert!(
        (total - 24.0 * 3600.0).abs() < 24.0 * 3600.0 * 0.02,
        "{total}"
    );
    let [wall_cb, wall_cr] = cb_cr(WALL.map(encode));
    assert_eq!(x1.near(wall_cb, wall_cr), 0, "the wall is not plotted");
    // Each patch's pixels sit at its own Cb/Cr, all in one cluster.
    for (i, code) in codes.iter().enumerate() {
        let [cb, cr] = cb_cr(*code);
        assert!(
            x1.near(cb, cr) >= 3600 * 8 / 10,
            "patch {} at {cb:.3},{cr:.3}: {}",
            i + 1,
            x1.near(cb, cr)
        );
    }
}

#[test]
fn the_window_size_is_adjustable_and_rubbish_falls_back() {
    let mut b = Bench::new("vc-share");
    b.choose("chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(Edition::Classic, -1.0, [1.0; 3]);
    b.choose("chart-window", "100");
    b.play(&pixels);
    assert_eq!(b.probe().window_share(), 1.0);
    let whole = b.scopes.vectorscope.plots().x1.total() as f64;
    assert!(
        (whole - 24.0 * 10000.0).abs() < 24.0 * 10000.0 * 0.02,
        "{whole}"
    );
    b.choose("chart-window", "40");
    b.play(&pixels);
    assert!((b.probe().window_share() - 0.4).abs() < 1e-9);
    let small = b.scopes.vectorscope.plots().x1.total() as f64;
    assert!(
        (small - 24.0 * 1600.0).abs() < 24.0 * 1600.0 * 0.03,
        "{small}"
    );

    let defs = &SETTINGS;
    let mut s = PanelSettings::default();
    for (key, rubbish, fallback) in [
        ("chart", "perhaps", "off"),
        ("chart-edition", "bogus", "classic"),
        ("chart-window", "999", "100"),
        ("chart-window", "wide", "60"),
    ] {
        s.set(V, key, rubbish);
        assert_eq!(s.resolve(V, defs)[key], fallback, "{key}={rubbish}");
    }
    // The choices survive the save.
    let mut s = PanelSettings::default();
    s.set(V, "chart", "on");
    s.set(V, "chart-edition", "legacy");
    s.set(V, "chart-window", "45");
    let back = PanelSettings::from_text(&s.to_text()).resolve(V, defs);
    assert_eq!(
        (
            back["chart"].as_str(),
            back["chart-edition"].as_str(),
            back["chart-window"].as_str()
        ),
        ("on", "legacy", "45")
    );
}

#[test]
fn a_correct_chart_at_the_nominal_exposure_lands_every_cluster_in_its_box() {
    let mut b = Bench::new("vc-nominal");
    b.choose("chart", "on");
    b.draw_chart();
    let (pixels, codes) = chart(Edition::Classic, 0.0, [1.0; 3]);
    b.play(&pixels);
    let ready = b.ready();
    for (i, code) in codes.iter().enumerate().filter(|(i, _)| *i != CYAN) {
        let [cb, cr] = cb_cr(*code);
        let t = &ready.targets.patches[i];
        let off = (cb - t.cb).hypot(cr - t.cr);
        assert!(
            (cb - t.cb).abs() < ready.box_half[i] && (cr - t.cr).abs() < ready.box_half[i],
            "patch {} off by {off:.4} (box half {:.4})",
            i + 1,
            ready.box_half[i]
        );
        assert!(off < 3e-3, "patch {}: {off:.5}", i + 1);
        assert!(ready.delta_e[i].unwrap() < 0.1, "patch {}", i + 1);
    }
    assert!(ready.delta_e[CYAN].is_none());
    assert!(ready.flagged.iter().all(|f| !f));
}

#[test]
fn the_boxes_stay_where_they_are_when_the_picture_changes_and_the_dots_move() {
    let mut b = Bench::new("vc-fixed");
    b.choose("chart", "on");
    b.draw_chart();
    let (nominal, codes) = chart(Edition::Classic, 0.0, [1.0; 3]);
    b.play(&nominal);
    let before = b.ready();
    let x1 = b.scopes.vectorscope.plots().x1;
    // Patches that are clearly chromatic: their dot sits on the box now.
    let chromatic: Vec<usize> = (0..18).filter(|i| *i != CYAN).collect();
    for i in &chromatic {
        let t = &before.targets.patches[*i];
        assert!(x1.near(t.cb, t.cr) >= 3600 * 8 / 10, "patch {}", i + 1);
    }
    // Exposure and then a colour cast in Resolve: the targets and boxes are the very same numbers.
    let mut moved = 0;
    for (stops, cast) in [(-1.2, [1.0; 3]), (0.0, [1.1, 1.0, 0.9])] {
        let (changed, changed_codes) = chart(Edition::Classic, stops, cast);
        b.play(&changed);
        let after = b.ready();
        assert_eq!(after.targets.patches, before.targets.patches);
        assert_eq!(after.box_half, before.box_half);
        // An exposure error shows in the stops, a cast in the colour delta E.
        if stops != 0.0 {
            assert!(after.stops[21].unwrap().abs() > 1.0);
        } else {
            assert!(after.delta_e[21].unwrap() > 1.0);
        }
        // The dots moved: where a patch sat on its target there is now (next to) nothing.
        let x1 = b.scopes.vectorscope.plots().x1;
        for i in &chromatic {
            let (was, now) = (cb_cr(codes[*i]), cb_cr(changed_codes[*i]));
            if (was[0] - now[0]).hypot(was[1] - now[1]) > 0.01 {
                let t = &before.targets.patches[*i];
                assert!(x1.near(t.cb, t.cr) < 3600 / 10, "patch {}", i + 1);
                assert!(x1.near(now[0], now[1]) >= 3600 * 8 / 10, "patch {}", i + 1);
                moved += 1;
            }
        }
    }
    assert!(moved >= 20, "{moved} dots moved");
}

#[test]
fn a_cast_moves_the_clusters_off_their_boxes_by_the_expected_colour_delta_e_and_the_greys_read_stops()
 {
    // 10 % more red in linear light, Rec.709 in and out: the stdlib re-derivation of #326, colour only (each
    // patch's luminance scaled to its target's) for all 24, and the greys' exposure in stops.
    const COLOUR: [f64; 24] = [
        1.5249, 1.8106, 1.3206, 1.3694, 1.7871, 0.5017, 1.5688, 0.6705, 0.9268, 1.0860, 1.4643,
        2.3309, 0.3139, 0.3323, 0.5954, 2.4758, 1.2100, 0.3340, 5.0801, 4.3885, 3.7858, 3.0067,
        2.3864, 1.6659,
    ];
    const STOPS: [f64; 6] = [0.0303, 0.0301, 0.0298, 0.0303, 0.0296, 0.0302];
    let mut b = Bench::new("vc-cast");
    b.choose("chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(Edition::Classic, 0.0, [1.1, 1.0, 1.0]);
    b.play(&pixels);
    let ready = b.ready();
    for (i, expected) in COLOUR.iter().enumerate().filter(|(i, _)| *i != CYAN) {
        let got = ready.delta_e[i].unwrap();
        assert!(
            (got - expected).abs() < 0.05,
            "patch {}: {got} vs {expected}",
            i + 1
        );
    }
    for (i, expected) in STOPS.iter().enumerate() {
        assert!(ready.stops[i].is_none() && ready.stops[18 + i].is_some());
        let got = ready.stops[18 + i].unwrap();
        assert!(
            (got - expected).abs() < 0.01,
            "patch {}: {got} vs {expected}",
            19 + i
        );
    }
    // Flagging: the worst three by colour delta E beyond their tolerance (about 2), and a grey beyond 0.3 stop
    // (none here).
    let mut over: Vec<usize> = (0..PATCHES)
        .filter(|i| *i != CYAN && COLOUR[*i] > ready.targets.tolerance(i + 1))
        .collect();
    over.sort_by(|a, b| COLOUR[*b].partial_cmp(&COLOUR[*a]).unwrap());
    over.truncate(3);
    over.sort();
    let flagged: Vec<usize> = (0..PATCHES).filter(|i| ready.flagged[*i]).collect();
    assert!(!flagged.is_empty() && flagged.len() <= 3, "{flagged:?}");
    assert_eq!(flagged, over);
    // The numbers are on the chart in the Channel Viewer now, not under the plots.
    assert!(b.texts(RW, RH).is_empty());
}

#[test]
fn an_exposure_change_leaves_the_colour_numbers_and_moves_the_stops_by_the_change() {
    let mut b = Bench::new("vc-exposure");
    b.choose("chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(Edition::Classic, 0.0, [1.0; 3]);
    b.play(&pixels);
    let base = b.ready();
    assert!(base.flagged.iter().all(|f| !f));
    let (pixels, _) = chart(Edition::Classic, -0.4, [1.0; 3]);
    b.play(&pixels);
    let under = b.ready();
    for i in (0..PATCHES).filter(|i| *i != CYAN) {
        assert!(
            (under.delta_e[i].unwrap() - base.delta_e[i].unwrap()).abs() < 0.02,
            "patch {}",
            i + 1
        );
    }
    for i in 18..PATCHES {
        let change = under.stops[i].unwrap() - base.stops[i].unwrap();
        assert!((change + 0.4).abs() < 0.01, "patch {}: {change}", i + 1);
        assert!(
            under.flagged[i],
            "{:.2} stops is beyond the tolerance",
            under.stops[i].unwrap()
        );
    }
    // A small exposure error is inside the tolerance and nothing is flagged.
    let (pixels, _) = chart(Edition::Classic, 0.2, [1.0; 3]);
    b.play(&pixels);
    assert!(b.ready().flagged.iter().all(|f| !f));
}

#[test]
fn classic_and_legacy_move_the_targets() {
    let mut b = Bench::new("vc-editions");
    b.choose("chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(Edition::Legacy, 0.0, [1.0; 3]);
    b.play(&pixels);
    let classic = b.ready();
    assert!(classic.delta_e.iter().flatten().any(|d| *d > 0.3));
    b.choose("chart-edition", "legacy");
    b.play(&pixels);
    let legacy = b.ready();
    assert!(legacy.delta_e.iter().flatten().all(|d| *d < 0.1));
    let moved = (0..PATCHES)
        .filter(|i| {
            let (c, l) = (&classic.targets.patches[*i], &legacy.targets.patches[*i]);
            (c.cb - l.cb).hypot(c.cr - l.cr) > 1e-4
        })
        .count();
    assert!(moved >= 12, "{moved}");
    // A box is never tighter than the doubt between the editions.
    for i in 0..PATCHES {
        assert!(legacy.targets.tolerance(i + 1) >= 2.0);
    }
}

#[test]
fn chart_mode_drops_the_bar_targets_and_draws_the_24_boxes() {
    let mut b = Bench::new("vc-boxes");
    // Chart mode off: the 75 % bar boxes are there (the baseline for the checks below).
    let (pixels, _) = chart(Edition::Classic, -0.5, [1.0; 3]);
    b.play(&pixels);
    let panel = b.panel(RW, RH);
    let bars = scopecreep::vectorscope::bar_targets(weights(), 0.75);
    let corner = |sq: &PlotSquare| {
        let [l, t, _, _] = sq.plot;
        [l + 3.0, t + 3.0]
    };
    let edge = |sq: &PlotSquare, cb: f64, cr: f64| {
        let [x, y] = sq.position(cb, cr, Zoom::X1);
        let half =
            (scopecreep::vectorscope::TARGET_HALF / Zoom::X1.half_extent()) as f32 * sq.radius();
        [x + half, y]
    };
    let off_image = b.render(RW, RH);
    let off_sq = PlotSquare::new(panel.content, 1.0);
    let background = pixel(&off_image, RW, corner(&off_sq));
    for [cb, cr] in bars {
        assert_ne!(pixel(&off_image, RW, edge(&off_sq, cb, cr)), background);
    }

    b.choose("chart", "on");
    b.draw_chart();
    b.play(&pixels);
    let ready = b.ready();
    let image = b.render(RW, RH);
    let sq = chart_square(&panel);
    let background = pixel(&image, RW, corner(&sq));
    for [cb, cr] in bars {
        assert_eq!(
            pixel(&image, RW, edge(&sq, cb, cr)),
            background,
            "a bar target is still drawn at {cb:.3},{cr:.3}"
        );
    }
    // 24 boxes: the right edge of each chromatic patch's box is drawn (the neutrals share the middle, on the axes).
    for i in 0..18 {
        let t = &ready.targets.patches[i];
        let [x, y] = sq.position(t.cb, t.cr, Zoom::X1);
        let half = (ready.box_half[i] / Zoom::X1.half_extent()) as f32 * sq.radius();
        let on = pixel(&image, RW, [x + half.max(MIN_BOX), y]);
        let beyond = pixel(&image, RW, [x + half.max(MIN_BOX) + 7.0, y]);
        assert_ne!(on, beyond, "no box edge for patch {}", i + 1);
    }
}

#[test]
fn with_chart_mode_off_the_vectorscope_is_pixel_identical_to_before() {
    let mut b = Bench::new("vc-identical");
    let (pixels, _) = chart(Edition::Classic, -0.5, [1.0; 3]);
    b.play(&pixels);
    let before = b.render(RW, RH);
    // The chip on and off again, a chart drawn and the window changed: the Panel is as it was.
    b.choose("chart", "on");
    b.draw_chart();
    b.choose("chart-window", "30");
    b.choose("chart", "off");
    b.play(&pixels);
    assert_eq!(b.render(RW, RH), before);
    assert!(b.scopes.vectorscope.plots().x1.total() > 100_000);
}

#[test]
fn an_unsupported_setup_says_so_with_a_short_message() {
    let mut b = Bench::new("vc-empty");
    b.choose("chart", "on");
    // HLG has no Output Conversion the targets could go through.
    b.context.colour_setup = Some(KnownColourSetup {
        setup: ColourSetup::new(
            Some(Science::Yrgb),
            "Rec.2100 HLG".into(),
            "Rec.2100 HLG".into(),
            None,
            None,
            None,
            None,
        ),
        provenance: Provenance::Manual,
    });
    b.reconfigure();
    b.draw_chart();
    let (pixels, _) = chart(Edition::Classic, -0.5, [1.0; 3]);
    b.play(&pixels);
    let texts = b.texts(RW, RH);
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts[0].contains("cannot place targets"), "{texts:?}");
}

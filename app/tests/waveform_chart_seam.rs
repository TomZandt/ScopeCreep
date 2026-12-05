//! The Waveform's Chart mode (#331, spec #322, ADR 0065), driven at the Feed seam: a ColorChecker on a coloured wall
//! goes in through the synthetic Feed writer, the app's Display set measures and draws it as the window does, and
//! the tests read what the Waveform counted (its counts), drew (the pixels) and wrote (its words). Expected codes
//! come from the standard BT.709 luma weights and the Rec.709 Gamma 2.4 encoding, never this module's own maths.
//! Also the one shared Chart chip across the Vectorscope, the Waveform and the Channel Viewer. Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::chart_overlay::VECTORSCOPE_PROMPT;
use scopecreep::chart_quad::{DEFAULT_WINDOW, Quad};
use scopecreep::colour_setup::{ColourSetup, KnownColourSetup, Provenance, Science};
use scopecreep::display::{DisplayContext, DisplaySet, ScopeHandles};
use scopecreep::panel_grid::PanelLayout;
use scopecreep::settings::PanelSettings;
use scopecreep::waveform::PlotLayout;
use scopecreep_accuracy::colorchecker::{ColorChecker, Frame, TimelineSpace};
use scopecreep_accuracy::colour::{REC709, V3};

const WAVEFORM: &str = "Waveform";
const VECTORSCOPE: &str = "Vectorscope";
const VIEWER: &str = "Channel Viewer";
const W: u32 = 600;
const H: u32 = 400;
const WALL: V3 = [0.62, 0.42, 0.22];
const RW: u32 = 900;
const RH: u32 = 600;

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
        let b = Bench {
            set,
            scopes,
            settings: PanelSettings::default(),
            context: rec709_yrgb(),
            rig,
        };
        b.reconfigure();
        b
    }

    fn reconfigure(&self) {
        self.set.configure(&self.context, &self.settings);
    }

    fn index(&self, name: &str) -> usize {
        self.set.names().iter().position(|n| *n == name).unwrap()
    }

    /// A chip chosen on Panel `name`, as the window does.
    fn choose(&mut self, name: &str, key: &str, value: &str) {
        let index = self.index(name);
        self.set.choose(index, &mut self.settings, key, value);
        self.reconfigure();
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

    fn panel(&self) -> PanelLayout {
        PanelLayout::new([10.0, 10.0, RW as f32 - 20.0, RH as f32 - 20.0], 1.0)
    }

    fn render(&self) -> Vec<u8> {
        let panel = self.panel();
        self.rig.render(RW, RH, |pass| {
            self.set.draw(
                pass,
                self.index(WAVEFORM),
                panel.content,
                [RW as f32, RH as f32],
                1.0,
            );
        })
    }

    fn texts(&self) -> Vec<scopecreep::display::ScaleText> {
        self.set
            .scale_texts(self.index(WAVEFORM), self.panel().content, 1.0)
    }

    /// The Chart chip's state on Panel `name`'s title bar: `None` when it has no such chip.
    fn chip(&self, name: &str) -> Option<bool> {
        let toolbar = self.set.toolbar(self.index(name), &self.settings);
        toolbar
            .chips
            .iter()
            .position(|c| c.text == "Chart")
            .map(|i| toolbar.on[i])
    }
}

fn encode(l: f64) -> f64 {
    l.max(0.0).powf(1.0 / 2.4)
}

/// The chart as Output code values (Rec.709 Gamma 2.4 as sent), `stops` over true reflectance, on the wall; and the
/// code value each patch has.
fn chart(stops: f64) -> (Vec<f32>, Vec<V3>) {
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
    for (i, p) in scopecreep::chart_reference::reference_patches(
        scopecreep::chart_reference::Edition::Classic,
    )
    .iter()
    .enumerate()
    {
        let l = p.linear(&REC709);
        let code: V3 = [0, 1, 2].map(|c| encode((l[c] * gain).min(1.0)));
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

/// The BT.709 luma of Output code values, on the 10-bit scale the Levels give.
fn code_of(b: &Bench, rgb: V3) -> f64 {
    let y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    let (scale, offset) = b
        .scopes
        .luma_waveform
        .measurement()
        .levels
        .scale_and_offset();
    y * scale + offset
}

#[test]
fn the_chart_chip_is_one_switch_on_the_vectorscope_the_waveform_and_the_channel_viewer() {
    let mut b = Bench::new("wf-chip");
    for name in [VECTORSCOPE, WAVEFORM, VIEWER] {
        assert_eq!(b.chip(name), Some(false), "{name} has the Chart chip, off");
    }
    assert!(!b.set.chart_mode().on());
    // On from any one of them: on in all three.
    for from in [VECTORSCOPE, WAVEFORM, VIEWER] {
        b.choose(from, "chart", "on");
        assert!(b.set.chart_mode().on(), "on from {from}");
        for name in [VECTORSCOPE, WAVEFORM, VIEWER] {
            assert_eq!(b.chip(name), Some(true), "{name} is on after {from}");
        }
        // And off from any one of them: off in all three.
        let other = if from == VIEWER { WAVEFORM } else { VIEWER };
        b.choose(other, "chart", "off");
        assert!(!b.set.chart_mode().on(), "off from {other}");
        for name in [VECTORSCOPE, WAVEFORM, VIEWER] {
            assert_eq!(b.chip(name), Some(false), "{name} is off after {other}");
        }
    }
}

#[test]
fn a_panel_that_joins_with_the_chips_apart_is_brought_in_line() {
    let mut b = Bench::new("wf-sync");
    // Saved settings where only the Vectorscope had it on, as before the chip was shared.
    b.settings.set(VECTORSCOPE, "chart", "on");
    b.set.sync_chart(&mut b.settings);
    b.reconfigure();
    for name in [VECTORSCOPE, WAVEFORM, VIEWER] {
        assert_eq!(b.chip(name), Some(true), "{name}");
    }
    // Nothing to change when they already agree.
    let version = b.settings.version();
    b.set.sync_chart(&mut b.settings);
    assert_eq!(b.settings.version(), version);
}

#[test]
fn the_chart_choice_is_saved_and_the_window_defaults_to_half_a_patch() {
    let mut b = Bench::new("wf-save");
    assert_eq!(DEFAULT_WINDOW, 0.5);
    assert_eq!(scopecreep::vectorscope_chart::WINDOW_AMOUNT.default, 50.0);
    // Nothing chosen: the middle 50 % of each patch, on the probe and in the setting.
    b.choose(WAVEFORM, "chart", "on");
    assert_eq!(b.probe().window_share(), 0.5);
    let vs = b.set.settings_of(b.index(VECTORSCOPE), &b.settings);
    assert_eq!(vs["chart-window"], "50");
    // The chip's choice is saved on every Panel and read back.
    let back = PanelSettings::from_text(&b.settings.to_text());
    for name in [VECTORSCOPE, WAVEFORM, VIEWER] {
        let own = back.resolve(name, b.set.setting_defs(b.index(name)));
        assert_eq!(own["chart"], "on", "{name}");
    }
    // A window the user chose is still honoured (20 to 100 %).
    b.choose(VECTORSCOPE, "chart-window", "70");
    assert!((b.probe().window_share() - 0.7).abs() < 1e-9);
}

#[test]
fn only_the_six_grey_patches_are_plotted() {
    let mut b = Bench::new("wf-greys");
    let (pixels, codes) = chart(0.0);
    // Off, the whole picture is plotted.
    b.play(&pixels);
    assert_eq!(b.scopes.luma_waveform.counts().total(), (W * H) as u64);
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    b.play(&pixels);
    let counts = b.scopes.luma_waveform.counts();
    // Six windows of 50 % of a 100 x 100 cell: 50 x 50 pixels each, and nothing else (not the wall, not the gaps,
    // not the other 18 patches).
    let total = counts.total() as f64;
    assert!(
        (total - 6.0 * 2500.0).abs() < 6.0 * 2500.0 * 0.02,
        "{total}"
    );
    // Each grey's pixels sit in its own columns (cell i is columns 100 i to 100 i + 99, the window the middle 50)
    // at its own code; every other patch's code, and the wall's, is absent from the plot.
    for (i, code) in codes[18..].iter().enumerate() {
        let row = code_of(&b, *code).round() as u32;
        let column = 100 * i as u32 + 50;
        let near: u32 = (row.saturating_sub(1)..=row + 1)
            .map(|c| counts.at(column, c))
            .sum();
        assert_eq!(near, 50, "grey {} at code {row}, column {column}", 19 + i);
        assert_eq!(counts.at(100 * i as u32 + 10, row), 0, "outside its window");
    }
    let wall = code_of(&b, WALL.map(encode)).round() as u32;
    for column in 0..W {
        assert_eq!(counts.at(column, wall), 0, "the wall is not plotted");
    }
    for (i, code) in codes[..18].iter().enumerate() {
        let row = code_of(&b, *code).round() as u32;
        // A colour patch's code can share a row with a grey's; those columns are the greys' and hold 50.
        for column in 0..W {
            let grey_cell = (column / 100) as usize;
            let in_grey_window =
                (100 * grey_cell as u32 + 25..100 * grey_cell as u32 + 75).contains(&column);
            if !in_grey_window {
                assert_eq!(
                    counts.at(column, row),
                    0,
                    "patch {} in column {column}",
                    i + 1
                );
            }
        }
    }
}

#[test]
fn chart_mode_off_is_pixel_identical_to_the_waveform_that_never_had_it() {
    let mut b = Bench::new("wf-off");
    let (pixels, _) = chart(0.0);
    b.play(&pixels);
    let before = b.render();
    let counts = b.scopes.luma_waveform.counts();
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    b.play(&pixels);
    assert_ne!(b.render(), before, "chart mode changes the picture drawn");
    b.choose(VIEWER, "chart", "off");
    b.play(&pixels);
    assert_eq!(b.scopes.luma_waveform.counts(), counts);
    assert_eq!(b.render(), before);
}

#[test]
fn the_targets_are_the_six_greys_fixed_reference_luma_across_their_columns() {
    let mut b = Bench::new("wf-targets");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (nominal, codes) = chart(0.0);
    b.play(&nominal);
    let lines = b.scopes.luma_waveform.chart_targets(W);
    assert_eq!(lines.len(), 6);
    for (i, line) in lines.iter().enumerate() {
        assert_eq!(line.patch, 19 + i);
        // Fixed at the reference: a chart at the nominal exposure lands each grey on its line (the reference
        // greys sit within a code or two of the 8-bit-free float chart).
        let want = code_of(&b, codes[18 + i]);
        assert!(
            (line.code as f64 - want).abs() < 1.0,
            "grey {}: target {} vs chart {want}",
            line.patch,
            line.code
        );
        // The window's columns, as shares of the picture's width: the middle half of cell i.
        let (l, r) = (
            (100.0 * i as f32 + 25.0) / W as f32,
            (100.0 * i as f32 + 75.0) / W as f32,
        );
        assert!(
            (line.left - l).abs() < 1e-4 && (line.right - r).abs() < 1e-4,
            "{line:?}"
        );
    }
    // The picture changes (a stop under, then a stop over, then a cast): the targets are the very same numbers.
    for stops in [-1.0, 1.0] {
        let (changed, _) = chart(stops);
        b.play(&changed);
        let moved = b.scopes.luma_waveform.chart_targets(W);
        let fixed = |l: &[scopecreep::waveform_chart::TargetLine]| {
            l.iter()
                .map(|t| (t.patch, t.left, t.right, t.code, t.low, t.high))
                .collect::<Vec<_>>()
        };
        assert_eq!(fixed(&moved), fixed(&lines), "{stops} stops");
    }
}

/// The Output code of grey `code` (a neutral, Rec.709 Gamma 2.4 as sent) when it is `stops` off in display light.
fn code_after(code: f64, stops: f64) -> f64 {
    encode(code.powf(2.4) * 2f64.powf(stops))
}

#[test]
fn each_target_is_a_box_the_tolerance_band_either_side_of_the_fixed_reference_luma() {
    let mut b = Bench::new("wf-boxes");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (pixels, codes) = chart(0.0);
    b.play(&pixels);
    let lines = b.scopes.luma_waveform.chart_targets(W);
    assert_eq!(lines.len(), 6);
    for (i, l) in lines.iter().enumerate() {
        let grey = codes[18 + i];
        // The box's middle is the reference; its bottom and top are 0.3 stops under and over it, on this scale.
        let (low, high) = (
            code_of(&b, grey.map(|c| code_after(c, -0.3))),
            code_of(&b, grey.map(|c| code_after(c, 0.3))),
        );
        assert!(
            (l.low as f64 - low).abs() < 1.0,
            "grey {}: low {} vs {low}",
            l.patch,
            l.low
        );
        assert!((l.high as f64 - high).abs() < 1.0, "grey {}: high", l.patch);
        assert!(l.low < l.code && l.code < l.high, "{l:?}");
        assert!(!l.flagged, "a grey on its target is not flagged: {l:?}");
    }
}

#[test]
fn the_white_and_black_point_labels_are_the_references_in_the_waveforms_unit() {
    let mut b = Bench::new("wf-labels");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (pixels, codes) = chart(0.0);
    b.play(&pixels);
    let labels = |b: &Bench| -> Vec<String> {
        b.texts()
            .into_iter()
            .filter(|t| t.colour == Some(scopecreep::accent::current().text()))
            .map(|t| t.text)
            .collect()
    };
    // 10-bit codes: grey 19 (white point) then grey 24 (black point), as the scale writes a code.
    let (white, black) = (code_of(&b, codes[18]), code_of(&b, codes[23]));
    let mut got = labels(&b);
    got.sort();
    let mut want = vec![format!("{:.0}", white), format!("{:.0}", black)];
    want.sort();
    assert_eq!(got, want);
    // Percent of the range: black 0 %, white 100 % of video levels (64 to 940).
    b.choose(WAVEFORM, "scale_units", "percent");
    b.play(&pixels);
    let percent = |code: f64| {
        let p = ((code - 64.0) / (940.0 - 64.0) * 1000.0).round() / 10.0;
        if p.fract() == 0.0 {
            format!("{p:.0}")
        } else {
            format!("{p:.1}")
        }
    };
    let mut got = labels(&b);
    got.sort();
    let mut want = vec![percent(white.round()), percent(black.round())];
    want.sort();
    assert_eq!(got, want);
    // Off, there are none.
    b.choose(WAVEFORM, "chart", "off");
    b.play(&pixels);
    assert!(labels(&b).is_empty());
}

#[test]
fn a_grey_beyond_its_tolerance_is_flagged_as_the_vectorscope_flags_it() {
    let mut b = Bench::new("wf-flag");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    for stops in [-0.8, -0.2, 0.0, 0.2, 0.8] {
        let (pixels, codes) = chart(stops);
        b.play(&pixels);
        for l in b.scopes.luma_waveform.chart_targets(W) {
            // Rec.709 as sent has no tone curve: the exposure applied is the stops, until the grey clips.
            let light =
                |c: V3| 0.2126 * c[0].powf(2.4) + 0.7152 * c[1].powf(2.4) + 0.0722 * c[2].powf(2.4);
            let off = (light(codes[l.patch - 1]) / light(chart(0.0).1[l.patch - 1])).log2();
            // A grey that clipped reads nothing (as on the Vectorscope), so it has no flag to show.
            if codes[l.patch - 1].iter().any(|c| *c >= 0.999) {
                continue;
            }
            assert_eq!(
                l.flagged,
                off.abs() > 0.3,
                "grey {} at {stops} stops",
                l.patch
            );
        }
    }
}

#[test]
fn the_target_boxes_are_drawn_over_each_greys_columns_with_a_tick_through_the_reference() {
    let mut b = Bench::new("wf-draw");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(0.0);
    b.play(&pixels);
    let image = b.render();
    let plot = PlotLayout::fitted(b.panel().content, 1.0, [W, H]).plot();
    let ink = |c: [f32; 3]| c.map(|v| (v * 255.0).round() as i32);
    let is = |x: f32, y: f32, want: [i32; 3]| {
        let i = (y as usize * RW as usize + x as usize) * 4;
        (0..3).all(|c| (image[i + c] as i32 - want[c]).abs() <= 1)
    };
    let target = ink(scopecreep::accent::current().rgb());
    let y_of = |code: f32| plot[1] + plot[3] - (code + 0.5) / 1024.0 * plot[3];
    for l in &b.scopes.luma_waveform.chart_targets(W) {
        let (left, right) = (plot[0] + l.left * plot[2], plot[0] + l.right * plot[2]);
        let (margin, tick) = (
            scopecreep::style::CHART_BOX_MARGIN,
            scopecreep::style::CHART_BOX_TICK,
        );
        let middle = (left + right) / 2.0;
        // The box's top edge, over the middle of the box; its bottom edge likewise.
        for (edge, name) in [(l.high, "top"), (l.low, "bottom")] {
            let y = y_of(edge);
            assert!(
                (-2..=2).any(|d| is(middle.floor(), (y + d as f32).floor(), target)),
                "grey {} {name} edge at ({middle}, {y})",
                l.patch
            );
        }
        // The tick through the reference reaches past the box's side.
        let (x, y) = (left - margin - tick / 2.0, y_of(l.code));
        assert!(
            (-1..=1).any(|d| is(x.floor(), (y + d as f32).floor(), target)),
            "grey {} tick at ({x}, {y})",
            l.patch
        );
        // Between the greys' boxes, on the reference row, there is nothing.
        let gap = plot[0] + (l.right + 12.5 / W as f32) * plot[2];
        assert!(
            !(-1..=1).any(|d| is(gap.floor(), (y + d as f32).floor(), target)),
            "nothing between boxes after grey {}",
            l.patch
        );
    }
}

#[test]
fn a_flagged_grey_draws_its_box_in_the_warning_colour() {
    let mut b = Bench::new("wf-flag-draw");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(-1.0);
    b.play(&pixels);
    let image = b.render();
    let plot = PlotLayout::fitted(b.panel().content, 1.0, [W, H]).plot();
    let warning = scopecreep::style::STATUS_ERROR.map(|v| (v * 255.0).round() as i32);
    let lines = b.scopes.luma_waveform.chart_targets(W);
    assert!(
        lines.iter().all(|l| l.flagged),
        "a stop under flags every grey"
    );
    for l in &lines {
        let x = plot[0] + (l.left + l.right) / 2.0 * plot[2];
        let y = plot[1] + plot[3] - (l.high + 0.5) / 1024.0 * plot[3];
        assert!(
            (-2..=2).any(|d| {
                let i = (((y + d as f32).floor() as usize) * RW as usize + x as usize) * 4;
                (0..3).all(|c| (image[i + c] as i32 - warning[c]).abs() <= 1)
            }),
            "grey {} box is the warning colour",
            l.patch
        );
    }
}

#[test]
fn with_no_chart_drawn_nothing_is_plotted_no_targets_show_and_it_says_what_to_do() {
    let mut b = Bench::new("wf-empty");
    b.choose(WAVEFORM, "chart", "on");
    let (pixels, _) = chart(0.0);
    b.play(&pixels);
    assert_eq!(b.scopes.luma_waveform.counts().total(), 0);
    assert!(b.scopes.luma_waveform.chart_targets(W).is_empty());
    assert!(b.scopes.luma_waveform.exposure_note().is_none());
    let said: Vec<String> = b.texts().into_iter().map(|t| t.text).collect();
    for line in VECTORSCOPE_PROMPT {
        assert!(said.iter().any(|t| t == line), "{line:?} in {said:?}");
    }
    // No box anywhere in the plot.
    let image = b.render();
    let bar = scopecreep::accent::current()
        .rgb()
        .map(|c| (c * 255.0).round() as i32);
    assert!(
        !image
            .chunks(4)
            .any(|p| (0..3).all(|c| (p[c] as i32 - bar[c]).abs() <= 1))
    );
    // Drawing the chart brings the plot and the targets, and the words go.
    b.draw_chart();
    b.play(&pixels);
    assert!(b.scopes.luma_waveform.counts().total() > 0);
    assert_eq!(b.scopes.luma_waveform.chart_targets(W).len(), 6);
    let said: Vec<String> = b.texts().into_iter().map(|t| t.text).collect();
    assert!(!said.iter().any(|t| t == VECTORSCOPE_PROMPT[0]));
}

#[test]
fn the_exposure_note_names_neutral_5s_stops_and_is_silent_within_the_tolerance() {
    let mut b = Bench::new("wf-exposure");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    for (stops, want) in [
        (0.0, None),
        (-0.2, None),
        (0.25, None),
        (-0.6, Some("Exposure about 0.6 stops under")),
        (1.0, Some("Exposure about 1.0 stops over")),
        (-2.0, Some("Exposure about 2.0 stops under")),
    ] {
        let (pixels, _) = chart(stops);
        b.play(&pixels);
        let note = b.scopes.luma_waveform.exposure_note();
        assert_eq!(note.as_deref(), want, "{stops} stops");
        // On the Waveform, in the warning colour, and nowhere else.
        let shown: Vec<_> = b
            .texts()
            .into_iter()
            .filter(|t| t.text.starts_with("Exposure"))
            .collect();
        assert_eq!(shown.len(), want.iter().count(), "{stops} stops");
        for t in shown {
            assert_eq!(t.colour, Some(scopecreep::style::STATUS_ERROR_TEXT));
        }
    }
    // It reports; it never moves a target.
    let (under, _) = chart(-0.6);
    b.play(&under);
    let lines = b.scopes.luma_waveform.chart_targets(W);
    let (nominal, _) = chart(0.0);
    b.play(&nominal);
    let again = b.scopes.luma_waveform.chart_targets(W);
    let place = |l: &[scopecreep::waveform_chart::TargetLine]| {
        l.iter()
            .map(|t| (t.patch, t.left, t.right, t.code, t.low, t.high))
            .collect::<Vec<_>>()
    };
    assert_eq!(place(&again), place(&lines));
}

/// Paint patch `number` (1 to 24) of the chart over its whole cell with `rgb`: a glare, a stain, a chip.
fn spoil(pixels: &mut [f32], number: usize, rgb: V3) {
    let layout: Frame = ColorChecker::new(TimelineSpace::AcesCg).frame(W, H);
    let r = layout.patch_rect(number);
    for y in r.y0..r.y1 {
        let row = H - 1 - y;
        for x in r.x0..r.x1 {
            let at = ((row * W + x) * 4) as usize;
            for c in 0..3 {
                pixels[at + c] = rgb[c] as f32;
            }
        }
    }
}

#[test]
fn the_exposure_line_is_the_median_of_the_greys_so_one_spoilt_patch_does_not_move_it() {
    let mut b = Bench::new("wf-median");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (mut pixels, _) = chart(-0.6);
    b.play(&pixels);
    let clean = b.scopes.luma_waveform.chart_stops().unwrap().stops;
    assert!((clean + 0.6).abs() < 0.01, "{clean}");
    // A glare on one grey: the median of five at -0.6 and one wild is still -0.6 (a mean would be near zero).
    spoil(&mut pixels, 23, [1.0; 3]);
    b.play(&pixels);
    let one = b.scopes.luma_waveform.chart_stops().unwrap().stops;
    assert!((one + 0.6).abs() < 0.01, "{one}");
    assert_eq!(
        b.scopes.luma_waveform.exposure_note().as_deref(),
        Some("Exposure about 0.6 stops under")
    );
    // A patch that read nothing (a window that is black) is left out, not counted as a wild number.
    spoil(&mut pixels, 20, [0.0; 3]);
    b.play(&pixels);
    let two = b.scopes.luma_waveform.chart_stops().unwrap().stops;
    assert!(two < 0.0 && (two + 0.6).abs() < 0.8, "{two}");
}

#[test]
fn the_stops_choice_is_one_setting_every_panel_reads_and_it_is_saved() {
    use scopecreep::chart_reference::Stops;
    let mut b = Bench::new("wf-stops-choice");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(-1.0);
    b.play(&pixels);
    // Scene is the default; the Vectorscope's popover is where it is chosen (the others read it from the mode).
    assert_eq!(b.set.chart_mode().stops(), Stops::Scene);
    let vs = b.set.settings_of(b.index(VECTORSCOPE), &b.settings);
    assert_eq!(vs["chart-stops"], "scene");
    let scene = b.scopes.luma_waveform.chart_stops().unwrap();
    b.choose(VECTORSCOPE, "chart-stops", "display");
    b.play(&pixels);
    assert_eq!(b.set.chart_mode().stops(), Stops::Display);
    let display = b.scopes.luma_waveform.chart_stops().unwrap();
    // Rec.709 as sent has no tone curve: the two meanings are the same number, and it is the exposure applied.
    assert!(
        (scene.stops + 1.0).abs() < 0.01 && !scene.fell_back,
        "{scene:?}"
    );
    assert!(
        (display.stops + 1.0).abs() < 1e-3 && !display.fell_back,
        "{display:?}"
    );
    let back = PanelSettings::from_text(&b.settings.to_text());
    let own = back.resolve(VECTORSCOPE, b.set.setting_defs(b.index(VECTORSCOPE)));
    assert_eq!(own["chart-stops"], "display");
    // Anything else saved is Scene.
    let mut s = PanelSettings::default();
    s.set(VECTORSCOPE, "chart-stops", "rubbish");
    assert_eq!(
        s.resolve(VECTORSCOPE, b.set.setting_defs(b.index(VECTORSCOPE)))["chart-stops"],
        "scene"
    );
}

/// The two target labels as the Waveform writes them: the texts that carry a reference value (the accent when the
/// grey is on target, the warning colour when it is not), told from the exposure note by being only digits.
fn point_labels(b: &Bench) -> Vec<scopecreep::display::ScaleText> {
    let (accent, warning) = (
        scopecreep::accent::current().text(),
        scopecreep::style::STATUS_ERROR_TEXT,
    );
    b.texts()
        .into_iter()
        .filter(|t| t.colour == Some(accent) || t.colour == Some(warning))
        .filter(|t| t.text.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .collect()
}

#[test]
fn with_no_clear_side_a_label_goes_where_its_own_trace_is_not() {
    // A chart a quarter of the picture wide at the frame's edge (a ColorChecker held at the side of the shot): the
    // boxes are packed with no room beside them, so the label goes over or under its box, on the side away from
    // the grey's trace (under the box for a grey that read over, over it for one that read under).
    for stops in [-0.4, 0.4, -0.5, 0.5, 0.0] {
        let mut b = Bench::new("wf-label-edge");
        b.choose(WAVEFORM, "chart", "on");
        let corners = common::chart_corners([80.0, 200.0], 150.0, 0.0, 0.0);
        b.probe().set_quad(Some(Quad { corners }));
        let (pixels, codes) =
            common::chart_card(W, H, corners, WALL.map(|c| c as f32), stops, false);
        b.play(&pixels);
        let plot = PlotLayout::fitted(b.panel().content, 1.0, [W, H]).plot();
        let y_of =
            |code: f64| plot[1] as f64 + plot[3] as f64 - (code + 0.5) / 1024.0 * plot[3] as f64;
        let mut labels = point_labels(&b);
        assert_eq!(labels.len(), 2, "at {stops}: both labels are drawn");
        labels.sort_by(|a, c| extent(a).0.total_cmp(&extent(c).0));
        let line = scopecreep::style::TYPE_SCALE as f64 * scopecreep::style::TYPE_SCALE_LINE as f64;
        let lines = b.scopes.luma_waveform.chart_targets(W);
        for (t, (patch, l)) in labels.iter().zip([(18, &lines[0]), (23, &lines[5])]) {
            // A label beside its box (clear of the trace's columns) can be level with the trace; one over its
            // columns must be clear of the trace's height.
            let (left, right) = extent(t);
            let (cl, cr) = (plot[0] + l.left * plot[2], plot[0] + l.right * plot[2]);
            if right <= cl || left >= cr {
                continue;
            }
            // Where this grey's trace is, read from the card (no clipped patch: the card keeps inside 0 and 1).
            let trace = y_of(code_of(&b, codes[patch]));
            let (top, bottom) = (t.top as f64 - line / 2.0, t.top as f64 + line / 2.0);
            assert!(
                bottom < trace - 1.0 || top > trace + 1.0,
                "at {stops}: label {t:?} ({top}..{bottom}) is over its trace at {trace}"
            );
        }
    }
}

/// The horizontal extent a text is drawn in, from its glyph advance (0.6 em, at the largest size it can have).
fn extent(t: &scopecreep::display::ScaleText) -> (f32, f32) {
    let wide = t.text.chars().count() as f32 * scopecreep::style::TYPE_SCALE * 0.6;
    if t.centred {
        let middle = t.left + t.width / 2.0;
        (middle - wide / 2.0, middle + wide / 2.0)
    } else if t.right_aligned {
        (t.left + t.width - wide, t.left + t.width)
    } else {
        (t.left, t.left + wide)
    }
}

#[test]
fn the_white_and_black_point_labels_stay_clear_of_every_trace_and_follow_their_box_colour() {
    // The chart over the whole picture (no room outside the greys) and a small chart (room at both sides).
    for (what, size, at) in [
        ("a chart over the whole picture", 600.0, [300.0, 200.0]),
        ("a small chart", 180.0, [300.0, 200.0]),
    ] {
        for stops in [0.0, -0.8, 0.8] {
            let mut b = Bench::new("wf-label-clear");
            b.choose(WAVEFORM, "chart", "on");
            let corners = common::chart_corners(at, size, 0.0, 0.0);
            b.probe().set_quad(Some(Quad { corners }));
            let (pixels, _) =
                common::chart_card(W, H, corners, WALL.map(|c| c as f32), stops, false);
            b.play(&pixels);
            let plot = PlotLayout::fitted(b.panel().content, 1.0, [W, H]).plot();
            let lines = b.scopes.luma_waveform.chart_targets(W);
            let mut labels = point_labels(&b);
            assert_eq!(labels.len(), 2, "{what} at {stops}: both labels are drawn");
            // The white point's label is left of the black point's on an upright chart; each wears its own box's
            // colour (a clipped grey reads nothing, so at +0.8 stop the white's box is not red and the black's is).
            labels.sort_by(|a, c| extent(a).0.total_cmp(&extent(c).0));
            let own = [lines[0].flagged, lines[5].flagged];
            for (t, flagged) in labels.iter().zip(own) {
                let (l, r) = extent(t);
                for line in &lines {
                    // Where a trace is: its patch's columns, and the trace's own thickness.
                    let thick = scopecreep::style::CHART_TRACE_THICKEN;
                    let (tl, tr) = (
                        plot[0] + line.left * plot[2] - thick,
                        plot[0] + line.right * plot[2] + thick,
                    );
                    assert!(
                        r <= tl || l >= tr,
                        "{what} at {stops}: label {t:?} ({l}..{r}) is over grey {} columns {tl}..{tr}",
                        line.patch
                    );
                }
                // It follows its box: the warning colour when the box is red, the accent when it is not.
                let want = if flagged {
                    scopecreep::style::STATUS_ERROR_TEXT
                } else {
                    scopecreep::accent::current().text()
                };
                assert_eq!(t.colour, Some(want), "{what} at {stops}: {t:?}");
                assert!(l >= plot[0] - 0.5 && r <= plot[0] + plot[2] + 0.5, "{t:?}");
            }
        }
    }
}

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
        assert_eq!(
            b.scopes.luma_waveform.chart_targets(W),
            lines,
            "{stops} stops"
        );
    }
}

#[test]
fn the_target_bars_are_drawn_at_the_codes_over_each_greys_columns_and_nowhere_else() {
    let mut b = Bench::new("wf-draw");
    b.choose(WAVEFORM, "chart", "on");
    b.draw_chart();
    let (pixels, _) = chart(0.0);
    b.play(&pixels);
    let image = b.render();
    let plot = PlotLayout::fitted(b.panel().content, 1.0, [W, H]).plot();
    let bar = scopecreep::style::STATE_ON.map(|c| (c * 255.0).round() as i32);
    let is_bar = |x: f32, y: f32| {
        let i = (y as usize * RW as usize + x as usize) * 4;
        (0..3).all(|c| (image[i + c] as i32 - bar[c]).abs() <= 1)
    };
    let line = b.scopes.luma_waveform.chart_targets(W);
    for l in &line {
        let x = plot[0] + (l.left + l.right) / 2.0 * plot[2];
        // The bar's centre is the middle of the band the code is plotted in.
        let y = plot[1] + plot[3] - (l.code + 0.5) / 1024.0 * plot[3];
        assert!(
            (-1..=1).any(|d| is_bar(x.floor(), (y + d as f32).floor())),
            "grey {} bar at ({x}, {y})",
            l.patch
        );
        // Between the greys' windows, on the same row, there is no bar.
        let gap = plot[0] + (l.right + 12.5 / W as f32) * plot[2];
        assert!(
            !(-1..=1).any(|d| is_bar(gap.floor(), (y + d as f32).floor())),
            "no bar between windows after grey {}",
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
    // No bar anywhere in the plot.
    let image = b.render();
    let bar = scopecreep::style::STATE_ON.map(|c| (c * 255.0).round() as i32);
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
            assert_eq!(t.colour, Some(scopecreep::style::STATUS_WARNING_TEXT));
        }
    }
    // It reports; it never moves a target.
    let (under, _) = chart(-0.6);
    b.play(&under);
    let lines = b.scopes.luma_waveform.chart_targets(W);
    let (nominal, _) = chart(0.0);
    b.play(&nominal);
    assert_eq!(b.scopes.luma_waveform.chart_targets(W), lines);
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

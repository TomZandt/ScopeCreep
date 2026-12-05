//! The Vectorscope - White Balance Panel (#335, ADR 0066), driven at the Feed seam: synthetic frames go in as
//! Resolve's would, the Channel Viewer holds the picker, the Panel plots it (or the chart's six greys with Chart on),
//! and the tests read what the Panel plots and draws. Expected positions come from the BT.709 constants worked by
//! hand (Cb = (B - Y) / 1.8556, Cr = (R - Y) / 1.5748), never from this module's own maths. Needs a GPU.
mod common;
use common::{Rig, TARGET, chart_card, chart_corners, solid};
use scopecreep::chart_overlay::VECTORSCOPE_PROMPT;
use scopecreep::chart_quad::Quad;
use scopecreep::colour_setup::{ColourSetup, KnownColourSetup, Provenance, Science};
use scopecreep::display::{DisplayContext, DisplaySet, Pointer};
use scopecreep::panel_grid::PanelLayout;
use scopecreep::picture_view::PictureView;
use scopecreep::settings::PanelSettings;
use scopecreep::style;
use scopecreep::vectorscope::PlotSquare;
use scopecreep::vectorscope_white_balance::{NAME, SETTINGS, VectorscopeWhiteBalance};
use std::sync::Arc;

const W: u32 = 600;
const H: u32 = 400;
const AREA: [f32; 4] = [20.0, 20.0, 600.0, 400.0];
const CAST: [f32; 3] = [0.6, 0.5, 0.4];
// Cb and Cr of CAST, worked by hand: Y = 0.2126 * 0.6 + 0.7152 * 0.5 + 0.0722 * 0.4 = 0.51404.
const CAST_CB: f32 = -0.061_456;
const CAST_CR: f32 = 0.054_588;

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

struct Bench {
    rig: Rig,
    set: DisplaySet,
    viewers: Vec<Arc<PictureView>>,
    scopes: Vec<Arc<VectorscopeWhiteBalance>>,
    settings: PanelSettings,
    context: DisplayContext,
}

impl Bench {
    /// `viewers` Channel Viewers then `scopes` Vectorscope - White Balance Panels, as one page.
    fn new(name: &str, viewers: usize, scopes: usize) -> Bench {
        let rig = Rig::new(name);
        let mut set = DisplaySet::default();
        let viewers: Vec<_> = (0..viewers)
            .map(|_| {
                let v = Arc::new(PictureView::new(&rig.device, &rig.queue, TARGET, false));
                set.register(v.clone());
                v
            })
            .collect();
        let scopes: Vec<_> = (0..scopes)
            .map(|_| {
                let s = Arc::new(VectorscopeWhiteBalance::new(
                    &rig.device,
                    &rig.queue,
                    TARGET,
                ));
                set.register(s.clone());
                s
            })
            .collect();
        let b = Bench {
            rig,
            set,
            viewers,
            scopes,
            settings: PanelSettings::default(),
            context: rec709_yrgb(),
        };
        b.reconfigure();
        b
    }

    fn reconfigure(&self) {
        self.set.configure(&self.context, &self.settings);
    }

    fn key(&self, scope: usize) -> String {
        self.set.key(self.viewers.len() + scope)
    }

    fn choose(&mut self, scope: usize, key: &str, value: &str) {
        let index = self.viewers.len() + scope;
        self.set.choose(index, &mut self.settings, key, value);
        self.reconfigure();
    }

    fn play(&mut self, width: u32, height: u32, pixels: &[f32]) {
        let set = &self.set;
        self.rig.play(width, height, pixels, |rig| {
            rig.poll(|encoder, frame| set.on_frame(encoder, frame))
        });
        self.settle();
    }

    /// The GPU finishes the copies the readings come from.
    fn settle(&self) {
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn probe(&self) -> scopecreep::chart_quad::ChartProbe {
        self.set.chart_mode().probe(&self.rig.device)
    }

    fn panel(&self) -> PanelLayout {
        PanelLayout::new([10.0, 10.0, W as f32 - 20.0, H as f32 - 20.0], 1.0)
    }

    fn render_scope(&self, scope: usize) -> Vec<u8> {
        let panel = self.panel();
        self.rig.render(W, H, |pass| {
            self.set.draw(
                pass,
                self.viewers.len() + scope,
                panel.content,
                [W as f32, H as f32],
                1.0,
            );
        })
    }

    fn render_viewer(&self, viewer: usize) -> Vec<u8> {
        self.rig.render(W, H, |pass| {
            self.set.draw(pass, viewer, AREA, [W as f32, H as f32], 1.0);
        })
    }

    fn texts(&self, scope: usize) -> Vec<String> {
        self.set
            .scale_texts(self.viewers.len() + scope, self.panel().content, 1.0)
            .into_iter()
            .map(|t| t.text)
            .collect()
    }

    fn pointer(&self, viewer: usize, event: Pointer) -> bool {
        self.set.pointer(viewer, AREA, 1.0, event).used
    }
}

/// A frame whose left half is `left` and right half `right` (symmetric top to bottom, so the order the Feed carries
/// its rows in does not matter).
fn halves(left: [f32; 3], right: [f32; 3]) -> Vec<f32> {
    (0..H)
        .flat_map(|_| {
            (0..W).flat_map(move |x| {
                let c = if x < W / 2 { left } else { right };
                [c[0], c[1], c[2], 1.0]
            })
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-5
}

fn centre(rect: [f32; 4]) -> [f32; 2] {
    [rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0]
}

fn cb_cr(rgb: [f64; 3]) -> [f32; 2] {
    let y = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
    [
        ((rgb[2] - y) / 1.8556) as f32,
        ((rgb[0] - y) / 1.5748) as f32,
    ]
}

#[test]
fn the_panel_is_named_exactly_and_is_one_of_the_registered_displays() {
    let rig = Rig::new("wb-registered");
    let set = DisplaySet::standard(&rig.device, &rig.queue, TARGET, false);
    assert_eq!(NAME, "Vectorscope - White Balance");
    assert!(
        set.names().contains(&"Vectorscope - White Balance"),
        "{:?}",
        set.names()
    );
}

#[test]
fn by_default_it_plots_the_pixels_in_the_pickers_box_on_the_first_channel_viewer() {
    let mut b = Bench::new("wb-default", 2, 1);
    b.play(W, H, &solid(W, H, CAST));
    let clouds = b.scopes[0].clouds();
    assert_eq!(clouds.len(), 1, "one cloud: the box");
    // The medium box is 32 x 32 source pixels.
    assert_eq!(clouds[0].len(), 1024);
    for p in &clouds[0] {
        assert!(near(p[0], CAST_CB) && near(p[1], CAST_CR), "{p:?}");
    }
    assert_eq!(b.scopes[0].viewer(), Some(b.set.id(0)));
    // The box is on the first Channel Viewer, and only there.
    assert!(b.viewers[0].picker_box(AREA, 1.0).is_some());
    assert!(b.viewers[1].picker_box(AREA, 1.0).is_none());
}

#[test]
fn a_neutral_card_is_a_cloud_on_the_cross_at_five_eighteen_fifty_and_seventy_five_percent() {
    for level in [0.05f32, 0.18, 0.5, 0.75] {
        let mut b = Bench::new("wb-neutral", 1, 1);
        b.play(W, H, &solid(W, H, [level; 3]));
        let cloud = &b.scopes[0].clouds()[0];
        assert!(
            cloud.iter().all(|p| p[0].abs() < 1e-6 && p[1].abs() < 1e-6),
            "grey {level}"
        );
        // Drawn: the dot is on the plot's centre, in the cloud colour.
        let image = b.render_scope(0);
        let [cx, cy] = PlotSquare::new(b.panel().content, 1.0).centre();
        let at = (cy as usize * W as usize + cx as usize) * 4;
        let want = style::WB_CLOUD.map(|c| (c * 255.0).round() as u8);
        for k in 0..3 {
            assert!(
                (image[at + k] as i32 - want[k] as i32).abs() <= 1,
                "grey {level} is a dot on the cross: {:?}",
                &image[at..at + 3]
            );
        }
    }
}

#[test]
fn the_cloud_is_drawn_where_the_plots_arithmetic_puts_a_cast() {
    let mut b = Bench::new("wb-cast-drawn", 1, 1);
    b.choose(0, "wb-range", "wide");
    b.play(W, H, &solid(W, H, CAST));
    let image = b.render_scope(0);
    let plot = PlotSquare::new(b.panel().content, 1.0);
    let [cx, cy] = plot.centre();
    let k = plot.radius() / 0.1;
    let (x, y) = (cx + CAST_CB * k, cy - CAST_CR * k);
    let at = (y as usize * W as usize + x as usize) * 4;
    let want = style::WB_CLOUD.map(|c| (c * 255.0).round() as u8);
    for c in 0..3 {
        assert!(
            (image[at + c] as i32 - want[c] as i32).abs() <= 1,
            "the cast's dot is at ({x}, {y}): {:?}",
            &image[at..at + 3]
        );
    }
}

#[test]
fn a_blown_box_plots_nothing_and_a_blown_corner_is_left_out() {
    let mut b = Bench::new("wb-blown", 1, 1);
    b.play(W, H, &solid(W, H, [1.0, 1.0, 1.0]));
    assert!(b.scopes[0].clouds().is_empty(), "a blown box says nothing");
    // The right half is blown: half the box is usable, which is enough, and only those pixels are plotted.
    b.play(W, H, &halves([0.5; 3], [1.0; 3]));
    let clouds = b.scopes[0].clouds();
    assert_eq!(clouds[0].len(), 512);
    assert!(clouds[0].iter().all(|p| p[0].abs() < 1e-6));
}

#[test]
fn dragging_the_box_moves_what_is_plotted_with_no_new_frame() {
    let mut b = Bench::new("wb-drag", 1, 1);
    b.play(W, H, &halves([0.5; 3], CAST));
    // The box starts on the picture's centre: half grey, half cast.
    let both = &b.scopes[0].clouds()[0];
    assert_eq!(both.len(), 1024);
    assert_eq!(both.iter().filter(|p| p[0].abs() < 1e-6).count(), 512);
    // A press on the box takes it; dragging it a long way left (a quarter of the picture) is onto the grey.
    let rect = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    let c = centre(rect);
    let screen_per_pixel = rect[2] / 32.0;
    assert!(b.pointer(0, Pointer::Down(c)), "a press on the box is used");
    assert!(b.pointer(0, Pointer::Move([c[0] - 150.0 * screen_per_pixel, c[1]])));
    b.settle();
    assert!(b.pointer(0, Pointer::Up));
    let grey = &b.scopes[0].clouds()[0];
    assert!(
        grey.iter().all(|p| p[0].abs() < 1e-6 && p[1].abs() < 1e-6),
        "the box is on the grey half now"
    );
    // The box moved on the picture too, left of where it was.
    let moved = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    assert!(centre(moved)[0] < c[0] - 100.0);
    // A drag past the picture's edge keeps the box inside the picture.
    assert!(b.pointer(0, Pointer::Down(centre(moved))));
    assert!(b.pointer(0, Pointer::Move([AREA[0] - 500.0, c[1]])));
    b.settle();
    b.pointer(0, Pointer::Up);
    let edge = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    assert!(
        edge[0] >= AREA[0] - 40.0,
        "the box stays on the picture: {edge:?}"
    );
}

#[test]
fn a_click_on_the_picture_puts_the_box_there() {
    let mut b = Bench::new("wb-click", 1, 1);
    b.play(W, H, &halves([0.5; 3], CAST));
    let rect = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    let c = centre(rect);
    let s = rect[2] / 32.0;
    // A press well to the right of the box, on the cast half, puts the box under it.
    assert!(b.pointer(0, Pointer::Down([c[0] + 120.0 * s, c[1]])));
    b.settle();
    b.pointer(0, Pointer::Up);
    let cloud = &b.scopes[0].clouds()[0];
    assert!(
        cloud
            .iter()
            .all(|p| near(p[0], CAST_CB) && near(p[1], CAST_CR))
    );
}

#[test]
fn a_top_warm_bottom_cool_picture_is_not_flipped() {
    // The Feed carries the bottom row first: the cool rows go first.
    let mut px = Vec::new();
    for y in 0..H {
        let c = if y < H / 2 {
            [0.4, 0.5, 0.6]
        } else {
            [0.6, 0.5, 0.4]
        };
        for _ in 0..W {
            px.extend_from_slice(&[c[0], c[1], c[2], 1.0]);
        }
    }
    let mut b = Bench::new("wb-flip", 1, 1);
    b.play(W, H, &px);
    // The box straddles the middle row: half of its pixels are warm (red up) and half cool.
    let cloud = &b.scopes[0].clouds()[0];
    let warm = cloud.iter().filter(|p| p[1] > 0.0).count();
    assert_eq!(warm, 512);
    // Put the box on the top of the picture: it plots warm only.
    let rect = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    let c = centre(rect);
    let s = rect[2] / 32.0;
    assert!(b.pointer(0, Pointer::Down([c[0], c[1] - 100.0 * s])));
    b.settle();
    b.pointer(0, Pointer::Up);
    let top = &b.scopes[0].clouds()[0];
    assert!(
        top.iter()
            .all(|p| near(p[0], CAST_CB) && near(p[1], CAST_CR))
    );
}

#[test]
fn the_picker_size_is_a_popover_row() {
    let mut b = Bench::new("wb-size", 1, 1);
    b.play(W, H, &solid(W, H, CAST));
    assert_eq!(b.scopes[0].clouds()[0].len(), 1024);
    b.choose(0, "wb-size", "small");
    b.play(W, H, &solid(W, H, CAST));
    assert_eq!(b.scopes[0].clouds()[0].len(), 256);
    b.choose(0, "wb-size", "large");
    b.play(W, H, &solid(W, H, CAST));
    assert_eq!(b.scopes[0].clouds()[0].len(), 4096);
}

#[test]
fn with_no_panel_plotting_the_picker_the_channel_viewer_has_none() {
    let mut b = Bench::new("wb-none", 1, 0);
    b.play(W, H, &solid(W, H, CAST));
    assert!(b.viewers[0].picker_box(AREA, 1.0).is_none());
    // And no pointer event is used for it.
    assert!(!b.pointer(0, Pointer::Down([300.0, 200.0])));
}

#[test]
fn with_no_channel_viewer_the_panel_says_so() {
    let b = Bench::new("wb-no-viewer", 0, 1);
    assert_eq!(
        b.texts(0).last().unwrap(),
        "Add a Channel Viewer to pick from"
    );
    assert!(b.scopes[0].clouds().is_empty());
}

// ---- Chart ----

const WALL: [f32; 3] = [0.35, 0.3, 0.25];

/// A chart across the middle of an 800 x 600 frame (patches 100 px), the chart drawn on the probe.
fn chart_frame(b: &Bench, cast: [f32; 3]) -> Vec<f32> {
    let corners = chart_corners([400.0, 300.0], 600.0, 0.0, 0.0);
    let (mut px, _) = chart_card(800, 600, corners, WALL, 0.0, false);
    for p in px.chunks_mut(4) {
        for c in 0..3 {
            p[c] = (p[c] * cast[c]).min(0.995);
        }
    }
    b.probe().set_quad(Some(Quad { corners }));
    px
}

fn grey_codes() -> Vec<[f64; 3]> {
    let (_, codes) = chart_card(
        800,
        600,
        chart_corners([400.0, 300.0], 600.0, 0.0, 0.0),
        WALL,
        0.0,
        false,
    );
    codes[18..].to_vec()
}

#[test]
fn with_chart_on_it_plots_one_cloud_per_grey_and_not_the_picker() {
    let mut b = Bench::new("wb-chart", 1, 1);
    b.choose(0, "wb-chart", "on");
    let px = chart_frame(&b, [1.0; 3]);
    b.play(800, 600, &px);
    let clouds = b.scopes[0].clouds();
    assert_eq!(clouds.len(), 6, "one cloud for each grey, 19 to 24");
    for (i, (cloud, code)) in clouds.iter().zip(grey_codes()).enumerate() {
        // The window is the middle half of a 100 px patch: 50 x 50 pixels, all of them the grey.
        assert_eq!(cloud.len(), 2500, "grey {}", 19 + i);
        let want = cb_cr(code);
        assert!(
            cloud
                .iter()
                .all(|p| near(p[0], want[0]) && near(p[1], want[1])),
            "grey {} is its own pixels",
            19 + i
        );
    }
    // The picker is off for this Panel: no box on the Channel Viewer, no event used for it.
    assert!(b.viewers[0].picker_box(AREA, 1.0).is_none());
    // Six fixed boxes, none flagged on a neutral chart.
    assert_eq!(
        b.scopes[0].boxes(),
        (19..=24).map(|n| (n, false)).collect::<Vec<_>>()
    );
}

#[test]
fn a_cast_on_the_chart_moves_the_greys_off_their_targets_and_flags_them() {
    let mut b = Bench::new("wb-chart-cast", 1, 1);
    b.choose(0, "wb-chart", "on");
    let px = chart_frame(&b, [1.08, 1.0, 0.94]);
    b.play(800, 600, &px);
    let clouds = b.scopes[0].clouds();
    assert_eq!(clouds.len(), 6);
    for (cloud, code) in clouds.iter().zip(grey_codes()) {
        let cast = [
            (code[0] * 1.08).min(0.995),
            code[1],
            (code[2] * 0.94).min(0.995),
        ];
        let want = cb_cr(cast);
        assert!(
            cloud
                .iter()
                .all(|p| near(p[0], want[0]) && near(p[1], want[1])),
            "the cloud moved by the cast"
        );
        assert!(want[1] > cb_cr(code)[1] + 0.003, "and it is a real cast");
    }
    assert!(
        b.scopes[0].boxes().iter().all(|(_, flagged)| *flagged),
        "every grey is out of tolerance"
    );
}

#[test]
fn a_chart_moved_with_no_new_frame_is_plotted_again() {
    let mut b = Bench::new("wb-chart-move", 1, 1);
    b.choose(0, "wb-chart", "on");
    let px = chart_frame(&b, [1.0; 3]);
    b.play(800, 600, &px);
    assert_eq!(b.scopes[0].clouds().len(), 6);
    // The chart is removed: its clouds go with it (they belong to the chart that was there).
    b.probe().set_quad(None);
    assert!(b.scopes[0].clouds().is_empty());
}

#[test]
fn without_a_chart_the_panel_says_to_draw_one() {
    let mut b = Bench::new("wb-chart-none", 1, 1);
    b.choose(0, "wb-chart", "on");
    b.play(800, 600, &solid(800, 600, CAST));
    let texts = b.texts(0);
    for line in VECTORSCOPE_PROMPT {
        assert!(texts.contains(&line.to_string()), "{texts:?}");
    }
}

#[test]
fn the_chart_chip_is_this_panels_own_and_asks_for_chart_mode_without_touching_the_others() {
    let mut b = Bench::new("wb-chip-own", 1, 2);
    assert!(!b.set.chart_mode().on());
    b.choose(0, "wb-chart", "on");
    assert!(b.set.chart_mode().on(), "a chart needs Chart mode on");
    // The other Panel and the Channel Viewer's own Chart chip are as they were.
    let other = b.key(1);
    assert_eq!(b.settings.resolve(&other, &SETTINGS)["wb-chart"], "off");
    assert_eq!(
        b.settings
            .resolve("Channel Viewer", &scopecreep::picture_view::SETTINGS)["chart"],
        "off",
        "the Channel Viewer's switch is not set"
    );
    b.choose(0, "wb-chart", "off");
    assert!(!b.set.chart_mode().on());
}

#[test]
fn two_panels_two_viewers_one_on_the_picker_and_one_on_the_patches() {
    let mut b = Bench::new("wb-two", 2, 2);
    // Panel 1 (default): the picker on the first Channel Viewer. Panel 2: the chart, read from Channel Viewer 2.
    b.choose(1, "wb-chart", "on");
    b.choose(1, "wb-source", "Channel Viewer 2");
    let px = chart_frame(&b, [1.0; 3]);
    b.play(800, 600, &px);
    assert_eq!(b.scopes[0].clouds().len(), 1, "the picker's cloud");
    assert_eq!(b.scopes[1].clouds().len(), 6, "the greys");
    assert_eq!(b.scopes[0].viewer(), Some(b.set.id(0)));
    assert_eq!(b.scopes[1].viewer(), Some(b.set.id(1)));
    // The picker is on the first Channel Viewer, the chart on the second.
    assert!(b.viewers[0].picker_box(AREA, 1.0).is_some());
    assert!(b.viewers[1].picker_box(AREA, 1.0).is_none());
    assert!(b.viewers[0].chart_drawn(AREA, 1.0).is_none());
    assert!(b.viewers[1].chart_drawn(AREA, 1.0).is_some());
}

#[test]
fn a_channel_viewer_can_have_the_picker_and_the_chart_at_the_same_time() {
    let mut b = Bench::new("wb-both", 1, 2);
    b.choose(1, "wb-chart", "on");
    let px = chart_frame(&b, [1.0; 3]);
    b.play(800, 600, &px);
    assert!(b.viewers[0].picker_box(AREA, 1.0).is_some(), "the box");
    assert!(
        b.viewers[0].chart_drawn(AREA, 1.0).is_some(),
        "and the chart"
    );
    assert_eq!(b.scopes[0].clouds().len(), 1);
    assert_eq!(b.scopes[1].clouds().len(), 6);
    // A press on the box takes the box; a press elsewhere on the picture draws a new chart (the chart carries here).
    let rect = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    assert!(b.pointer(0, Pointer::Down(centre(rect))));
    b.pointer(0, Pointer::Up);
    let before = b.probe().quad();
    assert!(b.pointer(0, Pointer::Down([AREA[0] + 40.0, AREA[1] + 40.0])));
    assert!(b.pointer(0, Pointer::Move([AREA[0] + 200.0, AREA[1] + 150.0])));
    b.pointer(0, Pointer::Up);
    assert_ne!(b.probe().quad(), before, "a new chart was drawn");
}

#[test]
fn the_default_source_is_the_first_channel_viewer_on_the_page_and_a_choice_names_another() {
    let mut b = Bench::new("wb-source", 2, 1);
    b.play(W, H, &solid(W, H, CAST));
    assert_eq!(b.scopes[0].viewer(), Some(b.set.id(0)));
    // The first Channel Viewer is not on this page (a hidden Panel): the first one that is.
    b.set.set_shown(&[false, true, true]);
    b.reconfigure();
    assert_eq!(b.scopes[0].viewer(), Some(b.set.id(1)));
    b.set.set_shown(&[true, true, true]);
    b.choose(0, "wb-source", "Channel Viewer 2");
    assert_eq!(b.scopes[0].viewer(), Some(b.set.id(1)));
    // A viewer that is not there falls back to the first.
    b.choose(0, "wb-source", "Channel Viewer 7");
    assert_eq!(b.scopes[0].viewer(), Some(b.set.id(0)));
}

#[test]
fn the_popover_offers_the_channel_viewers_that_are_there_and_the_size_only_for_the_picker() {
    let mut b = Bench::new("wb-popover", 2, 1);
    let index = 2;
    let source = |b: &Bench| {
        b.set
            .popover_defs(index)
            .iter()
            .find(|d| d.key == "wb-source")
            .map(|d| d.choices.iter().map(|c| c.value).collect::<Vec<_>>())
            .unwrap()
    };
    assert_eq!(source(&b), ["first", "Channel Viewer", "Channel Viewer 2"]);
    let keys = |b: &Bench| {
        b.set
            .popover_defs(index)
            .iter()
            .map(|d| d.key)
            .collect::<Vec<_>>()
    };
    assert!(keys(&b).contains(&"wb-size"));
    b.choose(0, "wb-chart", "on");
    assert!(
        !keys(&b).contains(&"wb-size"),
        "the picker is off with Chart on"
    );
    // The Chart chip is on the title bar, not in the popover.
    assert!(!keys(&b).contains(&"wb-chart"));
    let bar = b.set.toolbar(index, &b.settings);
    assert_eq!(
        bar.chips
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>(),
        ["Chart"]
    );
}

#[test]
fn the_panels_choices_are_kept_per_panel_and_come_back() {
    let mut b = Bench::new("wb-persist", 1, 2);
    b.choose(0, "wb-chart", "on");
    b.choose(0, "wb-range", "wide");
    b.choose(0, "wb-size", "large");
    b.choose(1, "wb-range", "full");
    let text = b.settings.to_text();
    let back = PanelSettings::from_text(&text);
    assert_eq!(back, b.settings);
    let first = b.key(0);
    let second = b.key(1);
    let one = back.resolve(&first, &SETTINGS);
    assert_eq!(
        [
            one["wb-chart"].as_str(),
            one["wb-range"].as_str(),
            one["wb-size"].as_str()
        ],
        ["on", "wide", "large"]
    );
    let two = back.resolve(&second, &SETTINGS);
    assert_eq!(
        [
            two["wb-chart"].as_str(),
            two["wb-range"].as_str(),
            two["wb-source"].as_str()
        ],
        ["off", "full", "first"]
    );
}

#[test]
fn the_picker_box_is_drawn_on_the_picture_and_only_while_a_panel_plots_it() {
    let mut b = Bench::new("wb-box-drawn", 1, 1);
    b.play(W, H, &solid(W, H, [0.3, 0.3, 0.3]));
    let image = b.render_viewer(0);
    let rect = b.viewers[0].picker_box(AREA, 1.0).unwrap();
    // The box's top edge is the light outline round it.
    let (x, y) = ((rect[0] + rect[2] / 2.0) as usize, (rect[1] - 1.0) as usize);
    let at = (y * W as usize + x) * 4;
    let light = style::STATE_ON.map(|c| (c * 255.0).round() as u8);
    for c in 0..3 {
        assert!(
            (image[at + c] as i32 - light[c] as i32).abs() <= 1,
            "{:?}",
            &image[at..at + 3]
        );
    }
    // Off a page where no Panel reads it, nothing is drawn.
    b.set.set_shown(&[true, false]);
    b.reconfigure();
    assert!(b.viewers[0].picker_box(AREA, 1.0).is_none());
}

// ---- Pages (#334) ----

#[test]
fn the_chart_chip_follows_its_own_pages_chart_mode_and_leaves_the_other_pages_alone() {
    use scopecreep::display::PageScope;
    // Page 1 holds Channel Viewer (0) and the Panel (2); page 2 holds Channel Viewer 2 (1).
    let mut b = Bench::new("wb-pages", 2, 1);
    let bind = |b: &Bench, current: u64| {
        let list = [
            PageScope {
                id: 1,
                panels: vec![0, 2],
                link: true,
            },
            PageScope {
                id: 2,
                panels: vec![1],
                link: true,
            },
        ];
        b.set.bind_pages(&list, current);
    };
    bind(&b, 1);
    b.choose(0, "wb-chart", "on");
    assert!(b.set.chart_mode().on(), "page 1 asked for the chart");
    bind(&b, 2);
    assert!(
        !b.set.chart_mode().on(),
        "page 2 has its own Chart mode, still off"
    );
    bind(&b, 1);
    assert!(b.set.chart_mode().on(), "page 1 kept its chart");
    b.choose(0, "wb-chart", "off");
    assert!(
        !b.set.chart_mode().on(),
        "the chip turns the page's chart off again"
    );
}

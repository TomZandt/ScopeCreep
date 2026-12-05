//! The chart overlay on the Channel Viewer (#328, spec #322), driven at the Feed seam: a stand-in Resolve plays cards
//! through the Feed, the app's Feed loop converts and shows them, a pointer draws and edits the chart exactly as the
//! window hands it events, and the tests read back what the Panel drew (the pixels) and what the chart probe holds.
//! Expected positions come from the Panel's own geometry (the fitted picture and the zoom), and "under the pointer"
//! is proved with a card whose every pixel's colour says where it is, never from the overlay's own mapping.
//! Needs a GPU.
mod common;
use common::{Rig, TARGET, solid};
use scopecreep::chart_mode::ChartMode;
use scopecreep::chart_quad::{ChartProbe, PATCHES, Quad, window_rect};
use scopecreep::display::{DisplaySet, Pointer, PointerResult};
use scopecreep::feed_loop::FeedLoop;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::picture_view::PictureView;
use scopecreep::settings::PanelSettings;
use std::sync::{Arc, Mutex};

const W: u32 = 800;
const H: u32 = 600;
/// Panel 0's content; panel 1 (when there is one) is to its right.
const AREA: [f32; 4] = [20.0, 20.0, 600.0, 400.0];
const SECOND: [f32; 4] = [20.0, 440.0, 600.0, 150.0];
/// A 720 x 480 card fits AREA at 600 / 720 of a source pixel: the picture fills the Panel exactly.
const PW: u32 = 720;
const PH: u32 = 480;

struct Bench {
    rig: Rig,
    feed: FeedLoop,
    set: DisplaySet,
    views: Vec<Arc<PictureView>>,
    settings: Arc<Mutex<PanelSettings>>,
}

impl Bench {
    fn new(name: &str) -> Bench {
        Bench::with_viewers(name, 1)
    }

    fn with_viewers(name: &str, viewers: usize) -> Bench {
        let mut rig = Rig::new(name);
        let mut set = DisplaySet::default();
        let views: Vec<Arc<PictureView>> = (0..viewers)
            .map(|_| {
                let view = Arc::new(PictureView::new(&rig.device, &rig.queue, TARGET, false));
                set.register(view.clone());
                view
            })
            .collect();
        let settings = Arc::new(Mutex::new(PanelSettings::default()));
        let mut feed = FeedLoop::new(
            set.clone(),
            settings.clone(),
            OutputConversion::new(&rig.device, &rig.queue),
        );
        rig.step(&mut feed);
        // These tests lay the overlay out for windows of the middle 60 % of a patch (the default was 60 % until #331,
        // now 50 %): the same chart then leaves the same room for the swatch and the number.
        set.chart_mode().probe(&rig.device).set_window_share(0.6);
        Bench {
            rig,
            feed,
            set,
            views,
            settings,
        }
    }

    /// The Chart chip, as the window sets it: on or off on every Panel, and the Panels configured with it.
    fn chart(&self, on: bool) {
        let mut settings = self.settings.lock().unwrap();
        self.set
            .choose(0, &mut settings, "chart", if on { "on" } else { "off" });
        self.set
            .configure(&scopecreep::display::DisplayContext::default(), &settings);
    }

    fn mode(&self) -> ChartMode {
        self.set.chart_mode().clone()
    }

    fn probe(&self) -> ChartProbe {
        self.mode().probe(&self.rig.device)
    }

    fn play(&mut self, width: u32, height: u32, pixels: &[f32]) {
        let feed = &mut self.feed;
        self.rig.play(width, height, pixels, |rig| {
            rig.step(feed);
        });
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn area(&self, panel: usize) -> [f32; 4] {
        [AREA, SECOND][panel]
    }

    fn pointer(&self, panel: usize, event: Pointer) -> PointerResult {
        self.set.pointer(panel, self.area(panel), 1.0, event)
    }

    fn drag(&self, from: [f32; 2], to: [f32; 2]) {
        self.pointer(0, Pointer::Down(from));
        self.pointer(0, Pointer::Move(midway(from, to)));
        self.pointer(0, Pointer::Move(to));
        self.pointer(0, Pointer::Up);
        // The chart's readings arrive when the GPU has finished the copy.
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn drawn(&self, panel: usize) -> Option<scopecreep::chart_overlay::ChartDrawn> {
        self.views[panel].chart_drawn(self.area(panel), 1.0)
    }

    fn render(&self) -> Vec<u8> {
        self.rig.render(W, H, |pass| {
            for panel in 0..self.views.len() {
                self.set
                    .draw(pass, panel, self.area(panel), [W as f32, H as f32], 1.0);
            }
        })
    }
}

fn midway(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}

fn px(image: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = (y as usize * W as usize + x as usize) * 4;
    [image[i], image[i + 1], image[i + 2]]
}

/// A screen point of AREA as a source point of the 720 x 480 card fitted in it.
fn source(screen: [f32; 2]) -> [f64; 2] {
    [
        (screen[0] - AREA[0]) as f64 / AREA[2] as f64 * PW as f64,
        (screen[1] - AREA[1]) as f64 / AREA[3] as f64 * PH as f64,
    ]
}

fn near(a: [f64; 2], b: [f64; 2], tolerance: f64) -> bool {
    (a[0] - b[0]).abs() <= tolerance && (a[1] - b[1]).abs() <= tolerance
}

fn grey() -> Vec<f32> {
    solid(PW, PH, [0.4, 0.4, 0.4])
}

/// A chart drawn from screen (120, 120) to (520, 320): a 480 x 240 source pixel box.
const FROM: [f32; 2] = [120.0, 120.0];
const TO: [f32; 2] = [520.0, 320.0];

#[test]
fn with_chart_mode_off_nothing_is_drawn_and_no_pointer_or_drag_event_is_used() {
    let mut b = Bench::new("chart-off");
    b.play(PW, PH, &grey());
    let plain = b.render();
    // Even a chart that is placed (as it is while the mode is switched off again) draws nothing.
    b.probe()
        .set_quad(Some(Quad::from_diagonal([100.0, 100.0], [400.0, 300.0])));
    assert_eq!(b.render(), plain, "nothing is drawn with the mode off");
    assert!(b.drawn(0).is_none());
    for event in [
        Pointer::Down(FROM),
        Pointer::Move(midway(FROM, TO)),
        Pointer::Move(TO),
        Pointer::Up,
    ] {
        assert_eq!(b.pointer(0, event), PointerResult::default());
    }
    // The wheel is the picture's zoom, as ever, and the chart takes nothing of it.
    let wheel = Pointer::Wheel {
        at: FROM,
        lines: 1.0,
    };
    assert!(b.pointer(0, wheel).used);
    b.pointer(
        0,
        Pointer::Wheel {
            at: FROM,
            lines: -1.0,
        },
    );
    assert_eq!(
        b.probe().quad(),
        Some(Quad::from_diagonal([100.0, 100.0], [400.0, 300.0])),
        "the placed chart is not moved by pointer events with the mode off"
    );
    b.chart(true);
    assert_ne!(b.render(), plain, "the overlay shows once the mode is on");
}

#[test]
fn a_diagonal_drag_either_way_draws_the_chart_and_the_picture_keeps_its_colours() {
    let mut b = Bench::new("chart-diagonal");
    b.play(PW, PH, &grey());
    b.chart(true);
    let want = Quad::from_diagonal(source(FROM), source(TO));
    let corners = [
        (FROM, TO),
        (TO, FROM),
        ([FROM[0], TO[1]], [TO[0], FROM[1]]),
        ([TO[0], FROM[1]], [FROM[0], TO[1]]),
    ];
    for (from, to) in corners {
        b.probe().set_quad(None);
        b.drag(from, to);
        let got = b.probe().quad().expect("a drag draws the chart");
        for (g, w) in got.corners.iter().zip(want.corners) {
            assert!(near(*g, w, 0.01), "{from:?} to {to:?}: {got:?} vs {want:?}");
        }
    }
    // Between the chart's lines the picture is as plain as with the mode off.
    let with_chart = b.render();
    b.chart(false);
    let plain = b.render();
    b.chart(true);
    for (x, y) in [(40, 40), (580, 400), (300, 40), (40, 300)] {
        assert_eq!(px(&with_chart, x, y), px(&plain, x, y), "{x},{y}");
    }
    // A press and release with no drag draws nothing and keeps the chart.
    b.pointer(0, Pointer::Down([300.0, 200.0]));
    b.pointer(0, Pointer::Up);
    assert!(near(
        b.probe().quad().unwrap().corners[0],
        want.corners[0],
        0.01
    ));
}

#[test]
fn the_24_boxes_sit_inset_in_the_patches_and_the_picture_keeps_its_colours() {
    let mut b = Bench::new("chart-boxes");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(FROM, TO);
    let drawn = b.drawn(0).expect("the chart is drawn");
    assert_eq!(drawn.boxes.len(), PATCHES);
    // The chart on screen: x from 120 to 520, y from 120 to 320; each patch is 400/6 by 200/4.
    for (i, boxed) in drawn.boxes.iter().enumerate() {
        let (c, r) = ((i % 6) as f32, (i / 6) as f32);
        let patch = [
            FROM[0] + c * 400.0 / 6.0,
            FROM[1] + r * 50.0,
            FROM[0] + (c + 1.0) * 400.0 / 6.0,
            FROM[1] + (r + 1.0) * 50.0,
        ];
        let [l, t, rt, bt] = window_rect(i, b.probe().window_share());
        let want = [
            FROM[0] + l as f32 * 400.0,
            FROM[1] + t as f32 * 200.0,
            FROM[0] + rt as f32 * 400.0,
            FROM[1] + bt as f32 * 200.0,
        ];
        assert!(
            boxed[0][0] > patch[0]
                && boxed[0][1] > patch[1]
                && boxed[2][0] < patch[2]
                && boxed[2][1] < patch[3],
            "box {i} {boxed:?} is inside patch {patch:?}"
        );
        assert!((boxed[0][0] - want[0]).abs() < 0.01 && (boxed[2][1] - want[3]).abs() < 0.01);
    }
}

#[test]
fn there_are_four_corner_handles_and_each_can_be_dragged_to_skew_the_chart() {
    let mut b = Bench::new("chart-handles");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(FROM, TO);
    assert_eq!(b.drawn(0).unwrap().handles.len(), 4);
    for corner in 0..4 {
        let before = b.probe().quad().unwrap();
        let at = b.drawn(0).unwrap().handles[corner];
        let by = [-14.0f32, -9.0];
        b.pointer(0, Pointer::Down(at));
        b.pointer(0, Pointer::Move([at[0] + by[0], at[1] + by[1]]));
        b.pointer(0, Pointer::Up);
        let after = b.probe().quad().unwrap();
        for other in (0..4).filter(|c| *c != corner) {
            assert_eq!(after.corners[other], before.corners[other]);
        }
        let want = [
            before.corners[corner][0] + by[0] as f64 * 1.2,
            before.corners[corner][1] + by[1] as f64 * 1.2,
        ];
        assert!(near(after.corners[corner], want, 0.01), "corner {corner}");
    }
}

#[test]
fn an_edge_has_no_handle_a_press_on_it_draws_a_new_chart() {
    let mut b = Bench::new("chart-no-midpoint");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(FROM, TO);
    // The middle of the top edge, where a midpoint handle would be.
    let top = [(FROM[0] + TO[0]) / 2.0, FROM[1]];
    b.pointer(0, Pointer::Down(top));
    b.pointer(0, Pointer::Move([top[0] + 60.0, top[1] + 60.0]));
    b.pointer(0, Pointer::Up);
    let q = b.probe().quad().unwrap();
    assert!(
        near(q.corners[0], source(top), 0.01),
        "a new chart starts at the press: {q:?}"
    );
    // And only four handle squares are drawn: the point on the edge is not a handle.
    let image = b.render();
    let at = b.drawn(0).unwrap();
    let mid = [
        (at.handles[0][0] + at.handles[1][0]) / 2.0,
        (at.handles[0][1] + at.handles[1][1]) / 2.0,
    ];
    let corner = at.handles[0];
    // A corner's square is light all through its 10 px; the same square on the edge's middle is only the thin line.
    let lit = |p: [f32; 2]| px(&image, p[0] as u32 + 3, p[1] as u32 + 3)[0] > 200;
    assert!(lit([corner[0] - 1.0, corner[1] - 1.0]));
    assert!(!lit([mid[0], mid[1] + 2.0]));
}

#[test]
fn a_drag_stays_inside_the_picture() {
    let mut b = Bench::new("chart-inside");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag([60.0, 60.0], [700.0, 500.0]);
    let q = b.probe().quad().unwrap();
    assert!(near(q.corners[2], [PW as f64, PH as f64], 1e-9), "{q:?}");
    // A handle dragged far outside stops at the picture's edge.
    let at = b.drawn(0).unwrap().handles[0];
    b.pointer(0, Pointer::Down(at));
    b.pointer(0, Pointer::Move([-500.0, -500.0]));
    b.pointer(0, Pointer::Up);
    assert!(near(b.probe().quad().unwrap().corners[0], [0.0, 0.0], 1e-9));
}

#[test]
fn a_press_that_is_not_on_the_picture_draws_nothing() {
    let mut b = Bench::new("chart-outside");
    b.play(PW, PH, &grey());
    b.chart(true);
    // Below the Panel's picture.
    assert_eq!(
        b.pointer(0, Pointer::Down([300.0, 500.0])),
        PointerResult::default()
    );
    b.pointer(0, Pointer::Move([400.0, 550.0]));
    b.pointer(0, Pointer::Up);
    assert!(b.probe().quad().is_none());
}

#[test]
fn it_follows_zoom_and_pan_and_handles_sit_on_the_pixels_under_the_pointer() {
    // A card whose every pixel's red is its column and green its row, so a pixel says where it is. The Feed carries
    // the bottom row first.
    let (cw, ch) = (240u32, 160u32);
    let card: Vec<f32> = (0..ch)
        .flat_map(|j| {
            let row = ch - 1 - j;
            (0..cw).flat_map(move |x| [x as f32 / 255.0, row as f32 / 255.0, 0.0, 1.0])
        })
        .collect();
    let mut b = Bench::new("chart-zoom");
    b.play(cw, ch, &card);
    b.chart(true);
    b.set.set_zoom(0, AREA, 1.0, 400.0);
    // At 400 % the Panel shows 150 x 100 source pixels around the middle.
    b.drag([200.0, 120.0], [420.0, 300.0]);
    let at = |b: &Bench| b.drawn(0).unwrap();
    let first = at(&b);
    for (h, handle) in first.handles.iter().enumerate() {
        assert!(
            handle[0] >= AREA[0]
                && handle[0] <= AREA[0] + AREA[2]
                && handle[1] >= AREA[1]
                && handle[1] <= AREA[1] + AREA[3],
            "handle {h} {handle:?} is on the visible picture"
        );
    }
    // Drag a corner to a pointer position at the middle of a screen pixel.
    let start = first.handles[0];
    let target = [
        (start[0] + 41.0).floor() + 0.5,
        (start[1] + 29.0).floor() + 0.5,
    ];
    b.pointer(0, Pointer::Down(start));
    b.pointer(0, Pointer::Move(target));
    b.pointer(0, Pointer::Up);
    let moved = at(&b);
    assert!(
        near(
            [moved.handles[0][0] as f64, moved.handles[0][1] as f64],
            [target[0] as f64, target[1] as f64],
            0.01
        ),
        "the handle is on the pointer: {:?} vs {target:?}",
        moved.handles[0]
    );
    // The pixel of the picture under the pointer, read from the plain render, is the pixel the corner is at.
    b.chart(false);
    let plain = b.render();
    b.chart(true);
    let under = px(&plain, target[0] as u32, target[1] as u32);
    let corner = b.probe().quad().unwrap().corners[0];
    assert_eq!(
        [under[0] as i32, under[1] as i32],
        [corner[0].floor() as i32, corner[1].floor() as i32],
        "the corner {corner:?} is on the pixel under the pointer"
    );
    // The wheel zooms and the middle button pans; the chart goes with the picture, drawn through the same view.
    let before = at(&b).handles;
    b.pointer(0, Pointer::MiddleDown([300.0, 200.0]));
    b.pointer(0, Pointer::Move([260.0, 180.0]));
    b.pointer(0, Pointer::MiddleUp);
    let after = at(&b).handles;
    for (a, bf) in after.iter().zip(before) {
        assert!(
            ((a[0] - bf[0]) + 40.0).abs() < 1.0 && ((a[1] - bf[1]) + 20.0).abs() < 1.0,
            "handles moved with the pan: {a:?} vs {bf:?}"
        );
    }
    // Zoomed out to Fit the whole chart is on the picture again, at the same source pixels.
    let corner_source = b.probe().quad().unwrap().corners[0];
    b.set.set_zoom(0, AREA, 1.0, 1.0);
    let fit = at(&b);
    let k = 2.5f64; // 600 / 240
    let want = [
        AREA[0] as f64 + corner_source[0] * k,
        AREA[1] as f64 + corner_source[1] * k,
    ];
    assert!(
        near(
            [fit.handles[0][0] as f64, fit.handles[0][1] as f64],
            want,
            0.01
        ),
        "{:?} vs {want:?}",
        fit.handles[0]
    );
}

#[test]
fn nothing_is_drawn_outside_the_zoomed_panel() {
    let mut b = Bench::new("chart-clip");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag([40.0, 40.0], [600.0, 400.0]);
    b.set.set_zoom(0, AREA, 1.0, 400.0);
    let image = b.render();
    // Left of and above the Panel stays the window's clear colour.
    for (x, y) in [(5, 5), (15, 200), (200, 10), (700, 300), (300, 430)] {
        assert_eq!(px(&image, x, y), [0, 0, 0], "{x},{y}");
    }
}

#[test]
fn only_the_chosen_channel_viewer_carries_the_chart() {
    let mut b = Bench::with_viewers("chart-chosen", 2);
    b.play(PW, PH, &grey());
    b.chart(true);
    let plain_second = {
        b.chart(false);
        let image = b.render();
        b.chart(true);
        image
    };
    // By default the first.
    assert_eq!(b.mode().carrier(), Some(b.set.id(0)));
    b.drag(FROM, TO);
    assert!(b.probe().quad().is_some());
    assert!(b.drawn(0).is_some() && b.drawn(1).is_none());
    // The other viewer is plain: its pixels are those of the mode off, and its pointer is not used for the chart.
    let image = b.render();
    for y in 440..590 {
        for x in 20..620 {
            assert_eq!(px(&image, x, y), px(&plain_second, x, y), "{x},{y}");
        }
    }
    assert_eq!(
        b.pointer(1, Pointer::Down([300.0, 500.0])),
        PointerResult::default()
    );
    // Choose the second: it carries, the first is plain.
    b.set.choose_chart_viewer(1);
    assert_eq!(b.mode().carrier(), Some(b.set.id(1)));
    assert!(b.drawn(0).is_none());
    let before = b.probe().quad();
    assert_eq!(b.pointer(0, Pointer::Down(FROM)), PointerResult::default());
    assert_eq!(b.probe().quad(), before);
    b.pointer(1, Pointer::Down([100.0, 460.0]));
    b.pointer(1, Pointer::Move([300.0, 540.0]));
    b.pointer(1, Pointer::Up);
    assert!(b.drawn(1).is_some() && b.drawn(0).is_none());
}

#[test]
fn the_chart_is_kept_for_the_same_clip_and_cleared_for_a_new_one() {
    let mut b = Bench::new("chart-clip-change");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(FROM, TO);
    let placed = b.probe().quad().unwrap();
    // The same clip goes on playing, and the chart is still there.
    b.play(PW, PH, &grey());
    assert_eq!(b.probe().quad(), Some(placed));
    // A picture of another size is another clip or timeline: the chart is cleared.
    b.play(PW / 2, PH / 2, &solid(PW / 2, PH / 2, [0.4; 3]));
    assert!(b.probe().quad().is_none());
    assert!(b.drawn(0).is_none());
}

#[test]
fn the_probe_reads_the_24_windows_of_the_drawn_chart_through_the_feed_loop() {
    let mut b = Bench::new("chart-reads");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(FROM, TO);
    b.play(PW, PH, &grey());
    let read = b
        .probe()
        .readings()
        .expect("the Feed loop recorded the chart");
    assert!(read.iter().all(|p| p.is_some()), "all 24 windows read");
    for p in read.iter().flatten() {
        assert!(p.rgb.iter().all(|c| (c - 0.4).abs() < 0.01), "{:?}", p.rgb);
    }
}

#[test]
fn the_chart_is_never_saved_and_remembers_nothing() {
    let mut b = Bench::new("chart-unsaved");
    b.play(PW, PH, &grey());
    b.chart(true);
    let version = b.settings.lock().unwrap().version();
    let state = b.settings.lock().unwrap().state_version();
    b.pointer(0, Pointer::Down(FROM));
    b.pointer(0, Pointer::Move(midway(FROM, TO)));
    let up = b.pointer(0, Pointer::Move(TO));
    assert!(up.used && up.remember.is_empty());
    let end = b.pointer(0, Pointer::Up);
    assert!(end.remember.is_empty());
    assert_eq!(b.settings.lock().unwrap().version(), version);
    assert_eq!(b.settings.lock().unwrap().state_version(), state);
}

#[test]
fn the_chosen_viewer_is_the_first_unless_chosen_and_follows_what_is_shown() {
    let mut b = Bench::with_viewers("chart-state", 3);
    let mode = b.mode();
    assert!(!mode.on());
    assert_eq!(mode.chosen(), None);
    assert_eq!(mode.carrier(), Some(b.set.id(0)));
    assert!(!mode.carries(b.set.id(0)), "off: nothing carries");
    mode.set_on(true);
    assert!(mode.carries(b.set.id(0)) && !mode.carries(b.set.id(1)));
    b.set.choose_chart_viewer(2);
    assert_eq!(mode.chosen(), Some(b.set.id(2)));
    assert_eq!(mode.carrier(), Some(b.set.id(2)));
    // The chosen one is hidden (another page): the first shown one carries, and the choice returns with it.
    b.set.set_shown(&[true, true, false]);
    assert_eq!(mode.carrier(), Some(b.set.id(0)));
    b.set.set_shown(&[false, true, false]);
    assert_eq!(mode.carrier(), Some(b.set.id(1)));
    b.set.set_shown(&[true, true, true]);
    assert_eq!(mode.carrier(), Some(b.set.id(2)));
    // The chosen one is closed: back to the first.
    let gone = b.set.id(2);
    b.set.remove(2);
    assert_eq!(mode.carrier(), Some(b.set.id(0)));
    assert!(!mode.carries(gone));
    let _ = &mut b;
}

fn texts(b: &Bench, panel: usize) -> Vec<scopecreep::display::ScaleText> {
    b.set.scale_texts(panel, b.area(panel), 1.0)
}

/// Whether the rectangle (left, top, width, height) lies within the window's corners (a window's corners are
/// top left, top right, bottom right, bottom left).
fn inside(rect: [f32; 4], window: &[[f32; 2]; 4]) -> bool {
    rect[0] >= window[0][0] - 0.5
        && rect[1] >= window[0][1] - 0.5
        && rect[0] + rect[2] <= window[2][0] + 0.5
        && rect[1] + rect[3] <= window[2][1] + 0.5
}

fn code(c: [f32; 3]) -> [u8; 3] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A chart drawn over most of the Panel (windows with room for the swatch and the number), one whose windows have
/// room for the number but not the swatch above it, and one too small for either.
const BIG: ([f32; 2], [f32; 2]) = ([40.0, 40.0], [580.0, 400.0]);
const MEDIUM: ([f32; 2], [f32; 2]) = ([60.0, 60.0], [460.0, 240.0]);
const TINY: ([f32; 2], [f32; 2]) = ([120.0, 120.0], [240.0, 180.0]);

#[test]
fn with_chart_mode_on_and_no_chart_the_channel_viewer_asks_for_one_and_stops_once_it_is_drawn() {
    let mut b = Bench::new("chart-prompt");
    b.play(PW, PH, &grey());
    // Off: nothing is said.
    assert!(texts(&b, 0).is_empty());
    let plain = b.render();
    b.chart(true);
    let prompt = texts(&b, 0);
    assert_eq!(prompt.len(), 1);
    assert_eq!(
        prompt[0].text,
        "Drag across the chart, corner to corner, to place it"
    );
    assert!(prompt[0].centred);
    assert!(b.views[0].awaiting_chart());
    // It sits in a dark band across the top of the picture, inside the Panel.
    let band = code(scopecreep::style::SURFACE_WINDOW);
    let image = b.render();
    assert_ne!(image, plain);
    assert_eq!(px(&image, 30, 30), band);
    assert_eq!(
        px(&image, 30, 300),
        px(&plain, 30, 300),
        "the rest of the picture is untouched"
    );
    assert!(prompt[0].top > AREA[1] && prompt[0].top < AREA[1] + 40.0);
    // A drawn chart: the prompt and its band are gone.
    b.drag(BIG.0, BIG.1);
    assert!(!b.views[0].awaiting_chart());
    assert!(texts(&b, 0).iter().all(|t| !t.text.contains("Drag across")));
    assert_ne!(px(&b.render(), 30, 30), band);
    // Off again with the chart kept: nothing. Cleared and on again: the prompt returns.
    b.chart(false);
    assert!(texts(&b, 0).is_empty());
    b.chart(true);
    b.probe().set_quad(None);
    assert_eq!(texts(&b, 0).len(), 1);
}

#[test]
fn the_prompt_is_only_on_the_channel_viewer_that_carries_the_chart() {
    let mut b = Bench::with_viewers("chart-prompt-two", 2);
    b.play(PW, PH, &grey());
    b.chart(true);
    assert_eq!(texts(&b, 0).len(), 1);
    assert!(texts(&b, 1).is_empty());
}

#[test]
fn each_sample_window_holds_the_reference_over_the_measured_colour_and_its_delta_e() {
    let mut b = Bench::new("chart-cells");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(BIG.0, BIG.1);
    let drawn = b.drawn(0).unwrap();
    let cells = b.views[0].chart_cells(AREA, 1.0);
    assert_eq!(
        cells.len(),
        PATCHES,
        "a swatch and a number in every window"
    );
    for cell in &cells {
        let swatch = cell.swatch.expect("room for the swatch");
        let number = cell.number.as_ref().expect("room for the number");
        let window = &drawn.boxes[cell.index];
        assert!(inside(swatch, window), "patch {} swatch", cell.index + 1);
        assert!(
            inside(number.backing, window),
            "patch {} number",
            cell.index + 1
        );
        assert!(
            swatch[1] + swatch[3] <= number.backing[1],
            "the swatch is above the number"
        );
        // The window read the grey card: that is the measured colour, whatever the patch.
        for c in cell.measured.unwrap() {
            assert!((c - 0.4).abs() < 0.01, "{:?}", cell.measured);
        }
    }
    // The pixels: reference above, measured below, in the colours of the cell.
    let image = b.render();
    let at = |r: [f32; 4], fy: f32| {
        px(
            &image,
            (r[0] + r[2] / 2.0) as u32,
            (r[1] + r[3] * fy) as u32,
        )
    };
    for cell in &cells {
        let swatch = cell.swatch.unwrap();
        assert_eq!(
            at(swatch, 0.25),
            code(cell.reference.map(|v| v as f32)),
            "patch {} reference",
            cell.index + 1
        );
        assert_eq!(
            at(swatch, 0.75),
            code(cell.measured.unwrap().map(|v| v as f32)),
            "patch {} measured",
            cell.index + 1
        );
    }
    // The numbers are scale texts inside the windows: colour delta E for the top 18; for each of the six greys
    // the signed stops (larger) and its colour delta E (smaller) beside it.
    let numbers = texts(&b, 0);
    assert_eq!(numbers.len(), PATCHES + 6);
    let mut at = 0;
    for cell in &cells {
        let number = cell.number.as_ref().unwrap();
        assert_eq!(numbers[at].text, number.text);
        assert!(numbers[at].text.parse::<f64>().is_ok(), "{}", number.text);
        assert!(!numbers[at].small);
        at += 1;
        if cell.index >= 18 {
            assert!(number.text.starts_with(['+', '-']), "stops are signed");
            assert_eq!(numbers[at].text, *number.colour.as_ref().unwrap());
            assert!(numbers[at].small);
            at += 1;
        } else {
            assert!(number.colour.is_none() && !number.text.starts_with(['+', '-']));
        }
    }
}

#[test]
fn the_flagged_patches_are_in_the_warning_colour() {
    let mut b = Bench::new("chart-flagged");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(BIG.0, BIG.1);
    let cells = b.views[0].chart_cells(AREA, 1.0);
    let flagged: Vec<usize> = cells
        .iter()
        .filter(|c| c.flagged)
        .map(|c| c.index)
        .collect();
    // A grey card is far from the colours: the worst three of them are flagged. A grey is flagged by its
    // stops beyond 0.3 (or its colour delta E), and this card is a stop or more off every grey.
    assert_eq!(
        flagged.iter().filter(|i| **i < 18).count(),
        3,
        "{flagged:?}"
    );
    for cell in cells.iter().filter(|c| c.index >= 18) {
        let stops: f64 = cell.number.as_ref().unwrap().text.parse().unwrap();
        // A neutral card has no colour error on a neutral patch: a grey is flagged by its stops alone.
        // (The text is rounded to a tenth, so only the clear cases either side of 0.3 are checked.)
        if stops.abs() >= 0.4 {
            assert!(
                cell.flagged,
                "patch {} is {stops} stops off",
                cell.index + 1
            );
        } else if stops.abs() <= 0.2 {
            assert!(
                !cell.flagged,
                "patch {} is {stops} stops off",
                cell.index + 1
            );
        }
    }
    let numbers = texts(&b, 0);
    let mut shown = numbers.iter();
    for cell in &cells {
        let want = if cell.flagged {
            scopecreep::style::STATUS_WARNING_TEXT
        } else {
            scopecreep::style::TEXT_HIGH
        };
        for _ in 0..(if cell.index >= 18 { 2 } else { 1 }) {
            assert_eq!(
                shown.next().unwrap().colour,
                Some(want),
                "patch {}",
                cell.index + 1
            );
        }
        assert_eq!(cell.flag_bar.is_some(), cell.flagged);
    }
    let image = b.render();
    for cell in cells.iter().filter(|c| c.flagged) {
        let bar = cell.flag_bar.unwrap();
        assert_eq!(
            px(
                &image,
                (bar[0] + bar[2] / 2.0) as u32,
                (bar[1] + bar[3] / 2.0) as u32
            ),
            code(scopecreep::style::STATUS_WARNING)
        );
    }
}

#[test]
fn small_windows_drop_the_swatch_then_the_number() {
    let mut b = Bench::new("chart-small");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(MEDIUM.0, MEDIUM.1);
    let cells = b.views[0].chart_cells(AREA, 1.0);
    assert_eq!(cells.len(), PATCHES);
    assert!(
        cells
            .iter()
            .all(|c| c.swatch.is_none() && c.number.is_some()),
        "number only"
    );
    assert_eq!(
        texts(&b, 0).len(),
        PATCHES,
        "the greys keep their stops and drop the smaller number"
    );
    assert!(
        cells
            .iter()
            .all(|c| c.number.as_ref().unwrap().colour.is_none())
    );
    b.probe().set_quad(None);
    b.drag(TINY.0, TINY.1);
    assert!(
        b.views[0].chart_cells(AREA, 1.0).is_empty(),
        "too small for either"
    );
    assert!(texts(&b, 0).is_empty());
    // The boxes themselves are still drawn.
    assert!(b.drawn(0).is_some());
}

#[test]
fn the_reference_in_each_window_is_fixed_while_the_measured_colour_and_delta_e_follow_the_picture()
{
    let mut b = Bench::new("chart-fixed-refs");
    b.play(PW, PH, &grey());
    b.chart(true);
    b.drag(BIG.0, BIG.1);
    let first = b.views[0].chart_cells(AREA, 1.0);
    b.play(PW, PH, &solid(PW, PH, [0.7, 0.5, 0.3]));
    let second = b.views[0].chart_cells(AREA, 1.0);
    assert_eq!(first.len(), second.len());
    for (a, c) in first.iter().zip(&second) {
        assert_eq!(a.reference, c.reference, "patch {}", a.index + 1);
        assert_ne!(a.measured, c.measured);
        assert_ne!(a.number, c.number);
    }
}

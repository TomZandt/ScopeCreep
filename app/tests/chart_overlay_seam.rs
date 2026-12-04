//! The chart overlay on the Channel Viewer (#328, spec #322), driven at the Feed seam: a stand-in Resolve plays cards
//! through the Feed, the app's Feed loop converts and shows them, a pointer draws and edits the chart exactly as the
//! window hands it events, and the tests read back what the Panel drew (the pixels) and what the chart probe holds.
//! Expected positions come from the Panel's own geometry (the fitted picture and the zoom), and "under the pointer"
//! is proved with a card whose every pixel's colour says where it is, never from the overlay's own mapping.
//! Needs a GPU.
mod common;
use common::{Rig, TARGET, solid};
use scopecreep::chart_mode::ChartMode;
use scopecreep::chart_quad::{ChartProbe, DEFAULT_WINDOW, PATCHES, Quad, window_rect};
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
        Bench {
            rig,
            feed,
            set,
            views,
            settings,
        }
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
    b.mode().set_on(true);
    assert_ne!(b.render(), plain, "the overlay shows once the mode is on");
}

#[test]
fn a_diagonal_drag_either_way_draws_the_chart_and_the_picture_keeps_its_colours() {
    let mut b = Bench::new("chart-diagonal");
    b.play(PW, PH, &grey());
    b.mode().set_on(true);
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
    b.mode().set_on(false);
    let plain = b.render();
    b.mode().set_on(true);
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
    b.mode().set_on(true);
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
        let [l, t, rt, bt] = window_rect(i, DEFAULT_WINDOW);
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
fn corner_handles_skew_and_midpoint_handles_move_their_edge() {
    let mut b = Bench::new("chart-handles");
    b.play(PW, PH, &grey());
    b.mode().set_on(true);
    b.drag(FROM, TO);
    let before = b.probe().quad().unwrap();
    let handles = b.drawn(0).unwrap().handles;
    assert_eq!(handles.len(), 8);
    // Corners: the bottom right goes up and left, the others stay.
    let by = [-60.0f32, -30.0];
    b.pointer(0, Pointer::Down(handles[2]));
    b.pointer(
        0,
        Pointer::Move([handles[2][0] + by[0], handles[2][1] + by[1]]),
    );
    b.pointer(0, Pointer::Up);
    let skewed = b.probe().quad().unwrap();
    assert_eq!(skewed.corners[0], before.corners[0]);
    assert_eq!(skewed.corners[1], before.corners[1]);
    assert_eq!(skewed.corners[3], before.corners[3]);
    let want = [
        before.corners[2][0] + by[0] as f64 * 1.2,
        before.corners[2][1] + by[1] as f64 * 1.2,
    ];
    assert!(
        near(skewed.corners[2], want, 0.01),
        "{:?}",
        skewed.corners[2]
    );
    // Midpoints: the top edge's handle moves the whole top edge, the bottom two corners stay.
    let handles = b.drawn(0).unwrap().handles;
    let top = handles[4];
    b.pointer(0, Pointer::Down(top));
    b.pointer(0, Pointer::Move([top[0] + 10.0, top[1] + 20.0]));
    b.pointer(0, Pointer::Up);
    let moved = b.probe().quad().unwrap();
    assert_eq!(moved.corners[2], skewed.corners[2]);
    assert_eq!(moved.corners[3], skewed.corners[3]);
    for corner in [0, 1] {
        let want = [
            skewed.corners[corner][0] + 12.0,
            skewed.corners[corner][1] + 24.0,
        ];
        assert!(near(moved.corners[corner], want, 0.01), "corner {corner}");
    }
}

#[test]
fn each_of_the_eight_handles_can_be_dragged() {
    let mut b = Bench::new("chart-eight");
    b.play(PW, PH, &grey());
    b.mode().set_on(true);
    b.drag(FROM, TO);
    for handle in 0..8 {
        let at = b.drawn(0).unwrap().handles[handle];
        let before = b.probe().quad().unwrap();
        b.pointer(0, Pointer::Down(at));
        b.pointer(0, Pointer::Move([at[0] + 3.0, at[1] + 2.0]));
        b.pointer(0, Pointer::Up);
        assert_ne!(b.probe().quad().unwrap(), before, "handle {handle} moved");
    }
}

#[test]
fn a_drag_stays_inside_the_picture() {
    let mut b = Bench::new("chart-inside");
    b.play(PW, PH, &grey());
    b.mode().set_on(true);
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
    b.mode().set_on(true);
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
    b.mode().set_on(true);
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
    b.mode().set_on(false);
    let plain = b.render();
    b.mode().set_on(true);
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
    b.mode().set_on(true);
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
    b.mode().set_on(true);
    let plain_second = {
        b.mode().set_on(false);
        let image = b.render();
        b.mode().set_on(true);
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
    b.mode().set_on(true);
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
    b.mode().set_on(true);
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
    b.mode().set_on(true);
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

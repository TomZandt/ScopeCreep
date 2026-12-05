//! Chart mode on a small chart, zoomed in (#333, spec #322, ADR 0065), driven at the Feed seam: a hand-held ColorChecker
//! about 15 % of the picture's width, tilted a few degrees with perspective, a thumb on its edge and a warm wall
//! behind it, goes in through the synthetic Feed writer; a pointer draws and edits the chart as the window hands it
//! events; the tests read what the Channel Viewer drew. The user zooms in until the chart fills the viewer (patches
//! about 115 px), so that is the primary case. Expected positions come from the Panel's own geometry (the picture
//! fitted, then the zoom about the middle), never from the overlay's mapping; what the chart reads is proved
//! against the card's own colours. Needs a GPU.
mod common;
use common::{Rig, TARGET, chart_card, chart_corners};
use scopecreep::chart_mode::ChartMode;
use scopecreep::chart_overlay::{self, CellDrawn};
use scopecreep::chart_quad::{ChartProbe, PATCHES, Quad};
use scopecreep::display::{DisplayContext, DisplaySet, Pointer, ScaleText};
use scopecreep::feed_loop::FeedLoop;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::picture_view::PictureView;
use scopecreep::settings::PanelSettings;
use std::sync::{Arc, Mutex};

/// A 1536 x 864 picture in a Channel Viewer 1790 x 1130 device pixels (the user's).
const PW: u32 = 1536;
const PH: u32 = 864;
const AREA: [f32; 4] = [0.0, 0.0, 1790.0, 1130.0];
const WALL: [f32; 3] = [0.62, 0.42, 0.22];
/// The hand-held chart: 15 % of the picture's width (patches about 41 px), turned 4 degrees, a little perspective.
const CHART_WIDTH: f64 = PW as f64 * 0.15;
const MIDDLE: [f64; 2] = [PW as f64 / 2.0, PH as f64 / 2.0];
/// The zoom at which that chart's patches are about 115 px.
const ZOOM: f32 = 300.0;

struct Bench {
    rig: Rig,
    feed: FeedLoop,
    set: DisplaySet,
    views: Vec<Arc<PictureView>>,
    settings: Arc<Mutex<PanelSettings>>,
}

impl Bench {
    fn new(name: &str, viewers: usize) -> Bench {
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
        let b = Bench {
            rig,
            feed,
            set,
            views,
            settings,
        };
        {
            let mut settings = b.settings.lock().unwrap();
            b.set.choose(0, &mut settings, "chart", "on");
            b.set.configure(&DisplayContext::default(), &settings);
        }
        b
    }

    fn mode(&self) -> ChartMode {
        self.set.chart_mode().clone()
    }

    fn probe(&self) -> ChartProbe {
        self.mode().probe(&self.rig.device)
    }

    fn play(&mut self, pixels: &[f32]) {
        let feed = &mut self.feed;
        self.rig.play(PW, PH, pixels, |rig| {
            rig.step(feed);
        });
        self.settle();
    }

    fn settle(&self) {
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn pointer(&self, event: Pointer) {
        self.set.pointer(0, AREA, 1.0, event);
    }

    /// A left drag from `from` to `to` in three moves, as a person's hand makes it.
    fn drag(&self, from: [f32; 2], to: [f32; 2]) {
        self.pointer(Pointer::Down(from));
        self.pointer(Pointer::Move([
            (from[0] + to[0]) / 2.0,
            (from[1] + to[1]) / 2.0,
        ]));
        self.pointer(Pointer::Move(to));
        self.pointer(Pointer::Up);
        self.settle();
    }

    fn zoom(&self, percent: f32) {
        self.set.set_zoom(0, AREA, 1.0, percent);
    }

    fn cells(&self) -> Vec<CellDrawn> {
        self.views[0].chart_cells(AREA, 1.0)
    }
}

/// Where source point `p` is on screen at `percent` (a screen pixel per source pixel, as the chip reads it), the
/// picture centred in the Panel with no pan; at Fit, the picture fills the Panel's width or height, whichever
/// binds first.
fn screen(p: [f64; 2], percent: Option<f32>) -> [f32; 2] {
    let k = match percent {
        Some(percent) => percent as f64 / 100.0,
        None => (AREA[2] as f64 / PW as f64).min(AREA[3] as f64 / PH as f64),
    };
    [
        (AREA[0] as f64 + AREA[2] as f64 / 2.0 + (p[0] - PW as f64 / 2.0) * k) as f32,
        (AREA[1] as f64 + AREA[3] as f64 / 2.0 + (p[1] - PH as f64 / 2.0) * k) as f32,
    ]
}

fn tilted() -> [[f64; 2]; 4] {
    chart_corners(MIDDLE, CHART_WIDTH, 4.0, 0.03)
}

/// The hand-held chart on the warm wall, with the thumb.
fn hand_held() -> Vec<f32> {
    chart_card(PW, PH, tilted(), WALL, 0.0, true).0
}

/// The chart placed the way a person does at `percent`: a diagonal drag across it, then each corner handle dragged
/// onto the chart's true corner (the screen point of each, from the card's own corners).
fn place(b: &Bench, percent: Option<f32>) {
    let truth = tilted();
    let a = screen(MIDDLE, percent);
    let reach = (CHART_WIDTH / 2.0 * 0.8) as f32 * percent.map_or(1.165, |p| p / 100.0);
    b.drag(
        [a[0] - reach, a[1] - reach / 2.0],
        [a[0] + reach, a[1] + reach / 2.0],
    );
    for (i, corner) in truth.iter().enumerate() {
        let from = b.views[0].chart_drawn(AREA, 1.0).unwrap().handles[i];
        b.drag(from, screen(*corner, percent));
    }
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

fn within(a: [f32; 4], panel: [f32; 4]) -> bool {
    a[0] >= panel[0]
        && a[1] >= panel[1]
        && a[0] + a[2] <= panel[0] + panel[2]
        && a[1] + a[3] <= panel[1] + panel[3]
}

#[test]
fn the_overlay_is_locked_to_the_picture_under_zoom_pan_and_link() {
    let mut b = Bench::new("zoomed-lock", 2);
    b.play(&hand_held());
    place(&b, None);
    let truth = tilted();
    // At Fit, at 200 % and at 300 %, every handle is on its source point, worked out from the Panel's geometry.
    for percent in [None, Some(200.0), Some(ZOOM)] {
        // A zoom below Fit is Fit.
        b.zoom(percent.unwrap_or(1.0));
        let handles = b.views[0].chart_drawn(AREA, 1.0).unwrap().handles;
        for (h, corner) in handles.iter().zip(truth) {
            let want = screen(corner, percent);
            assert!(
                (h[0] - want[0]).abs() < 1.5 && (h[1] - want[1]).abs() < 1.5,
                "{percent:?}: handle {h:?} is not on its source point {want:?}"
            );
        }
    }
    // The wheel zoom of the OTHER Channel Viewer, to 400 % (Link is on by default) moves this one's chart with the picture.
    b.set.set_zoom(0, AREA, 1.0, 1.0);
    b.set.set_zoom(1, AREA, 1.0, 400.0);
    let handles = b.views[0].chart_drawn(AREA, 1.0).unwrap().handles;
    for (h, corner) in handles.iter().zip(truth) {
        let want = screen(corner, Some(400.0));
        assert!(
            (h[0] - want[0]).abs() < 1.5 && (h[1] - want[1]).abs() < 1.5,
            "Link: handle {h:?} is not on its source point {want:?}"
        );
    }
    // A middle-button pan moves the chart by exactly the pan, and the cells go with it.
    let before = b.views[0].chart_drawn(AREA, 1.0).unwrap().handles;
    let cells_before = b.cells();
    b.pointer(Pointer::MiddleDown([900.0, 600.0]));
    b.pointer(Pointer::Move([840.0, 570.0]));
    b.pointer(Pointer::MiddleUp);
    let after = b.views[0].chart_drawn(AREA, 1.0).unwrap().handles;
    for (a, was) in after.iter().zip(before) {
        assert!(
            ((a[0] - was[0]) + 60.0).abs() < 1.0 && ((a[1] - was[1]) + 30.0).abs() < 1.0,
            "pan: {a:?} vs {was:?}"
        );
    }
    let cells_after = b.cells();
    assert_eq!(cells_after.len(), cells_before.len());
    for (a, was) in cells_after.iter().zip(&cells_before) {
        let (a, was) = (a.swatch.unwrap(), was.swatch.unwrap());
        assert!(((a[0] - was[0]) + 60.0).abs() < 1.5 && ((a[1] - was[1]) + 30.0).abs() < 1.5);
    }
}

#[test]
fn zoomed_in_every_patch_reads_its_numbers_complete_with_units_and_nothing_overlaps_or_clips() {
    let mut b = Bench::new("zoomed-labels", 1);
    b.play(&hand_held());
    b.zoom(ZOOM);
    place(&b, Some(ZOOM));
    let cells = b.cells();
    assert_eq!(cells.len(), PATCHES, "every patch is on the Panel");
    // Patches are about 115 px on screen: the user's zoomed case.
    let shown = b.views[0].chart_drawn(AREA, 1.0).unwrap();
    let side = shown.handles[1][0] - shown.handles[0][0];
    assert!(
        (side / 6.0 - 115.0).abs() < 12.0,
        "a patch is {} px across",
        side / 6.0
    );
    for cell in &cells {
        let n = cell
            .number
            .as_ref()
            .unwrap_or_else(|| panic!("patch {} has a number", cell.index + 1));
        assert!(
            cell.swatch.is_some(),
            "patch {} has its swatch",
            cell.index + 1
        );
        if cell.index >= 18 {
            // A grey: the stops with the word, and under it the colour delta E with its unit.
            assert!(n.text.ends_with(" stops"), "{n:?}");
            assert!(
                n.colour.as_ref().is_some_and(|c| c.ends_with(" ΔE")),
                "patch {}: both numbers with their units: {n:?}",
                cell.index + 1
            );
        } else {
            assert!(n.text.ends_with(" ΔE"), "{n:?}");
        }
    }
    // The labels and swatches never overlap, and none leaves the Panel.
    let mut boxes: Vec<(usize, [f32; 4])> = Vec::new();
    for cell in &cells {
        boxes.push((cell.index, cell.number.as_ref().unwrap().backing));
        boxes.push((cell.index, cell.swatch.unwrap()));
    }
    for (i, (pi, a)) in boxes.iter().enumerate() {
        assert!(within(*a, AREA), "{a:?} leaves the Panel");
        for (pj, c) in &boxes[i + 1..] {
            // A patch's own label sits under its own swatch, not on it.
            assert!(
                !overlap(*a, *c),
                "patch {pi} {a:?} overlaps patch {pj} {c:?}"
            );
        }
    }
    // The drawn text is the label's text, line by line, inside the label.
    let texts = chart_overlay::cell_texts(&cells, 1.0);
    for t in &texts {
        assert!(
            cells.iter().any(|c| {
                let [l, tp, w, h] = c.number.as_ref().unwrap().backing;
                t.left >= l - 0.5
                    && t.left + t.width <= l + w + 0.5
                    && t.top >= tp
                    && t.top <= tp + h
            }),
            "{t:?} is inside no label"
        );
    }
    assert_eq!(
        texts.len(),
        PATCHES + 6,
        "a grey has two lines, a colour one"
    );
}

/// The side of each corner handle's light square, as the overlay draws it at `scale`.
fn handle_sides(b: &Bench, scale: f32) -> Vec<f32> {
    let chart = b.views[0].chart_drawn(AREA, scale).unwrap();
    let shapes = chart_overlay::shapes(&chart, scale);
    shapes[shapes.len() - 8..]
        .chunks(2)
        .map(|pair| {
            let corners = pair[1].0;
            corners[1][0] - corners[0][0]
        })
        .collect()
}

#[test]
fn the_corner_handles_keep_one_comfortable_screen_size_and_grab_radius_at_any_zoom() {
    let mut b = Bench::new("zoomed-handles", 1);
    b.play(&hand_held());
    place(&b, None);
    let at_fit = handle_sides(&b, 1.0);
    assert!(
        at_fit.iter().all(|s| *s >= 12.0),
        "a handle is a comfortable target, not a dot: {at_fit:?}"
    );
    for percent in [200.0, 300.0, 400.0] {
        b.zoom(percent);
        assert_eq!(
            handle_sides(&b, 1.0),
            at_fit,
            "the handles are the same size at {percent} %"
        );
    }
    assert!(
        handle_sides(&b, 2.0).iter().all(|s| *s == 2.0 * at_fit[0]),
        "and they follow the display scale"
    );
    // Grab radius: 15 px from a handle takes it (a comfortable reach), 40 px away does not (it draws a new chart),
    // at Fit and zoomed alike.
    for percent in [1.0, 300.0] {
        b.zoom(percent);
        for (reach, grabs) in [(15.0f32, true), (40.0, false)] {
            let before = b.probe().quad().unwrap();
            let start = b.views[0].chart_drawn(AREA, 1.0).unwrap().handles[0];
            b.pointer(Pointer::Down([start[0] - reach, start[1]]));
            b.pointer(Pointer::Move([start[0] - reach + 30.0, start[1] + 20.0]));
            b.pointer(Pointer::Up);
            let after = b.probe().quad().unwrap();
            if grabs {
                // Only corner 0 moved, by the drag; the others stayed.
                assert_eq!(after.corners[1..], before.corners[1..], "{percent} %");
                assert_ne!(after.corners[0], before.corners[0], "{percent} %");
                b.probe().set_quad(Some(before));
            } else {
                assert_ne!(
                    after.corners[2], before.corners[2],
                    "{percent} %: a new chart"
                );
                b.probe().set_quad(Some(before));
            }
        }
    }
}

#[test]
fn zoomed_a_dragged_handle_is_on_the_pointer_and_four_drags_fit_a_tilted_chart_with_perspective() {
    let mut b = Bench::new("zoomed-fit", 1);
    let (pixels, codes) = chart_card(PW, PH, tilted(), WALL, 0.0, true);
    b.play(&pixels);
    b.zoom(ZOOM);
    place(&b, Some(ZOOM));
    // Each corner is on the chart's true corner, to within a screen pixel, a third of a source pixel here (the picture sits on whole screen pixels; the pointer is at a screen
    // position).
    let quad = b.probe().quad().unwrap();
    for (got, want) in quad.corners.iter().zip(tilted()) {
        assert!(
            (got[0] - want[0]).abs() < 0.4 && (got[1] - want[1]).abs() < 0.4,
            "{got:?} vs {want:?}"
        );
    }
    // So the 24 windows read the card's 24 patches (the thumb and the wall never get in), though the chart is
    // turned and its right edge is shorter than its left.
    let read = b.probe().readings().expect("readings");
    for (i, (r, want)) in read.iter().zip(&codes).enumerate() {
        let r = r.unwrap_or_else(|| panic!("patch {} read nothing", i + 1));
        for c in 0..3 {
            assert!(
                (r.rgb[c] - want[c]).abs() < 0.02,
                "patch {} channel {c}: read {:?}, card {want:?}",
                i + 1,
                r.rgb
            );
        }
    }
    // A straight chart would not: the same card read through the quad drawn straight misses patches.
    let straight = Quad::from_diagonal(tilted()[0], tilted()[2]);
    b.probe().set_quad(Some(straight));
    b.set.set_zoom(0, AREA, 1.0, ZOOM);
    b.play(&pixels);
    let read = b.probe().readings().expect("readings");
    let missed = read
        .iter()
        .zip(&codes)
        .filter(|(r, want)| r.is_none_or(|r| (0..3).any(|c| (r.rgb[c] - want[c]).abs() > 0.02)))
        .count();
    assert!(missed > 0, "a straight box does not fit a tilted chart");
}

#[test]
fn drawing_a_new_chart_works_while_zoomed() {
    let mut b = Bench::new("zoomed-draw", 1);
    b.play(&hand_held());
    b.zoom(ZOOM);
    // A diagonal drag across the zoomed chart, from a point the user picks on screen.
    let (from, to) = ([300.5f32, 250.5], [1400.5f32, 900.5]);
    b.drag(from, to);
    let quad = b.probe().quad().expect("a chart is drawn");
    let source = |s: [f32; 2]| {
        [
            MIDDLE[0] + (s[0] as f64 - AREA[2] as f64 / 2.0) / (ZOOM as f64 / 100.0),
            MIDDLE[1] + (s[1] as f64 - AREA[3] as f64 / 2.0) / (ZOOM as f64 / 100.0),
        ]
    };
    let (a, c) = (source(from), source(to));
    for (got, want) in quad.corners.iter().zip([a, [c[0], a[1]], c, [a[0], c[1]]]) {
        assert!(
            (got[0] - want[0]).abs() < 0.4 && (got[1] - want[1]).abs() < 0.4,
            "{got:?} vs {want:?}"
        );
    }
    // A drag shorter than the least a chart can be (in screen pixels, whatever the zoom) draws nothing new.
    let kept = b.probe().quad();
    b.drag([700.0, 600.0], [708.0, 606.0]);
    assert_eq!(b.probe().quad(), kept, "too short to be a chart");
}

#[test]
fn at_fit_a_small_chart_has_swatches_and_the_overall_line_carries_the_key_numbers_whole_or_shortened()
 {
    let mut b = Bench::new("zoomed-overall", 1);
    b.play(&hand_held());
    place(&b, None);
    // At Fit the patches are about 45 px: room for the swatch, none for numbers.
    let cells = b.cells();
    assert_eq!(cells.len(), PATCHES);
    assert!(
        cells
            .iter()
            .all(|c| c.swatch.is_some() && c.number.is_none()),
        "swatches only"
    );
    let line = |area: [f32; 4]| -> ScaleText {
        let texts = b.set.scale_texts(0, area, 1.0);
        let texts: Vec<_> = texts
            .into_iter()
            .filter(|t| t.text.contains("Exposure"))
            .collect();
        assert_eq!(texts.len(), 1, "one overall line");
        texts[0].clone()
    };
    let whole = line(AREA).text;
    for part in ["Exposure", " stops", "Colour", "Grey cast", " ΔE"] {
        assert!(whole.contains(part), "{whole:?} has {part:?}");
    }
    // In a Panel too narrow for all three, the least important parts go (the cast first), never a cut-off number;
    // the glyph advance is the scale font's.
    let glyph = scopecreep::style::SPACE_CHAR_WIDTH;
    for width in [900.0f32, 560.0, 400.0, 300.0, 200.0] {
        let t = line([0.0, 0.0, width, 400.0]);
        assert!(
            t.text.chars().count() as f32 * glyph <= width,
            "{width}: {:?} does not fit",
            t.text
        );
        assert!(t.text.starts_with("Exposure"), "{width}: {:?}", t.text);
        assert!(
            whole.starts_with(&t.text),
            "{width}: shortened from the left: {:?}",
            t.text
        );
        assert!(
            !t.text.ends_with(" ·") && !t.text.ends_with(' '),
            "{:?}",
            t.text
        );
    }
}

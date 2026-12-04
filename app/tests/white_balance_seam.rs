//! The White Balance chip's box and readout (#316, spec #315), driven at the Feed seam: a stand-in Resolve plays
//! cards with a known cast through the Feed, the app's Feed loop converts and shows them, and the tests read back
//! what the Panel draws and says: the numbers, the bars, the box. Expected values come from the cast written into
//! the card (codes of the Scopes' scale), never from the reading's own code. Needs a GPU.
mod common;
use common::{Rig, TARGET, solid};
use scopecreep::display::{DisplaySet, Pointer, PointerResult};
use scopecreep::feed_loop::FeedLoop;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::picture_view::PictureView;
use scopecreep::settings::PanelSettings;
use scopecreep::style;
use scopecreep::white_balance;
use scopecreep_accuracy::transfer::{acescct_encode, di_encode};
use std::sync::{Arc, Mutex};

const W: u32 = 800;
const H: u32 = 600;
const AREA: [f32; 4] = [20.0, 20.0, 600.0, 400.0];
const NAME: &str = "Channel Viewer";
const VIDEO: &str = "timeline=Rec.709 Gamma 2.4\noutput=Rec.709 Gamma 2.4\nlevels=video\n";
const DATA: &str = "timeline=Rec.709 Gamma 2.4\noutput=Rec.709 Gamma 2.4\nlevels=full\n";
const DWG_PQ: &str = "timeline=DaVinci WG/Intermediate\noutput=Rec.2100 ST2084\nlevels=video\n";
const ACES: &str = "timeline=ACEScct\noutput=Rec.709 BT.1886\nlevels=video\naces_version=2.0\n";

struct Bench {
    rig: Rig,
    feed: FeedLoop,
    set: DisplaySet,
    view: Arc<PictureView>,
    settings: Arc<Mutex<PanelSettings>>,
}

impl Bench {
    fn new(name: &str, colour_setup: Option<&str>) -> Bench {
        let mut rig = Rig::with_colour_setup(name, colour_setup);
        let mut set = DisplaySet::default();
        let view = Arc::new(PictureView::new(&rig.device, &rig.queue, TARGET, false));
        set.register(view.clone());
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
            view,
            settings,
        }
    }

    /// The chip is on, as a click on it leaves the Panel's settings.
    fn chip_on(&mut self) {
        self.settings
            .lock()
            .unwrap()
            .set(NAME, "white_balance", "on");
        self.rig.step(&mut self.feed);
    }

    fn play(&mut self, width: u32, height: u32, pixels: &[f32]) {
        let feed = &mut self.feed;
        self.rig.play(width, height, pixels, |rig| {
            rig.step(feed);
        });
        // The reading arrives when the GPU has finished the copy of the box.
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn reading(&self) -> Option<[f64; 3]> {
        self.view.white_balance_reading()
    }

    fn words(&self) -> Vec<String> {
        self.view.readout_words(AREA, 1.0)
    }

    fn render(&self) -> Vec<u8> {
        self.rig.render(W, H, |pass| {
            self.set.draw(pass, 0, AREA, [W as f32, H as f32], 1.0)
        })
    }
}

fn px(image: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = (y as usize * W as usize + x as usize) * 4;
    [image[i], image[i + 1], image[i + 2]]
}

fn assert_zero(read: Option<[f64; 3]>, what: &str) {
    let o = read.unwrap_or_else(|| panic!("{what}: no reading"));
    assert!(o.iter().all(|v| v.abs() < 0.5), "{what}: {o:?}");
}

#[test]
fn with_the_chip_off_nothing_is_drawn_and_no_pointer_event_is_used() {
    let mut b = Bench::new("wb-off", None);
    b.play(64, 36, &solid(64, 36, [0.4, 0.6, 0.8]));
    assert!(b.reading().is_none() && b.words().is_empty());
    let plain = b.render();
    let c = [AREA[0] + AREA[2] / 2.0, AREA[1] + AREA[3] / 2.0];
    for event in [
        Pointer::Down(c),
        Pointer::Move([c[0] + 30.0, c[1]]),
        Pointer::Up,
    ] {
        assert_eq!(b.set.pointer(0, AREA, 1.0, event), PointerResult::default());
    }
    // The wheel is the picture's zoom, not the box's: it is used (as it is with the chip on or off) and puts no
    // box or reading up.
    let wheel = Pointer::Wheel { at: c, lines: 1.0 };
    assert!(b.set.pointer(0, AREA, 1.0, wheel).used);
    assert!(b.reading().is_none() && b.words().is_empty());
    b.chip_on();
    b.play(64, 36, &solid(64, 36, [0.4, 0.6, 0.8]));
    assert_ne!(
        b.render(),
        plain,
        "the box and readout are drawn once it is on"
    );
}

#[test]
fn nothing_is_drawn_without_a_feed() {
    let mut b = Bench::new("wb-no-feed", None);
    b.chip_on();
    assert!(b.words().is_empty() && b.reading().is_none());
}

#[test]
fn a_neutral_card_reads_zero_at_any_brightness_in_every_colour_setup() {
    // Rec.709: cards at 5, 18, 50 and 75 % of the signal.
    for (setup, label) in [(None, "nosetup"), (Some(VIDEO), "rec709")] {
        let mut b = Bench::new(&format!("wb-neutral-{label}"), setup);
        b.chip_on();
        for level in [0.05f32, 0.18, 0.5, 0.75] {
            b.play(64, 36, &solid(64, 36, [level; 3]));
            assert_zero(b.reading(), &format!("{label} at {level}"));
            assert_eq!(b.words(), ["R", "G", "B", "Neutral"], "{label} at {level}");
        }
    }
    // DaVinci Wide Gamut to Rec.2100 PQ and ACES: grey cards of 5, 18, 50 and 75 % scene light in the timeline's own
    // encoding (equal R, G and B).
    type Encode = fn(f64) -> f64;
    let cases: [(&str, Encode, &str); 2] =
        [(DWG_PQ, di_encode, "dwgpq"), (ACES, acescct_encode, "aces")];
    for (setup, encode, label) in cases {
        let mut b = Bench::new(&format!("wb-neutral-{label}"), Some(setup));
        b.chip_on();
        for light in [0.05, 0.18, 0.5, 0.75] {
            let v = encode(light) as f32;
            b.play(64, 36, &solid(64, 36, [v; 3]));
            assert_zero(b.reading(), &format!("{label} at {light}"));
            assert_eq!(b.words(), ["R", "G", "B", "Neutral"], "{label} at {light}");
        }
    }
}

#[test]
fn a_known_cast_reads_its_codes_at_video_and_data_levels_and_they_sum_to_zero() {
    // Red 0.02 above and blue 0.02 below the middle: 0.02 x 876 = 17.52 codes at video levels, x 1023 = 20.46 at data.
    for (setup, want, text) in [(VIDEO, 17.52, "18"), (DATA, 20.46, "20")] {
        let mut b = Bench::new(&format!("wb-cast-{text}"), Some(setup));
        b.chip_on();
        b.play(64, 36, &solid(64, 36, [0.52, 0.50, 0.48]));
        let o = b.reading().unwrap();
        assert!(
            (o[0] - want).abs() < 0.3 && o[1].abs() < 0.3 && (o[2] + want).abs() < 0.3,
            "{want}: {o:?}"
        );
        assert!(o.iter().sum::<f64>().abs() < 1e-6);
        assert_eq!(
            b.words(),
            [
                "R".to_string(),
                format!("+{text}"),
                "G".to_string(),
                "0".to_string(),
                "B".to_string(),
                format!("-{text}")
            ]
        );
    }
}

#[test]
fn a_green_cast_reads_green_up_with_red_and_blue_sharing_the_minus() {
    let mut b = Bench::new("wb-green", None);
    b.chip_on();
    b.play(64, 36, &solid(64, 36, [0.5, 0.53, 0.5]));
    let o = b.reading().unwrap();
    assert!(
        o[1] > 0.0 && o[0] < 0.0 && (o[0] - o[2]).abs() < 1e-6,
        "{o:?}"
    );
}

#[test]
fn the_reading_is_not_flipped_a_warm_top_and_a_cool_bottom() {
    let (w, h) = (64u32, 64u32);
    let mut b = Bench::new("wb-flip", None);
    b.chip_on();
    // Rows are written bottom first: the picture's top 48 rows are warm and its bottom 16 cool, so the box at the
    // centre (rows 16 to 48) is wholly in the warm part. Flipped, it would sit half in each and read near zero.
    let mut px = Vec::new();
    for row in 0..h {
        let warm = row >= h - 48;
        px.extend((0..w).flat_map(|_| {
            if warm {
                [0.55f32, 0.5, 0.45, 1.0]
            } else {
                [0.45, 0.5, 0.55, 1.0]
            }
        }));
    }
    b.play(w, h, &px);
    let o = b.reading().unwrap();
    assert!(o[0] > 40.0 && o[2] < -40.0, "top-warm reads red up: {o:?}");
}

#[test]
fn a_blown_highlight_in_the_box_does_not_skew_it_and_a_mostly_blown_box_reads_nothing() {
    let (w, h) = (64u32, 64u32);
    let mut b = Bench::new("wb-clip", None);
    b.chip_on();
    let mut px = solid(w, h, [0.5, 0.5, 0.5]);
    for y in 28..32usize {
        for x in 24..40usize {
            let at = (y * w as usize + x) * 4;
            px[at..at + 3].copy_from_slice(&[1.0, 1.0, 1.0]);
        }
    }
    b.play(w, h, &px);
    assert_zero(b.reading(), "a blown highlight");
    b.play(w, h, &solid(w, h, [1.0, 1.0, 1.0]));
    assert!(
        b.reading().is_none() && b.words().is_empty(),
        "mostly clipped reads nothing"
    );
}

#[test]
fn the_readout_follows_every_new_frame() {
    let mut b = Bench::new("wb-live", None);
    b.chip_on();
    b.play(64, 36, &solid(64, 36, [0.52, 0.50, 0.48]));
    assert!(b.reading().unwrap()[0] > 10.0);
    b.play(64, 36, &solid(64, 36, [0.48, 0.50, 0.52]));
    assert!(
        b.reading().unwrap()[0] < -10.0,
        "the grade moved and the number followed"
    );
}

#[test]
fn the_bars_run_from_a_centre_zero_plus_to_the_right_and_the_box_is_drawn_at_the_centre() {
    let mut b = Bench::new("wb-bars", None);
    b.chip_on();
    b.play(64, 36, &solid(64, 36, [0.52, 0.50, 0.48]));
    let image = b.render();
    let o = b.reading().unwrap();
    let layout = white_balance::layout(AREA, 1.0, &white_balance::Reading { offset: o }).unwrap();
    // The R bar is red and right of the zero line; the B bar is blue and left of it.
    let zero_x = layout.zero[0] as u32;
    let row = |letter: &str| {
        layout
            .texts
            .iter()
            .find(|t| t.text == letter)
            .map(|t| t.top as u32)
            .unwrap()
    };
    let right_of_zero = px(&image, zero_x + 6, row("R"));
    let left_of_zero = px(&image, zero_x - 6, row("B"));
    assert!(
        right_of_zero[0] > right_of_zero[2] + 60,
        "{right_of_zero:?}"
    );
    assert!(left_of_zero[2] > left_of_zero[0] + 40, "{left_of_zero:?}");
    assert_eq!(layout.bars.len(), 2, "no bar for green");
    // The box: a light outline round the middle of the picture.
    let p = scopecreep::picture_stage::place(AREA, [64, 36], 0.0).unwrap();
    let fit = p.w / 64.0;
    let (cx, top) = (
        (p.x + p.w / 2.0) as u32,
        (p.y + p.h / 2.0 - 16.0 * fit) as u32,
    );
    let light = (style::STATE_ON[0] * 255.0) as i32;
    let edge = px(&image, cx, top - 1);
    assert!((edge[0] as i32 - light).abs() < 6, "box outline {edge:?}");
}

#[test]
fn the_box_follows_the_panels_zoom() {
    let mut b = Bench::new("wb-zoom", None);
    b.chip_on();
    b.play(192, 108, &solid(192, 108, [0.5, 0.5, 0.5]));
    b.set.set_zoom(0, AREA, 1.0, 400.0);
    let image = b.render();
    let light = (style::STATE_ON[0] * 255.0) as i32;
    let cy = AREA[1] as u32 + 200;
    let on_row: Vec<u32> = (AREA[0] as u32..(AREA[0] + AREA[2]) as u32)
        .filter(|x| (px(&image, *x, cy)[0] as i32 - light).abs() < 6)
        .collect();
    assert!(!on_row.is_empty(), "an outline on the centre row");
    let width = on_row.last().unwrap() - on_row.first().unwrap();
    // 32 source pixels at 400 % are 128 device pixels, the outline a few more.
    assert!((126..=136).contains(&width), "{width}");
}

// Moving the box (#317): clicks and drags on the picture, at the Feed seam.

const PW: u32 = 192;
const PH: u32 = 108;
const WARM: [f32; 4] = [0.55, 0.5, 0.45, 1.0];
const COOL: [f32; 4] = [0.45, 0.5, 0.55, 1.0];

/// A 192 x 108 card painted by `colour(x, y)` (x and y from the picture's top left).
fn card(colour: impl Fn(u32, u32) -> [f32; 4]) -> Vec<f32> {
    // Rows are written bottom first.
    (0..PH)
        .rev()
        .flat_map(|y| (0..PW).map(move |x| (x, y)))
        .flat_map(|(x, y)| colour(x, y))
        .collect()
}

/// Warm on the left half, cool on the right.
fn halves() -> Vec<f32> {
    card(|x, _| if x < 96 { WARM } else { COOL })
}

impl Bench {
    fn pointer(&self, event: Pointer) -> PointerResult {
        let result = self.set.pointer(0, AREA, 1.0, event);
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        result
    }

    /// The device pixel at source pixel (`x`, `y`) of the card, at Fit in AREA.
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        let p = scopecreep::picture_stage::place(AREA, [PW, PH], 0.0).unwrap();
        let fit = p.w / PW as f32;
        [p.x + x * fit, p.y + y * fit]
    }

    fn red(&self) -> f64 {
        self.reading().expect("a reading")[0]
    }
}

#[test]
fn a_click_moves_the_box_and_the_readout_follows_the_new_patch_without_a_new_frame() {
    let mut b = Bench::new("wb-click", None);
    b.chip_on();
    b.play(PW, PH, &halves());
    assert!(b.red().abs() < 3.0, "the centre box straddles both halves");
    let to = b.at(40.0, 54.0);
    assert!(b.pointer(Pointer::Down(to)).used);
    assert!(b.red() > 40.0, "warm patch: {:?}", b.reading());
    assert_eq!(b.words()[1], "+44");
    b.pointer(Pointer::Up);
    let to = b.at(150.0, 54.0);
    b.pointer(Pointer::Down(to));
    b.pointer(Pointer::Up);
    assert!(b.red() < -40.0, "cool patch: {:?}", b.reading());
}

#[test]
fn a_drag_carries_the_box_and_past_an_edge_it_stays_inside_the_picture() {
    let mut b = Bench::new("wb-drag", None);
    b.chip_on();
    // Cool in the leftmost 32 columns and warm in the rightmost 32; the middle is neutral grey.
    b.play(
        PW,
        PH,
        &card(|x, _| match x {
            0..32 => COOL,
            160.. => WARM,
            _ => [0.5, 0.5, 0.5, 1.0],
        }),
    );
    assert!(b.red().abs() < 1.0);
    // A drag that starts on the box (at the centre) carries it without a jump.
    let c = b.at(96.0, 54.0);
    assert!(b.pointer(Pointer::Down(c)).used);
    let r = b.pointer(Pointer::Move([c[0] - 10.0, c[1]]));
    assert!(
        r.used && r.remember.is_empty(),
        "display state is not saved"
    );
    assert!(b.red().abs() < 1.0, "still on the grey");
    b.pointer(Pointer::Move([-500.0, -500.0]));
    assert!(
        b.red() < -43.0,
        "held inside at the left edge: {:?}",
        b.reading()
    );
    b.pointer(Pointer::Move([5000.0, 5000.0]));
    assert!(
        b.red() > 43.0,
        "held inside at the right edge: {:?}",
        b.reading()
    );
    b.pointer(Pointer::Up);
}

#[test]
fn the_box_sits_on_the_pixels_under_the_pointer_at_any_zoom() {
    let mut b = Bench::new("wb-zoom-click", None);
    b.chip_on();
    // A cool stripe 32 columns wide in a warm card.
    b.play(
        PW,
        PH,
        &card(|x, _| if (100..132).contains(&x) { COOL } else { WARM }),
    );
    b.set.set_zoom(0, AREA, 1.0, 400.0);
    // At 400 % the Panel's middle is source column 96, so column 116 (the stripe's middle) is 80 pixels right of it.
    let middle = [AREA[0] + AREA[2] / 2.0, AREA[1] + AREA[3] / 2.0];
    b.pointer(Pointer::Down([middle[0] + 80.0, middle[1]]));
    assert!(b.red() < -40.0, "on the stripe: {:?}", b.reading());
    b.pointer(Pointer::Up);
    b.pointer(Pointer::Down([middle[0] - 80.0, middle[1]]));
    assert!(b.red() > 40.0, "off it: {:?}", b.reading());
    b.pointer(Pointer::Up);
}

#[test]
fn the_box_stays_put_as_frames_and_the_grade_change() {
    let mut b = Bench::new("wb-stays", None);
    b.chip_on();
    b.play(PW, PH, &halves());
    let to = b.at(40.0, 54.0);
    b.pointer(Pointer::Down(to));
    b.pointer(Pointer::Up);
    assert!(b.red() > 40.0);
    // The grade flips: the left is now cool. The box is still on the left.
    b.play(PW, PH, &card(|x, _| if x < 96 { COOL } else { WARM }));
    assert!(b.red() < -40.0, "{:?}", b.reading());
}

#[test]
fn the_loupe_and_the_box_do_not_fight_over_a_drag() {
    let mut b = Bench::new("wb-loupe", None);
    b.chip_on();
    b.play(PW, PH, &halves());
    b.settings.lock().unwrap().set(NAME, "loupe", "on");
    b.rig.step(&mut b.feed);
    b.render();
    let loupe = b.view.drawn().expect("the Loupe is on").loupe;
    let inside = |r: [f32; 4], p: [f32; 2]| {
        p[0] >= r[0] && p[0] < r[0] + r[2] && p[1] >= r[1] && p[1] < r[1] + r[3]
    };
    let middle = [loupe[0] + loupe[2] / 2.0, loupe[1] + loupe[3] / 2.0];
    let before = b.reading();
    // Dragging the Loupe leaves the box where it was.
    assert!(b.pointer(Pointer::Down(middle)).used);
    b.pointer(Pointer::Move([middle[0] - 40.0, middle[1] - 20.0]));
    b.pointer(Pointer::Up);
    assert_eq!(b.reading(), before, "the box did not move with the Loupe");
    b.render();
    let moved = b.view.drawn().unwrap().loupe;
    assert_ne!(moved, loupe, "the Loupe moved");
    // A click off the Loupe moves the box and leaves the Loupe.
    let to = [40.0, 70.0]
        .into_iter()
        .map(|y| b.at(40.0, y))
        .find(|p| !inside(moved, *p))
        .expect("a spot off the Loupe");
    assert!(b.pointer(Pointer::Down(to)).used);
    b.pointer(Pointer::Move([to[0] + 5.0, to[1]]));
    b.pointer(Pointer::Up);
    assert!(b.red() > 40.0, "{:?}", b.reading());
    b.render();
    assert_eq!(b.view.drawn().unwrap().loupe, moved, "the Loupe stayed");
}

/// A warm card with a neutral square, `inner` pixels a side, at the centre.
fn card_with_neutral_centre(width: u32, height: u32, inner: u32) -> Vec<f32> {
    let (l, t) = ((width - inner) / 2, (height - inner) / 2);
    (0..height)
        .flat_map(|y| {
            (0..width).flat_map(move |x| {
                let inside = x >= l && x < l + inner && y >= t && y < t + inner;
                if inside {
                    [0.5, 0.5, 0.5, 1.0]
                } else {
                    [0.56, 0.5, 0.44, 1.0]
                }
            })
        })
        .collect()
}

#[test]
fn small_medium_and_large_change_the_area_averaged_and_the_readout_follows() {
    // A neutral 24 px square in a warm card: the small box (16 px) sits wholly on it, the medium (32) and the large
    // (64) take in more of the warm card, so the red reading grows with the box.
    let mut b = Bench::new("wb-size", None);
    b.chip_on();
    let reads = |b: &mut Bench, size: Option<&str>| {
        if let Some(size) = size {
            b.settings
                .lock()
                .unwrap()
                .set(NAME, "white_balance_size", size);
        }
        b.rig.step(&mut b.feed);
        b.play(W, H, &card_with_neutral_centre(W, H, 24));
        b.reading().unwrap()
    };
    let medium = reads(&mut b, None);
    let small = reads(&mut b, Some("small"));
    let large = reads(&mut b, Some("large"));
    assert!(
        small[0].abs() < 0.5,
        "small is wholly on the neutral square: {small:?}"
    );
    assert!(medium[0] > small[0] + 1.0, "medium: {medium:?}");
    assert!(large[0] > medium[0] + 1.0, "large: {large:?}");
    // The whole warm card reads about +52.6 codes (0.06 of 0.876 per code); the 64 px box holds the 24 px neutral
    // square (576 of 4096 px), so it reads (1 - 576/4096) of that, about 45.
    assert!((large[0] - 45.2).abs() < 1.5, "large: {large:?}");
    let again = reads(&mut b, Some("medium"));
    assert_eq!(again, medium, "back to medium reads as before");
    let words = b.words();
    assert_eq!(words[0], "R");
    assert_eq!(
        words[1],
        format!("+{}", medium[0].round() as i32),
        "the readout follows"
    );
}

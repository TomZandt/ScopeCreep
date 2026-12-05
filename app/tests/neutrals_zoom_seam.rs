//! Zoom, pan and Link on Neutrals and Gamut Warning (#324, spec #323), proven at the Feed seam as for the other
//! picture Panels (picture_panels_zoom_seam.rs, link_seam.rs): synthetic frames go in as Resolve's would, each Panel
//! draws into a target and the tests read the pixels back. Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::arri_false_colour::ArriFalseColour;
use scopecreep::display::{Display, DisplaySet, Pointer};
use scopecreep::gamut_warning::GamutWarning;
use scopecreep::highlight_neutrals::HighlightNeutrals;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::settings::PanelSettings;
use scopecreep::zoom::link_remembered;
use std::sync::Arc;

const W: u32 = 400;
const H: u32 = 300;
/// The Panel's content: 320 x 240 at (20, 20).
const AREA: [f32; 4] = [20.0, 20.0, 320.0, 240.0];
const SETUP: &str = "timeline=Rec.709 Gamma 2.4\noutput=Rec.709 Gamma 2.4\n";
const NEUTRALS: usize = 0;
const GAMUT: usize = 1;
const ARRI: usize = 2;
const NAMES: [&str; 3] = ["Neutrals", "Gamut Warning", "False Colour - Arri"];
/// 640 x 360 in 320 x 240 is Fit 50 %.
const FRAME: [u32; 2] = [640, 360];

struct Bench {
    rig: Rig,
    conversion: OutputConversion,
    set: DisplaySet,
    settings: PanelSettings,
}

fn poll(
    rig: &mut Rig,
    conversion: &mut OutputConversion,
    set: &DisplaySet,
    settings: &PanelSettings,
) {
    rig.poll(|encoder, gpu_frame| {
        let shown = conversion
            .convert(encoder, gpu_frame)
            .expect("GPU memory for the converted picture");
        set.on_frame(encoder, shown);
        set.on_timeline_frame(encoder, gpu_frame);
    });
    set.configure(&rig.monitor.status().display_context(), settings);
}

impl Bench {
    fn new(name: &str) -> Bench {
        let mut rig = Rig::with_colour_setup(name, Some(SETUP));
        let mut set = DisplaySet::default();
        set.register(Arc::new(HighlightNeutrals::new(
            &rig.device,
            &rig.queue,
            TARGET,
            false,
        )));
        set.register(Arc::new(GamutWarning::new(&rig.device, &rig.queue, TARGET)));
        set.register(Arc::new(ArriFalseColour::new(
            &rig.device,
            &rig.queue,
            TARGET,
        )));
        let mut conversion = OutputConversion::new(&rig.device, &rig.queue);
        let mut settings = PanelSettings::default();
        settings.set("False Colour - Arri", "legend", "off");
        poll(&mut rig, &mut conversion, &set, &settings);
        set.set_link(false, 0);
        let mut bench = Bench {
            rig,
            conversion,
            set,
            settings,
        };
        bench.play(&stripes());
        bench
    }

    fn play(&mut self, pixels: &[f32]) {
        let (conversion, set, settings) = (&mut self.conversion, &self.set, &self.settings);
        self.rig.play(FRAME[0], FRAME[1], pixels, |rig| {
            poll(rig, conversion, set, settings)
        });
        for i in 0..NAMES.len() {
            self.render(i);
        }
    }

    fn render(&self, index: usize) -> Vec<u8> {
        self.rig.render(W, H, |pass| {
            self.set.draw(pass, index, AREA, [W as f32, H as f32], 1.0)
        })
    }

    fn pointer(&self, index: usize, event: Pointer) -> bool {
        self.set.pointer(index, AREA, 1.0, event).used
    }

    fn wheel(&self, index: usize, lines: f32) -> bool {
        self.pointer(
            index,
            Pointer::Wheel {
                at: middle(),
                lines,
            },
        )
    }

    fn chip(&self, index: usize) -> String {
        self.set
            .zoom(index, AREA, 1.0)
            .unwrap_or_else(|| panic!("{} has a zoom", NAMES[index]))
            .text
    }

    fn wheel_to(&self, index: usize, text: &str) {
        for _ in 0..30 {
            if self.chip(index) == text {
                return;
            }
            self.wheel(index, 1.0);
        }
        panic!(
            "{}: never reached {text}: at {}",
            NAMES[index],
            self.chip(index)
        );
    }

    fn drag(&self, index: usize, dx: f32, dy: f32) {
        let from = middle();
        self.pointer(index, Pointer::MiddleDown(from));
        self.pointer(index, Pointer::Move([from[0] + dx, from[1] + dy]));
        self.pointer(index, Pointer::MiddleUp);
    }
}

fn middle() -> [f32; 2] {
    [AREA[0] + AREA[2] / 2.0, AREA[1] + AREA[3] / 2.0]
}

fn px(image: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = (y as usize * W as usize + x as usize) * 4;
    [image[i], image[i + 1], image[i + 2]]
}

/// A frame (bottom row first) whose neighbouring columns differ on every rule: dull grey, then saturated orange.
fn stripes() -> Vec<f32> {
    (0..FRAME[1])
        .flat_map(|_| {
            (0..FRAME[0]).flat_map(|x| {
                if x % 2 == 0 {
                    [0.3, 0.3, 0.3, 1.0]
                } else {
                    [0.9, 0.5, 0.2, 1.0]
                }
            })
        })
        .collect()
}

/// Lengths of the runs of equal values, less the first and last (which the Panel's edge cuts short).
fn runs(values: &[[u8; 3]]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut n = 1;
    for pair in values.windows(2) {
        if pair[0] == pair[1] {
            n += 1;
        } else {
            out.push(n);
            n = 1;
        }
    }
    out.push(n);
    out[1..out.len() - 1].to_vec()
}

fn row(image: &[u8], y: u32) -> Vec<[u8; 3]> {
    (AREA[0] as u32..(AREA[0] + AREA[2]) as u32)
        .map(|x| px(image, x, y))
        .collect()
}

#[test]
fn neutrals_and_gamut_warning_zoom_in_exact_squares_with_the_wheel_from_fit_to_400() {
    let b = Bench::new("nz-squares");
    for i in [NEUTRALS, GAMUT] {
        assert_eq!(b.chip(i), "Fit 50 %", "{}", NAMES[i]);
        let fit = b.render(i);
        for (text, k) in [("100 %", 1usize), ("200 %", 2), ("400 %", 4)] {
            b.wheel_to(i, text);
            let r = runs(&row(&b.render(i), (AREA[1] + AREA[3] / 2.0) as u32));
            assert!(
                r.len() > 20 && r.iter().all(|n| *n == k),
                "{} at {text}: runs {r:?}",
                NAMES[i]
            );
        }
        for _ in 0..30 {
            b.wheel(i, -1.0);
        }
        assert_eq!(b.chip(i), "Fit 50 %", "{}: and back to Fit", NAMES[i]);
        assert_eq!(b.render(i), fit, "{}: drawn as before at Fit", NAMES[i]);
    }
}

#[test]
fn a_middle_drag_pans_neutrals_and_gamut_warning() {
    let b = Bench::new("nz-pan");
    for i in [NEUTRALS, GAMUT] {
        b.wheel_to(i, "200 %");
        let first = b.render(i);
        let from = middle();
        assert!(b.pointer(i, Pointer::MiddleDown(from)), "{}", NAMES[i]);
        assert!(
            b.pointer(i, Pointer::Move([from[0] - 41.0, from[1] - 10.0])),
            "{}",
            NAMES[i]
        );
        assert!(b.pointer(i, Pointer::MiddleUp), "{}", NAMES[i]);
        assert_ne!(b.render(i), first, "{}: the picture moved", NAMES[i]);
    }
}

#[test]
fn zoomed_and_panned_nothing_is_drawn_outside_the_panel() {
    let b = Bench::new("nz-outside");
    for i in [NEUTRALS, GAMUT] {
        b.wheel_to(i, "100 %");
        b.drag(i, 0.0, 300.0);
        let image = b.render(i);
        for (x, y) in [
            (10, 150),
            (345, 150),
            (150, 10),
            (150, 265),
            (2, 2),
            (390, 290),
        ] {
            assert_eq!(
                px(&image, x, y),
                [0, 0, 0],
                "{}: outside the Panel at {x}, {y}",
                NAMES[i]
            );
        }
    }
}

#[test]
fn zooming_one_leaves_the_others_at_fit_while_link_is_off() {
    let b = Bench::new("nz-own");
    b.wheel_to(NEUTRALS, "200 %");
    assert_eq!(b.chip(GAMUT), "Fit 50 %");
    assert_eq!(b.chip(ARRI), "Fit 50 %");
}

#[test]
fn with_link_on_neutrals_zooms_and_pans_together_with_the_other_picture_panels() {
    let b = Bench::new("nz-link");
    b.set.set_link(true, NEUTRALS);
    b.wheel_to(ARRI, "200 %");
    for i in 0..NAMES.len() {
        assert_eq!(b.chip(i), "200 %", "{}", NAMES[i]);
    }
    let before = b.render(NEUTRALS);
    b.drag(ARRI, -41.0, 0.0);
    assert_ne!(b.render(NEUTRALS), before, "a pan in ARRI moves Neutrals");
    // And back: Neutrals drives the others.
    b.wheel_to(NEUTRALS, "400 %");
    for i in 0..NAMES.len() {
        assert_eq!(b.chip(i), "400 %", "{}", NAMES[i]);
    }
    // The view block of Neutrals shows the zoom and a lit Link.
    let block = b.set.view_block(NEUTRALS, AREA, 1.0);
    assert!(block.enabled && block.link, "lit");
    assert_eq!(block.readout, "400 %");
    // Fit on Neutrals takes every Panel back to Fit.
    b.set.fit_panel(NEUTRALS, AREA, 1.0);
    for i in 0..NAMES.len() {
        assert!(b.chip(i).starts_with("Fit"), "{}", NAMES[i]);
    }
}

#[test]
fn neutrals_keeps_its_cast_chip_beside_the_view_block_and_the_zoom_is_not_saved() {
    let b = Bench::new("nz-chips");
    b.wheel_to(NEUTRALS, "200 %");
    let toolbar = b.set.toolbar(NEUTRALS, &b.settings);
    assert!(
        toolbar.chips.iter().all(|c| !c.text.contains('%')),
        "zoom is in the view block, not a chip"
    );
    assert!(toolbar.chips.iter().any(|c| c.text == "Cast"));
    // Nothing of the zoom reaches the saved settings, and Link is remembered as for the other Panels.
    assert!(!b.settings.to_text().contains("zoom"));
    assert!(
        HighlightNeutrals::new(&b.rig.device, &b.rig.queue, TARGET, false)
            .state_keys()
            .is_empty(),
        "the zoom is not among what the Panel remembers"
    );
    assert!(link_remembered(&PanelSettings::default()));
}

//! The chart quad and patch sampling (#327, spec #322), driven at the Feed seam: a stand-in Resolve plays a
//! ColorChecker (the chart code of the accuracy crate) through the Feed, painted straight, rotated or skewed by
//! the chart's own homography, the app's Output Conversion converts it, and the chart probe reads the 24 windows
//! off the converted picture on the GPU. Expected values are the f64 reference pipeline of the accuracy crate
//! applied to the chart's published patch values (proven against Resolve in #10), never the probe's own code.
//! Needs a GPU.
mod common;
use common::Rig;
use scopecreep::chart_quad::{ChartProbe, DEFAULT_WINDOW, PATCHES, PatchReading, Quad, SourceKey};
use scopecreep::output_conversion::OutputConversion;
use scopecreep_accuracy::colorchecker::{ColorChecker, TimelineSpace};
use scopecreep_accuracy::pipeline::Pipeline;

const DWG_REC709: &str = "timeline=DaVinci WG/Intermediate\noutput=Rec.709 Gamma 2.4\n";
const REC709: &str = "timeline=Rec.709 Gamma 2.4\noutput=Rec.709 Gamma 2.4\n";
const W: u32 = 720;
const H: u32 = 480;

struct Bench {
    rig: Rig,
    conversion: OutputConversion,
    probe: ChartProbe,
}

impl Bench {
    fn new(name: &str, colour_setup: &str) -> Bench {
        let rig = Rig::with_colour_setup(name, Some(colour_setup));
        let conversion = OutputConversion::new(&rig.device, &rig.queue);
        let probe = ChartProbe::new(&rig.device);
        Bench {
            rig,
            conversion,
            probe,
        }
    }

    /// As the app does after every poll of the Feed: upload, Output Conversion, the probe reads the converted
    /// picture, and the probe follows which source the Feed is playing.
    fn step(&mut self) {
        let (conversion, probe) = (&mut self.conversion, &self.probe);
        self.rig.poll(|encoder, gpu_frame| {
            if let Some(shown) = conversion.convert(encoder, gpu_frame) {
                probe.record(encoder, shown);
            }
        });
        // The Colour Setup arrives with the first frame: the picture on screen is converted again for it.
        let setup = self.rig.monitor.status().colour_setup().map(|c| c.setup);
        self.conversion.follow(
            setup.as_ref(),
            self.rig.uploader.frame(),
            |encoder, shown| probe.record(encoder, shown),
        );
        if let Some(key) = SourceKey::of(self.rig.monitor.status()) {
            self.probe.follow(&key);
        }
    }

    /// Resolve plays one frame (`pixels` top row first, as a picture is drawn) and the app takes it; the readings
    /// arrive when the GPU has finished the copy.
    fn play(&mut self, width: u32, height: u32, pixels: &[f32]) {
        let feed = flip(pixels, width, height);
        self.rig.write(width, height, &feed);
        for _ in 0..50 {
            self.rig.now += common::MS;
            self.step();
        }
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }
}

/// The Feed carries the bottom row first.
fn flip(pixels: &[f32], width: u32, height: u32) -> Vec<f32> {
    let row = width as usize * 4;
    (0..height as usize)
        .rev()
        .flat_map(|y| pixels[y * row..(y + 1) * row].iter().copied())
        .collect()
}

/// A picture of the chart in `space` seen through `quad`: every pixel whose centre falls on a patch is that
/// patch's encoded colour, the rest a mid grey; top row first.
fn picture(space: TimelineSpace, quad: &Quad) -> Vec<f32> {
    let chart = ColorChecker::new(space);
    let h = quad.homography().unwrap();
    let mut px: Vec<f32> = (0..W * H).flat_map(|_| [0.3, 0.3, 0.3, 1.0]).collect();
    for y in 0..H {
        for x in 0..W {
            let Some([u, v]) = h.unmap([x as f64 + 0.5, y as f64 + 0.5]) else {
                continue;
            };
            if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                continue;
            }
            let number = (v * 4.0) as usize * 6 + (u * 6.0) as usize;
            let rgb = chart.patches()[number].encoded;
            let at = ((y * W + x) * 4) as usize;
            px[at..at + 3].copy_from_slice(&rgb.map(|c| c as f32));
        }
    }
    px
}

fn usable(rgb: [f64; 3]) -> bool {
    rgb.iter().all(|c| *c > 0.0 && *c < 1.0)
}

/// Every patch reads what the reference pipeline makes of it, or nothing where that is clipped.
fn assert_reads_the_reference(
    read: &[Option<PatchReading>; PATCHES],
    space: TimelineSpace,
    reference: &Pipeline,
    what: &str,
) {
    let chart = ColorChecker::new(space);
    let mut read_count = 0;
    for (index, patch) in chart.patches().iter().enumerate() {
        let want = reference.apply(patch.encoded);
        match (read[index], usable(want)) {
            (Some(r), true) => {
                read_count += 1;
                for c in 0..3 {
                    assert!(
                        (r.rgb[c] - want[c]).abs() < 2e-3,
                        "{what}: patch {} ({}) channel {c}: read {:?}, reference {want:?}",
                        patch.number,
                        patch.name,
                        r.rgb
                    );
                }
            }
            (None, false) => {}
            (got, _) => panic!(
                "{what}: patch {} ({}): read {got:?}, reference {want:?}",
                patch.number, patch.name
            ),
        }
    }
    assert!(read_count >= 20, "{what}: only {read_count} patches read");
}

const STRAIGHT: [[f64; 2]; 4] = [[60.0, 40.0], [660.0, 40.0], [660.0, 440.0], [60.0, 440.0]];

#[test]
fn a_straight_chart_gives_24_windows_with_the_converted_pictures_averages() {
    let mut b = Bench::new("chart-straight", DWG_REC709);
    let quad = Quad { corners: STRAIGHT };
    b.probe.set_quad(Some(quad));
    b.play(W, H, &picture(TimelineSpace::DavinciIntermediate, &quad));
    let read = b.probe.readings().expect("readings");
    assert_reads_the_reference(
        &read,
        TimelineSpace::DavinciIntermediate,
        &Pipeline::dwg_rec709(),
        "straight",
    );
}

#[test]
fn a_rotated_chart_and_a_skewed_chart_read_the_same_patches() {
    let mut b = Bench::new("chart-rotated-skewed", DWG_REC709);
    let (c, s) = (15f64.to_radians().cos(), 15f64.to_radians().sin());
    let turn = |p: [f64; 2]| {
        [
            360.0 + (p[0] - 225.0) * c - (p[1] - 150.0) * s,
            240.0 + (p[0] - 225.0) * s + (p[1] - 150.0) * c,
        ]
    };
    let rotated = Quad {
        corners: [[0.0, 0.0], [450.0, 0.0], [450.0, 300.0], [0.0, 300.0]].map(turn),
    };
    let skewed = Quad {
        corners: [[200.0, 40.0], [520.0, 70.0], [660.0, 440.0], [60.0, 400.0]],
    };
    for (quad, what) in [(rotated, "rotated"), (skewed, "skewed")] {
        b.probe.set_quad(Some(quad));
        b.play(W, H, &picture(TimelineSpace::DavinciIntermediate, &quad));
        let read = b
            .probe
            .readings()
            .unwrap_or_else(|| panic!("{what}: readings"));
        assert_reads_the_reference(
            &read,
            TimelineSpace::DavinciIntermediate,
            &Pipeline::dwg_rec709(),
            what,
        );
    }
}

#[test]
fn the_window_size_changes_the_area_averaged() {
    let mut b = Bench::new("chart-window", REC709);
    let quad = Quad { corners: STRAIGHT };
    // Patch 1's cell is x 60..160, y 40..140; its middle 40 % reads one colour, the rest of the cell another.
    let mut px = picture(TimelineSpace::DavinciIntermediate, &quad);
    for y in 40..140usize {
        for x in 60..160usize {
            let inner = (80..140).contains(&x) && (60..120).contains(&y);
            let at = (y * W as usize + x) * 4;
            px[at..at + 3].copy_from_slice(if inner { &[0.2; 3] } else { &[0.6; 3] });
        }
    }
    b.probe.set_quad(Some(quad));
    assert_eq!(b.probe.window_share(), DEFAULT_WINDOW);
    b.play(W, H, &px);
    // The middle 60 % (x 80..140, y 60..120) is chosen here; the default is the middle 50 %.
    b.probe.set_window_share(0.6);
    b.play(W, H, &px);
    let sixty = b.probe.readings().unwrap()[0].unwrap();
    assert_eq!(sixty.covered, 3600);
    assert!((sixty.rgb[0] - 0.2).abs() < 1e-4);
    b.probe.set_window_share(1.0);
    b.play(W, H, &px);
    let whole = b.probe.readings().unwrap()[0].unwrap();
    assert_eq!(whole.covered, 10000);
    let want = (3600.0 * 0.2 + 6400.0 * 0.6) / 10000.0;
    assert!((whole.rgb[0] - want).abs() < 1e-4, "{:?}", whole.rgb);
}

#[test]
fn a_mostly_clipped_patch_reads_nothing_and_the_others_still_read() {
    let mut b = Bench::new("chart-clipped", REC709);
    let quad = Quad { corners: STRAIGHT };
    let mut px = picture(TimelineSpace::DavinciIntermediate, &quad);
    // Patch 2 (cell x 160..260, y 40..140) blown white across its whole cell; patch 3 with about a quarter of its
    // window blown (the default window is x 285..335, y 65..115; the first 12 columns).
    for cell in [[160usize, 40, 260, 140], [280, 60, 297, 120]] {
        for y in cell[1]..cell[3] {
            for x in cell[0]..cell[2] {
                let at = (y * W as usize + x) * 4;
                px[at..at + 3].copy_from_slice(&[1.0; 3]);
            }
        }
    }
    b.probe.set_quad(Some(quad));
    b.play(W, H, &px);
    let read = b.probe.readings().unwrap();
    assert!(read[1].is_none(), "a blown patch reads nothing");
    let p3 = read[2].expect("a quarter blown still reads");
    assert_eq!((p3.used, p3.covered), (38 * 50, 2500));
    assert!(read[0].is_some() && read[3].is_some());
}

#[test]
fn the_quad_survives_new_frames_and_grade_changes_and_clears_on_a_new_source() {
    let mut b = Bench::new("chart-lifetime", REC709);
    let quad = Quad { corners: STRAIGHT };
    b.probe.set_quad(Some(quad));
    b.play(W, H, &picture(TimelineSpace::DavinciIntermediate, &quad));
    let first = b.probe.readings().unwrap()[0].unwrap().rgb;
    // A graded frame of the same clip: the quad stays and the reading follows the grade.
    let mut graded = picture(TimelineSpace::DavinciIntermediate, &quad);
    for p in graded.chunks_mut(4) {
        p[0] *= 0.5;
    }
    b.play(W, H, &graded);
    assert_eq!(b.probe.quad(), Some(quad));
    let second = b.probe.readings().unwrap()[0].unwrap().rgb;
    assert!((second[0] - first[0] * 0.5).abs() < 1e-3 && (second[1] - first[1]).abs() < 1e-3);
    // Another clip arrives (a different size of picture): the chart's place means nothing there.
    b.play(
        320,
        240,
        &(0..320 * 240)
            .flat_map(|_| [0.4, 0.4, 0.4, 1.0])
            .collect::<Vec<f32>>(),
    );
    assert_eq!(b.probe.quad(), None);
    assert!(b.probe.readings().is_none());
}

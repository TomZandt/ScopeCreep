//! #313 probe: the white balance reading proven at the Feed seam on the CPU. A stand-in Resolve plays cards with
//! a known cast through the Feed; the reading must be the cast, in codes, and zero for a neutral card.
use scopecreep::monitor::Monitor;
use scopecreep::white_balance::{DATA_SPAN, Picker, VIDEO_SPAN, read};
use scopecreep_feed::{FeedWriter, FrameMeta, now_ns};

fn feed(name: &str) -> (std::path::PathBuf, FeedWriter) {
    let path = std::path::PathBuf::from(format!(
        "/dev/shm/scopecreep-test-{}-{name}",
        std::process::id()
    ));
    scopecreep_feed::remove_feed(&path);
    let writer = FeedWriter::create(&path, 4, 256 * 256 * 16).unwrap();
    (path, writer)
}

/// Plays `pixels` (RGBA, bottom row first) and reads the picker from the frame the app takes.
fn play_and_read(
    name: &str,
    w: u32,
    h: u32,
    pixels: &[f32],
    picker: Picker,
    span: f64,
) -> Option<[f64; 3]> {
    let (path, mut writer) = feed(name);
    let mut monitor = Monitor::new(&path);
    let meta = FrameMeta {
        width: w,
        height: h,
        frame_time: 86400.0,
        frame_rate: 24.0,
        render_ns: now_ns(),
        sender_instance: 1,
    };
    writer.write_frame(&meta, pixels).unwrap();
    let mut now = now_ns();
    let mut out = None;
    for _ in 0..50 {
        now += 1_000_000;
        monitor.poll(now, &mut |f| {
            out = read(
                f.pixels(),
                f.row_floats(),
                f.width(),
                f.height(),
                f.bottom_up(),
                picker,
                span,
            )
            .map(|r| r.offset);
        });
        if out.is_some() {
            break;
        }
    }
    scopecreep_feed::remove_feed(&path);
    out
}

const CENTRE: Picker = Picker {
    centre: (0.5, 0.5),
    half: 8,
};

fn card(w: u32, h: u32, rgb: [f32; 3]) -> Vec<f32> {
    scopecreep_feed::synthetic::solid(w, h, [rgb[0], rgb[1], rgb[2], 1.0])
}

#[test]
fn a_neutral_card_reads_zero_at_any_brightness() {
    for level in [0.05f32, 0.18, 0.46, 0.8, 0.95] {
        let o = play_and_read(
            &format!("neutral{level}"),
            64,
            64,
            &card(64, 64, [level; 3]),
            CENTRE,
            VIDEO_SPAN,
        )
        .unwrap();
        assert!(o.iter().all(|v| v.abs() < 1e-3), "{level}: {o:?}");
    }
}

#[test]
fn a_warm_wall_reads_red_up_and_blue_down_in_codes() {
    // 0.02 either side of 0.5 is 0.02 * 876 = 17.5 codes at video levels.
    let o = play_and_read(
        "warm",
        64,
        64,
        &card(64, 64, [0.52, 0.50, 0.48]),
        CENTRE,
        VIDEO_SPAN,
    )
    .unwrap();
    assert!(
        (o[0] - 17.52).abs() < 0.05 && o[1].abs() < 0.05 && (o[2] + 17.52).abs() < 0.05,
        "{o:?}"
    );
    assert!(o.iter().sum::<f64>().abs() < 1e-6, "the three sum to zero");
    let d = play_and_read(
        "warmd",
        64,
        64,
        &card(64, 64, [0.52, 0.50, 0.48]),
        CENTRE,
        DATA_SPAN,
    )
    .unwrap();
    assert!((d[0] - 20.46).abs() < 0.05, "{d:?}");
}

#[test]
fn a_green_cast_reads_green_up_and_the_others_share_the_minus() {
    let o = play_and_read(
        "green",
        64,
        64,
        &card(64, 64, [0.5, 0.53, 0.5]),
        CENTRE,
        VIDEO_SPAN,
    )
    .unwrap();
    assert!(
        o[1] > 0.0 && o[0] < 0.0 && (o[0] - o[2]).abs() < 1e-6,
        "{o:?}"
    );
}

#[test]
fn the_box_reads_where_it_is_and_the_picture_is_not_flipped() {
    // Bottom row first: the picture's top half is warm, its bottom half cool.
    let (w, h) = (64u32, 64u32);
    let mut px = Vec::new();
    for row in 0..h {
        let top = row >= h / 2; // rows are stored bottom first
        px.extend((0..w).flat_map(|_| {
            if top {
                [0.55f32, 0.5, 0.45, 1.0]
            } else {
                [0.45, 0.5, 0.55, 1.0]
            }
        }));
    }
    let top = play_and_read(
        "top",
        w,
        h,
        &px,
        Picker {
            centre: (0.5, 0.1),
            half: 4,
        },
        VIDEO_SPAN,
    )
    .unwrap();
    let bottom = play_and_read(
        "bot",
        w,
        h,
        &px,
        Picker {
            centre: (0.5, 0.9),
            half: 4,
        },
        VIDEO_SPAN,
    )
    .unwrap();
    assert!(top[0] > 0.0 && bottom[2] > 0.0, "{top:?} {bottom:?}");
}

#[test]
fn clipped_pixels_do_not_skew_the_average_and_a_mostly_clipped_box_reads_nothing() {
    let (w, h) = (64u32, 64u32);
    let mut px = card(w, h, [0.5, 0.5, 0.5]);
    // A stray blown highlight in a quarter of the box.
    for y in 28..32 {
        for x in 24..40 {
            let at = (y * w as usize + x) * 4;
            px[at..at + 3].copy_from_slice(&[1.0, 1.0, 1.0]);
        }
    }
    let o = play_and_read("spec", w, h, &px, CENTRE, VIDEO_SPAN).unwrap();
    assert!(o.iter().all(|v| v.abs() < 1e-3), "{o:?}");
    let blown = card(w, h, [1.0, 1.0, 1.0]);
    assert!(play_and_read("blown", w, h, &blown, CENTRE, VIDEO_SPAN).is_none());
}

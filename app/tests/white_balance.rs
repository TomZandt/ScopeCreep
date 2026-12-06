//! The Vectorscope - White Balance Panel's measuring, in pure functions (#335, ADR 0066): the picker's box on a
//! Channel Viewer, the pixels of that box as a cloud of Cb and Cr, the greys' sample windows of a placed chart as six
//! clouds, and where a cloud lands on the plot. Expected values are worked by hand from the BT.709 constants
//! (Cb = (B - Y) / 1.8556, Cr = (R - Y) / 1.5748), never from this module's own maths.
use scopecreep::chart_quad::Quad;
use scopecreep::white_balance::{self, BoxSize};

const W709: [f64; 3] = [0.2126, 0.7152, 0.0722];

fn patch(rgb: [f32; 3], n: u32) -> Vec<f32> {
    (0..n * n)
        .flat_map(|_| [rgb[0], rgb[1], rgb[2], 1.0])
        .collect()
}

#[test]
fn the_box_starts_at_the_centre_is_never_bigger_than_the_picture_and_stays_inside_it() {
    let m = BoxSize::default();
    assert_eq!(
        white_balance::region([1920, 1080], m, white_balance::CENTRE),
        [944, 524, 32, 32]
    );
    assert_eq!(
        white_balance::region([1920, 1080], BoxSize::new(16), white_balance::CENTRE),
        [952, 532, 16, 16]
    );
    assert_eq!(
        white_balance::region([1920, 1080], BoxSize::new(64), white_balance::CENTRE),
        [928, 508, 64, 64]
    );
    assert_eq!(white_balance::region([10, 6], m, [0.5, 0.5]), [0, 0, 10, 6]);
    // A centre past an edge gives the box that touches the edge, and the centre is moved to where it sits.
    assert_eq!(
        white_balance::region([1920, 1080], m, [1.4, -0.3]),
        [1888, 0, 32, 32]
    );
    let c = white_balance::clamp_centre([1920, 1080], m, [1.4, -0.3]);
    assert!((c[0] - 1904.0 / 1920.0).abs() < 1e-6 && (c[1] - 16.0 / 1080.0).abs() < 1e-6);
}

#[test]
fn a_neutral_patch_is_a_cloud_on_the_centre_at_any_brightness() {
    for level in [0.05f32, 0.18, 0.5, 0.75] {
        let px = patch([level; 3], 8);
        let points = white_balance::box_cloud(&px, 32, 8, 8, W709).expect("a cloud");
        assert_eq!(points.len(), 64);
        assert!(
            points
                .iter()
                .all(|p| p[0].abs() < 1e-6 && p[1].abs() < 1e-6),
            "grey {level} sits on the cross"
        );
    }
}

#[test]
fn a_known_cast_is_where_the_vectorscope_puts_that_colour() {
    // Y = 0.2126 * 0.6 + 0.7152 * 0.5 + 0.0722 * 0.4 = 0.51404; worked by hand.
    let px = patch([0.6, 0.5, 0.4], 4);
    let points = white_balance::box_cloud(&px, 16, 4, 4, W709).unwrap();
    for p in points {
        assert!((p[0] - -0.061_456).abs() < 1e-5, "Cb {}", p[0]);
        assert!((p[1] - 0.054_588).abs() < 1e-5, "Cr {}", p[1]);
    }
}

#[test]
fn clipped_pixels_are_left_out_and_a_mostly_clipped_box_reads_nothing() {
    let mut px = patch([0.5; 3], 8);
    for p in px.chunks_mut(4).take(16) {
        p[..3].copy_from_slice(&[1.0, 1.0, 1.0]);
    }
    let points = white_balance::box_cloud(&px, 32, 8, 8, W709).unwrap();
    assert_eq!(points.len(), 48, "a blown quarter is left out");
    let mut crushed = patch([0.5; 3], 8);
    for p in crushed.chunks_mut(4).take(40) {
        p[..3].copy_from_slice(&[0.0, 0.3, 0.2]);
    }
    assert!(white_balance::box_cloud(&crushed, 32, 8, 8, W709).is_none());
    let nan = patch([f32::NAN, 0.5, 0.5], 4);
    assert!(white_balance::box_cloud(&nan, 16, 4, 4, W709).is_none());
}

#[test]
fn the_cloud_keeps_the_pictures_order_so_a_warm_top_and_cool_bottom_are_not_flipped() {
    let mut px = Vec::new();
    for row in 0..4 {
        for _ in 0..4 {
            let rgb = if row < 2 {
                [0.6, 0.5, 0.4]
            } else {
                [0.4, 0.5, 0.6]
            };
            px.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 1.0]);
        }
    }
    let points = white_balance::box_cloud(&px, 16, 4, 4, W709).unwrap();
    assert!(points[0][1] > 0.0, "the first row is warm: red up");
    assert!(
        points[15][1] < 0.0,
        "the last row is cool: blue up, red down"
    );
}

/// A 600 x 400 picture with the chart across all of it (100 x 100 px cells): grey `n` (19 to 24) is `codes[n - 19]`
/// and every other patch is a saturated colour that must never reach a grey's cloud.
fn chart_picture(codes: [[f32; 3]; 6]) -> (Vec<f32>, Quad) {
    let (w, h) = (600usize, 400usize);
    let mut px = vec![0.0f32; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let index = (y / 100) * 6 + x / 100;
            let rgb = if index >= 18 {
                codes[index - 18]
            } else {
                [0.9, 0.2, 0.1]
            };
            let at = (y * w + x) * 4;
            px[at..at + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 1.0]);
        }
    }
    (px, Quad::from_diagonal([0.0, 0.0], [600.0, 400.0]))
}

#[test]
fn the_greys_windows_make_six_clouds_and_no_colour_patch_is_in_any() {
    let codes = [
        [0.9, 0.9, 0.9],
        [0.7, 0.72, 0.7],
        [0.5, 0.5, 0.5],
        [0.35, 0.35, 0.37],
        [0.2, 0.2, 0.2],
        [0.1, 0.1, 0.1],
    ];
    let (px, quad) = chart_picture(codes);
    let clouds = white_balance::grey_clouds(&px, 600 * 4, [600, 400], [0, 0], &quad, 0.5, W709);
    assert_eq!(clouds.len(), 6);
    for (i, cloud) in clouds.iter().enumerate() {
        let cloud = cloud.as_ref().expect("a cloud for each grey");
        assert_eq!(cloud.number, 19 + i);
        // The middle 50 % of a 100 px patch is 50 x 50 pixels.
        assert_eq!(cloud.points.len(), 2500, "grey {}", cloud.number);
        let c = codes[i].map(f64::from);
        let y = W709[0] * c[0] + W709[1] * c[1] + W709[2] * c[2];
        let (cb, cr) = ((c[2] - y) / 1.8556, (c[0] - y) / 1.5748);
        for p in &cloud.points {
            assert!(
                (p[0] as f64 - cb).abs() < 1e-5 && (p[1] as f64 - cr).abs() < 1e-5,
                "grey {} holds only its own pixels",
                cloud.number
            );
        }
        for k in 0..3 {
            assert!((cloud.mean[k] - c[k]).abs() < 1e-6);
        }
    }
}

#[test]
fn a_grey_whose_window_reaches_off_the_picture_has_no_cloud() {
    let (px, _) = chart_picture([[0.5; 3]; 6]);
    // The chart is pushed down so its bottom row falls below the 400 px picture.
    let quad = Quad::from_diagonal([0.0, 150.0], [600.0, 550.0]);
    let clouds = white_balance::grey_clouds(&px, 600 * 4, [600, 400], [0, 0], &quad, 0.5, W709);
    assert!(clouds.iter().all(Option::is_none));
}

#[test]
fn only_the_greys_are_copied_off_the_gpu() {
    let quad = Quad::from_diagonal([0.0, 0.0], [600.0, 400.0]);
    // The bottom row's windows are the middle 50 % of the last 100 rows: 325 to 375 down, 25 to 575 across.
    assert_eq!(
        white_balance::grey_region(&quad, 0.5, [600, 400]),
        Some([25, 325, 550, 50])
    );
}

#[test]
fn the_box_reading_carries_the_average_colour_of_the_usable_pixels() {
    // Half the box is 0.2 grey, half 0.4, one corner pixel blown (left out): the mean is of the others.
    let mut px = patch([0.2; 3], 4);
    for i in 8..16 {
        px[i * 4..i * 4 + 3].copy_from_slice(&[0.4; 3]);
    }
    px[15 * 4..15 * 4 + 3].copy_from_slice(&[1.0; 3]);
    let reading = white_balance::box_reading(&px, 16, 4, 4, W709).unwrap();
    assert_eq!(reading.points.len(), 15);
    let want = (8.0 * 0.2 + 7.0 * 0.4) / 15.0;
    assert!(
        reading.mean.iter().all(|m| (m - want).abs() < 1e-6),
        "{:?}",
        reading.mean
    );
}

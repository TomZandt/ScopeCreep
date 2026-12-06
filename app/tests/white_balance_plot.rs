//! Where the Vectorscope - White Balance Panel draws its clouds, the tolerance boxes and the hue letters (#335,
//! ADR 0066): pure layout, no GPU. Expected positions are the plot's own arithmetic written out by hand: the plot is a
//! square, Cb to the right and Cr up from its middle, `range` Cb or Cr at its edge.
use scopecreep::style;
use scopecreep::vectorscope_white_balance::{Circle, Cloud, Range, ToleranceBox, layout};

const W709: [f64; 3] = [0.2126, 0.7152, 0.0722];
const AREA: [f32; 4] = [10.0, 10.0, 420.0, 400.0];

fn dot_at(
    l: &scopecreep::vectorscope_white_balance::Layout,
    colour: [f32; 3],
    at: [f32; 2],
) -> bool {
    l.pieces.iter().any(|(r, c)| {
        c[..3] == colour[..]
            && at[0] >= r[0] - 0.01
            && at[0] <= r[0] + r[2] + 0.01
            && at[1] >= r[1] - 0.01
            && at[1] <= r[1] + r[3] + 0.01
    })
}

fn one(points: Vec<[f32; 2]>) -> Cloud {
    Cloud {
        points,
        colour: [0.9, 0.9, 0.9],
    }
}

#[test]
fn a_neutral_cloud_is_on_the_centre_cross() {
    let l = layout(
        AREA,
        1.0,
        Range::new(0.025),
        W709,
        &[one(vec![[0.0, 0.0]; 64])],
        &[],
        None,
    );
    let [cx, cy] = l.plot.centre();
    assert!(dot_at(&l, [0.9, 0.9, 0.9], [cx, cy]));
    // A flat patch is one dot (one solid core), not sixty-four.
    let cores = l
        .pieces
        .iter()
        .filter(|(_, c)| c[..3] == [0.9, 0.9, 0.9] && c[3] == 1.0)
        .count();
    assert_eq!(cores, 1);
}

#[test]
fn a_cast_is_where_the_plots_arithmetic_puts_it_and_cr_is_up() {
    let (cb, cr) = (-0.0125f32, 0.00625f32);
    let l = layout(
        AREA,
        1.0,
        Range::new(0.025),
        W709,
        &[one(vec![[cb, cr]])],
        &[],
        None,
    );
    let [cx, cy] = l.plot.centre();
    let k = l.plot.radius() / 0.025;
    assert!(dot_at(&l, [0.9, 0.9, 0.9], [cx + cb * k, cy - cr * k]));
    // Half the range left and a quarter up.
    assert!((cx + cb * k) < cx - l.plot.radius() * 0.49);
    assert!((cy - cr * k) < cy - l.plot.radius() * 0.24);
}

#[test]
fn the_range_choice_scales_the_plot() {
    let near = layout(
        AREA,
        1.0,
        Range::new(0.025),
        W709,
        &[one(vec![[0.02, 0.0]])],
        &[],
        None,
    );
    let [cx, cy] = near.plot.centre();
    assert!(dot_at(
        &near,
        [0.9, 0.9, 0.9],
        [cx + 0.02 / 0.025 * near.plot.radius(), cy]
    ));
    let wide = layout(
        AREA,
        1.0,
        Range::new(0.1),
        W709,
        &[one(vec![[0.02, 0.0]])],
        &[],
        None,
    );
    assert!(dot_at(
        &wide,
        [0.9, 0.9, 0.9],
        [cx + 0.02 / 0.1 * wide.plot.radius(), cy]
    ));
    let full = layout(
        AREA,
        1.0,
        Range::FULL,
        W709,
        &[one(vec![[0.02, 0.0]])],
        &[],
        None,
    );
    assert!(dot_at(
        &full,
        [0.9, 0.9, 0.9],
        [cx + 0.02 / 0.66 * full.plot.radius(), cy]
    ));
}

#[test]
fn a_pixel_beyond_the_range_is_on_the_edge_in_its_own_direction() {
    let l = layout(
        AREA,
        1.0,
        Range::new(0.025),
        W709,
        &[one(vec![[0.2, 0.0], [0.2, 0.2], [0.0, 0.0]])],
        &[],
        None,
    );
    let [cx, cy] = l.plot.centre();
    let r = l.plot.radius();
    // Right: on the right edge, level with the middle. Up and right: in the top right corner. Not pushed past.
    assert!(dot_at(&l, [0.9, 0.9, 0.9], [cx + r - 3.0, cy]));
    assert!(dot_at(&l, [0.9, 0.9, 0.9], [cx + r - 3.0, cy - r + 3.0]));
    assert!(
        dot_at(&l, [0.9, 0.9, 0.9], [cx, cy]),
        "the pixel inside is where it is"
    );
    for (rect, c) in &l.pieces {
        if c[..3] == [0.9, 0.9, 0.9] {
            assert!(rect[0] + rect[2] <= cx + r + 0.01 && rect[1] >= cy - r - 0.01);
        }
    }
}

#[test]
fn a_cloud_is_thinned_to_a_dot_a_cell_whatever_its_size() {
    let points: Vec<[f32; 2]> = (0..40_000)
        .map(|i| {
            let (a, b) = ((i % 200) as f32 / 200.0, (i / 200) as f32 / 200.0);
            [(a - 0.5) * 0.04, (b - 0.5) * 0.04]
        })
        .collect();
    let l = layout(
        AREA,
        1.0,
        Range::new(0.025),
        W709,
        &[one(points)],
        &[],
        None,
    );
    assert!(
        l.pieces.len() < 8000,
        "a bounded number of rectangles, under what one draw holds"
    );
}

#[test]
fn a_tolerance_box_is_a_square_round_its_target_and_red_when_flagged() {
    let boxes = [
        ToleranceBox {
            target: [0.0, 0.0],
            half: 0.0125,
            flagged: false,
            colour: style::WB_BOX,
        },
        ToleranceBox {
            target: [0.0, 0.0],
            half: 0.00625,
            flagged: true,
            colour: style::WB_BOX,
        },
    ];
    let l = layout(AREA, 1.0, Range::new(0.025), W709, &[], &boxes, None);
    let [cx, cy] = l.plot.centre();
    let r = l.plot.radius();
    // A box's right edge is a thin upright rectangle: the wide box's is half the range out, the narrow one's a
    // quarter. Its colour says whether it is flagged.
    let right_edge = |colour: [f32; 3], x: f32| {
        l.pieces.iter().any(|(rect, c)| {
            c[..3] == colour[..]
                && rect[2] <= 4.0
                && rect[3] > r * 0.4
                && rect[0] <= x
                && x <= rect[0] + rect[2]
                && rect[1] <= cy
                && cy <= rect[1] + rect[3]
        })
    };
    assert!(right_edge(style::WB_BOX, cx + r * 0.5));
    assert!(right_edge(style::STATUS_ERROR, cx + r * 0.25));
    assert!(!right_edge(style::STATUS_ERROR, cx + r * 0.5));
}

#[test]
fn the_six_hue_letters_say_which_way_is_which() {
    let l = layout(AREA, 1.0, Range::new(0.025), W709, &[], &[], None);
    let words: Vec<&str> = l.texts.iter().map(|t| t.text.as_str()).collect();
    assert_eq!(words, ["R", "Y", "G", "C", "M", "B"]);
    let [cx, cy] = l.plot.centre();
    let red = &l.texts[0];
    let blue = &l.texts[5];
    assert!(red.top < cy, "red is up");
    assert!(blue.left + blue.width / 2.0 > cx, "blue is to the right");
}

#[test]
fn nothing_is_drawn_in_a_panel_too_small_for_a_plot() {
    let l = layout(
        [0.0, 0.0, 8.0, 8.0],
        1.0,
        Range::new(0.025),
        W709,
        &[one(vec![[0.0, 0.0]])],
        &[],
        None,
    );
    assert!(l.texts.is_empty());
}

// ---- Smooth clouds and the tolerance circle (#345) ----

/// A deterministic round cloud of `n` points about `centre`, sigma `sigma`, by a golden-angle spiral (no randomness).
fn spiral(n: usize, centre: [f32; 2], sigma: f32) -> Vec<[f32; 2]> {
    (0..n)
        .map(|i| {
            let a = i as f32 * 2.399_963;
            let r = sigma * 1.5 * ((i as f32 + 0.5) / n as f32).sqrt();
            [centre[0] + r * a.cos(), centre[1] + r * a.sin()]
        })
        .collect()
}

#[test]
fn a_cloud_is_small_soft_points_not_large_squares() {
    let l = layout(
        AREA,
        1.0,
        Range::new(0.01),
        W709,
        &[one(spiral(1024, [0.0, 0.0], 0.0015))],
        &[],
        None,
    );
    let mine: Vec<_> = l
        .pieces
        .iter()
        .filter(|(_, c)| c[..3] == [0.9, 0.9, 0.9])
        .collect();
    assert!(mine.len() > 20, "a cloud, not a blob: {}", mine.len());
    // No piece is bigger than a few pixels either way: a dot never reads as a block.
    for (rect, _) in &mine {
        assert!(rect[2] <= 6.0 && rect[3] <= 6.0, "{rect:?}");
    }
    // Soft: a solid core and a fainter halo, so the edge of the cloud fades.
    assert!(mine.iter().any(|(_, c)| c[3] == 1.0));
    assert!(mine.iter().any(|(_, c)| c[3] > 0.0 && c[3] < 0.5));
    // Round: no piece is a square wider than the core dot (the halo is two thin bars crossed).
    let squares = mine
        .iter()
        .filter(|(r, _)| r[2] == r[3] && r[2] > 2.0)
        .count();
    assert_eq!(squares, 0);
}

fn ring_radii(l: &scopecreep::vectorscope_white_balance::Layout, colour: [f32; 3]) -> Vec<f32> {
    let [cx, cy] = l.plot.centre();
    l.pieces
        .iter()
        .filter(|(_, c)| c[..3] == colour[..])
        .map(|(r, _)| ((r[0] + r[2] / 2.0 - cx).powi(2) + (r[1] + r[3] / 2.0 - cy).powi(2)).sqrt())
        .collect()
}

#[test]
fn the_circle_is_at_its_cb_cr_radius_and_follows_the_range() {
    let circle = Circle {
        tolerance: 1.0,
        radius: 0.005,
        inside: true,
    };
    let at = |range: f64| layout(AREA, 1.0, Range::new(range), W709, &[], &[], Some(circle));
    for range in [0.01, 0.02, 0.05] {
        let l = at(range);
        let want = l.plot.radius() * (0.005 / range) as f32;
        let radii = ring_radii(&l, style::accent());
        assert!(radii.len() > 60, "a ring of dots at range {range}");
        assert!(
            radii.iter().all(|r| (r - want).abs() < 1.5),
            "range {range}: want {want}, got {:?}",
            &radii[..3]
        );
        assert_eq!(l.circle, Some(want));
    }
    // A bigger range is a smaller circle: the circle follows the slider.
    assert!(at(0.02).circle.unwrap() < at(0.01).circle.unwrap());
    // With no circle there is none.
    assert_eq!(
        layout(AREA, 1.0, Range::new(0.01), W709, &[], &[], None).circle,
        None
    );
}

#[test]
fn the_circle_is_accent_inside_and_red_outside() {
    let at = |inside| {
        layout(
            AREA,
            1.0,
            Range::new(0.01),
            W709,
            &[],
            &[],
            Some(Circle {
                tolerance: 1.0,
                radius: 0.005,
                inside,
            }),
        )
    };
    assert!(!ring_radii(&at(true), style::accent()).is_empty());
    assert!(ring_radii(&at(true), style::STATUS_ERROR).is_empty());
    assert!(!ring_radii(&at(false), style::STATUS_ERROR).is_empty());
    assert!(ring_radii(&at(false), style::accent()).is_empty());
}

#[test]
fn a_cloud_inside_the_circle_plots_inside_it_and_one_outside_plots_outside() {
    let circle = Some(Circle {
        tolerance: 1.0,
        radius: 0.003,
        inside: true,
    });
    let range = Range::new(0.006);
    let inside = layout(
        AREA,
        1.0,
        range,
        W709,
        &[one(spiral(500, [0.0005, -0.0004], 0.0006))],
        &[],
        circle,
    );
    let outside = layout(
        AREA,
        1.0,
        range,
        W709,
        &[one(spiral(500, [0.0045, 0.0], 0.0006))],
        &[],
        circle,
    );
    let max_out = |l: &scopecreep::vectorscope_white_balance::Layout, outside: bool| {
        let [cx, cy] = l.plot.centre();
        let want = l.circle.unwrap();
        let mut found = false;
        for (r, c) in &l.pieces {
            if c[..3] == [0.9, 0.9, 0.9] && c[3] == 1.0 {
                let d =
                    ((r[0] + r[2] / 2.0 - cx).powi(2) + (r[1] + r[3] / 2.0 - cy).powi(2)).sqrt();
                found |= if outside { d > want } else { d < want };
            }
        }
        found
    };
    let all_inside = |l: &scopecreep::vectorscope_white_balance::Layout| {
        let [cx, cy] = l.plot.centre();
        let want = l.circle.unwrap();
        l.pieces
            .iter()
            .filter(|(_, c)| c[..3] == [0.9, 0.9, 0.9] && c[3] == 1.0)
            .all(|(r, _)| {
                ((r[0] + r[2] / 2.0 - cx).powi(2) + (r[1] + r[3] / 2.0 - cy).powi(2)).sqrt() < want
            })
    };
    assert!(all_inside(&inside), "a grey well within the circle");
    assert!(max_out(&outside, true), "a cast beyond it");
    assert!(!all_inside(&outside));
}

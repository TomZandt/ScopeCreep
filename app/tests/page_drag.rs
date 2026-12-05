//! Dragging a page tab along the Page bar (#336) at the pure UI seam: a press without enough movement is a click,
//! the drop slot is read from the pointer, the marker sits in the gap it names, a tab dropped where it was changes
//! nothing, the bar with more tabs than room drags among the tabs in sight; and the Layout menu's Move page entries.
use scopecreep::commands::{Command, Hotkeys};
use scopecreep::components::{MenuEntry, MenuItem};
use scopecreep::menu_bar::{self, LayoutMode, MenuAction, layout_menu_with_undo};
use scopecreep::page_bar::{PageBar, PageDrag};
use scopecreep::pages::slot_to_index;
use scopecreep::style;

fn bar(n: usize, current: usize) -> PageBar {
    PageBar {
        names: (1..=n).map(|i| format!("Page {i}")).collect(),
        current,
        rename: None,
    }
}

fn centre(r: [f32; 4]) -> [f32; 2] {
    [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
}

const TOP: f32 = 56.0;
const WIDTH: f32 = 1280.0;

#[test]
fn a_press_that_barely_moves_is_a_click_and_never_reorders() {
    for scale in [1.0, 2.0] {
        let b = bar(4, 0);
        let l = b.layout(TOP * scale, WIDTH * scale, scale);
        let start = centre(l.tabs[1].1);
        let mut drag = PageDrag::new(1, start);
        assert!(!drag.is_live());
        // A twitch under the threshold, even right across a neighbouring tab's middle.
        let twitch = [start[0] + style::SPACE_DRAG_START * scale * 0.5, start[1]];
        drag.moved(twitch, scale);
        assert!(!drag.is_live());
        assert_eq!(
            drag.release(&b, TOP * scale, WIDTH * scale, twitch, scale),
            None
        );
    }
}

#[test]
fn moving_past_the_threshold_makes_it_a_drag_and_it_stays_one() {
    let b = bar(4, 0);
    let l = b.layout(TOP, WIDTH, 1.0);
    let start = centre(l.tabs[0].1);
    let mut drag = PageDrag::new(0, start);
    drag.moved([start[0] + style::SPACE_DRAG_START + 1.0, start[1]], 1.0);
    assert!(drag.is_live());
    drag.moved(start, 1.0);
    assert!(drag.is_live(), "back where it started is still a drag");
}

#[test]
fn the_slot_is_the_gap_the_pointer_is_nearest_to_and_a_drop_there_is_the_final_place() {
    let b = bar(4, 0);
    let l = b.layout(TOP, WIDTH, 1.0);
    let tab = |i: usize| l.tabs[i].1;
    // Left of everything: slot 0. On the left half of tab 2: before it. On its right half: after it.
    assert_eq!(b.drop_slot(TOP, WIDTH, 0.0, 1.0), 0);
    assert_eq!(b.drop_slot(TOP, WIDTH, tab(2)[0] + 1.0, 1.0), 2);
    assert_eq!(b.drop_slot(TOP, WIDTH, tab(2)[0] + tab(2)[2] - 1.0, 1.0), 3);
    assert_eq!(
        b.drop_slot(TOP, WIDTH, tab(3)[0] + tab(3)[2] + 40.0, 1.0),
        4
    );
    // Page 0 dragged to just before page 3 ends at index 2; dragged to the far end, at 3.
    assert_eq!(slot_to_index(0, 3), 2);
    assert_eq!(slot_to_index(0, 4), 3);
    // Page 3 dragged to the front goes to 0; to just before itself or after itself it stays.
    assert_eq!(slot_to_index(3, 0), 0);
    assert_eq!(slot_to_index(3, 3), 3);
    assert_eq!(slot_to_index(3, 4), 3);
    assert_eq!(slot_to_index(1, 1), 1);
    assert_eq!(slot_to_index(1, 2), 1);
}

#[test]
fn a_live_drag_released_over_another_place_says_where_and_over_its_own_says_nothing() {
    let b = bar(4, 0);
    let l = b.layout(TOP, WIDTH, 1.0);
    let start = centre(l.tabs[0].1);
    let mut drag = PageDrag::new(0, start);
    let far = [l.tabs[3].1[0] + l.tabs[3].1[2] - 1.0, start[1]];
    drag.moved(far, 1.0);
    assert_eq!(drag.release(&b, TOP, WIDTH, far, 1.0), Some(3));
    // Dragged out and back to its own tab: no change, no save.
    let mut again = PageDrag::new(0, start);
    again.moved(far, 1.0);
    assert_eq!(again.release(&b, TOP, WIDTH, start, 1.0), None);
    // A drop at the pointer's x whatever its y (the pointer may wander off the bar).
    let mut off = PageDrag::new(0, start);
    off.moved([far[0], far[1] + 300.0], 1.0);
    assert_eq!(
        off.release(&b, TOP, WIDTH, [far[0], far[1] + 300.0], 1.0),
        Some(3)
    );
}

#[test]
fn the_marker_stands_in_the_gap_of_its_slot_in_the_bar_and_is_drawn_in_the_accent() {
    for scale in [1.0, 2.0] {
        let b = bar(4, 0);
        let l = b.layout(TOP * scale, WIDTH * scale, scale);
        let m = b.marker(TOP * scale, WIDTH * scale, 2, scale);
        let (left, right) = (l.tabs[1].1, l.tabs[2].1);
        assert!(m[0] >= left[0] + left[2] - 0.01 && m[0] + m[2] <= right[0] + 0.01);
        assert!(m[2] > 0.0 && m[3] >= left[3] - 0.01, "as tall as a tab");
        let end = b.marker(TOP * scale, WIDTH * scale, 4, scale);
        let last = l.tabs[3].1;
        assert!(end[0] >= last[0] + last[2] - 0.01, "after the last tab");
        let first = b.marker(TOP * scale, WIDTH * scale, 0, scale);
        assert!(
            first[0] + first[2] <= l.tabs[0].1[0] + 0.01,
            "before the first"
        );
        let prims = b.draw_marker(TOP * scale, WIDTH * scale, 2, scale);
        assert!(prims.contains(&scopecreep::components::rect(m, style::accent())));
    }
}

#[test]
fn with_more_tabs_than_room_a_drag_works_among_the_tabs_in_sight() {
    let b = bar(9, 8);
    let l = b.layout(TOP, 700.0, 1.0);
    let first = l.tabs.first().unwrap().0;
    assert!(
        first > 0,
        "the bar scrolled to keep the current tab in sight"
    );
    let last = l.tabs.last().unwrap().0;
    // Left of the first tab in sight: the first slot in sight (not an unseen one); right of the last: after it.
    assert_eq!(b.drop_slot(TOP, 700.0, 0.0, 1.0), first);
    assert_eq!(b.drop_slot(TOP, 700.0, 10_000.0, 1.0), last + 1);
    let m = b.marker(TOP, 700.0, first, 1.0);
    assert!(m[0] >= 0.0 && m[0] + m[2] <= 700.0);
}

fn item(menu: &menu_bar::Menu, label: &str) -> (usize, MenuItem) {
    menu.drop
        .entries
        .iter()
        .enumerate()
        .find_map(|(i, e)| match e {
            MenuEntry::Item(it) if it.label == label => Some((i, it.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {label} in the menu"))
}

fn pages(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn the_layout_menu_has_move_page_left_and_right_greyed_at_the_ends() {
    let hk = Hotkeys::default();
    let names = pages(&["A", "B", "C"]);
    for (current, left, right) in [(0, false, true), (1, true, true), (2, true, false)] {
        let menu = layout_menu_with_undo(&names, current, &hk, LayoutMode::Show, true);
        let (i, l) = item(&menu, "Move page left");
        assert_eq!(l.enabled, left, "left at {current}");
        if left {
            assert_eq!(menu.action(i), Some(MenuAction::Run(Command::MovePageLeft)));
        }
        let (i, r) = item(&menu, "Move page right");
        assert_eq!(r.enabled, right, "right at {current}");
        if right {
            assert_eq!(
                menu.action(i),
                Some(MenuAction::Run(Command::MovePageRight))
            );
        }
        assert_eq!(l.hotkey, hk.get(Command::MovePageLeft).unwrap().to_string());
    }
    let one = layout_menu_with_undo(&pages(&["Only"]), 0, &hk, LayoutMode::Show, true);
    assert!(!item(&one, "Move page left").1.enabled);
    assert!(!item(&one, "Move page right").1.enabled);
}

//! Reordering pages at the pure seam (#336, ADR 0041 addendum): the move as a tested function, the current page
//! following it, Move page left and right stopping at the ends, the order saved with the pages (an old file loads
//! as it did, a corrupt order falls back to the saved sequence), and a restart handing every page the Panels it had.
use scopecreep::layout_tree::LayoutTree;
use scopecreep::pages::{Pages, after_move, reorder};

const NAMES: [&str; 7] = [
    "Channel Viewer",
    "Waveform",
    "False Colour - Arri",
    "Vectorscope",
    "Saturation",
    "Skin Tone",
    "False Colour - Stops",
];

fn default_tree() -> LayoutTree {
    LayoutTree::default_for(&NAMES)
}

fn arranged() -> LayoutTree {
    let mut tree = default_tree();
    tree.swap(0, 1);
    tree
}

fn names(pages: &Pages) -> Vec<String> {
    (0..pages.len())
        .map(|i| pages.name(i).unwrap().to_string())
        .collect()
}

fn labelled(n: usize) -> Pages {
    let mut pages = Pages::new(default_tree());
    for i in 1..n {
        pages.new_empty(7);
        pages.rename(i, &format!("P{}", i + 1));
    }
    pages.rename(0, "P1");
    pages
}

#[test]
fn a_list_is_reordered_by_taking_one_item_out_and_putting_it_at_its_final_index() {
    let mut v = vec!['a', 'b', 'c', 'd'];
    reorder(&mut v, 0, 2);
    assert_eq!(v, ['b', 'c', 'a', 'd']);
    reorder(&mut v, 3, 0);
    assert_eq!(v, ['d', 'b', 'c', 'a']);
    reorder(&mut v, 1, 1);
    assert_eq!(v, ['d', 'b', 'c', 'a'], "to itself is nothing");
    reorder(&mut v, 1, 9);
    assert_eq!(v, ['d', 'b', 'c', 'a'], "past the end is nothing");
}

#[test]
fn the_current_page_follows_a_move_whichever_page_moves() {
    assert_eq!(after_move(1, 1, 3), 3, "the current page itself moves");
    assert_eq!(after_move(2, 0, 3), 1, "a page leaves from before it");
    assert_eq!(after_move(1, 3, 0), 2, "a page arrives before it");
    assert_eq!(after_move(0, 2, 3), 0);
    assert_eq!(after_move(4, 1, 3), 4);
}

#[test]
fn moving_a_page_reorders_the_names_and_the_numbers_are_positions() {
    let mut pages = labelled(4);
    pages.go(2);
    assert!(pages.move_page(0, 3));
    assert_eq!(names(&pages), ["P2", "P3", "P4", "P1"]);
    assert_eq!(pages.current(), 1);
    assert_eq!(pages.name(pages.current()), Some("P3"), "still shown");
    assert!(!pages.move_page(2, 2), "nothing to do");
    assert!(!pages.move_page(0, 9), "no such place");
    assert!(!pages.move_page(9, 0), "no such page");
    assert_eq!(names(&pages), ["P2", "P3", "P4", "P1"]);
}

#[test]
fn a_moved_page_keeps_its_layout_and_undo() {
    let mut pages = Pages::new(arranged());
    pages.new_with(default_tree());
    pages.go(0);
    pages.change(|t| t.swap(2, 3));
    let edited = pages.tree().clone();
    assert!(pages.can_undo());
    assert!(pages.move_page(0, 1));
    pages.go(1);
    assert_eq!(*pages.tree(), edited);
    assert!(pages.can_undo(), "its own undo went with it");
    pages.go(0);
    assert_eq!(*pages.tree(), default_tree());
    assert!(!pages.can_undo());
}

#[test]
fn move_left_and_right_step_the_current_page_and_stop_at_the_ends() {
    let mut pages = labelled(3);
    pages.go(0);
    assert!(!pages.can_move_left(), "the first page has nowhere left");
    assert!(pages.can_move_right());
    assert!(!pages.move_current_left());
    assert!(pages.move_current_right());
    assert_eq!(names(&pages), ["P2", "P1", "P3"]);
    assert_eq!(pages.current(), 1);
    assert!(pages.move_current_right());
    assert_eq!(names(&pages), ["P2", "P3", "P1"]);
    assert!(!pages.can_move_right());
    assert!(!pages.move_current_right());
    assert!(pages.move_current_left());
    assert_eq!(names(&pages), ["P2", "P1", "P3"]);
}

#[test]
fn with_one_page_there_is_nothing_to_move() {
    let mut pages = labelled(1);
    assert!(!pages.can_move_left() && !pages.can_move_right());
    assert!(!pages.move_current_left() && !pages.move_current_right());
    assert!(!pages.move_page(0, 0));
}

#[test]
fn the_order_is_remembered_and_the_shown_page_stays_the_shown_page() {
    let mut pages = labelled(4);
    pages.go(3);
    pages.move_page(3, 0);
    pages.move_page(1, 2);
    let want = names(&pages);
    let back = Pages::from_text(&NAMES, &pages.to_text(&NAMES)).expect("readable");
    assert_eq!(names(&back), want);
    assert_eq!(back.name(back.current()), Some("P4"));
}

#[test]
fn a_set_of_pages_never_moved_saves_no_order_and_an_old_file_loads_as_it_always_did() {
    let pages = labelled(3);
    assert!(!pages.to_text(&NAMES).contains("order"));
    let good = arranged().to_text(&NAMES);
    let text = format!("pages 1\ncurrent 2\npage One\n{good}page Two\n{good}");
    let pages = Pages::from_text(&NAMES, &text).unwrap();
    assert_eq!(names(&pages), ["One", "Two"]);
    assert_eq!(pages.current(), 1);
}

#[test]
fn a_corrupt_order_falls_back_to_the_saved_sequence() {
    let mut pages = labelled(3);
    pages.move_page(0, 2);
    let text = pages.to_text(&NAMES);
    let good = Pages::from_text(&NAMES, &text).unwrap();
    assert_eq!(names(&good), ["P2", "P3", "P1"]);
    let order_line = text
        .lines()
        .find(|l| l.starts_with("order"))
        .expect("a moved set saves its order")
        .to_string();
    for bad in [
        "order 1 1 2",
        "order 1 2",
        "order 1 2 3 4",
        "order 0 1 2",
        "order a b c",
        "order",
        "order 9 8 7",
    ] {
        let broken = text.replace(&order_line, bad);
        let back = Pages::from_text(&NAMES, &broken).expect("still pages");
        assert_eq!(names(&back), ["P1", "P2", "P3"], "{bad}");
    }
}

#[test]
fn a_page_that_cannot_be_read_is_dropped_from_a_saved_order_too() {
    let good = arranged().to_text(&NAMES);
    let text = format!(
        "pages 1\ncurrent 1\norder 3 2 1\npage One\n{good}page Two\nrubbish\npage Three\n{good}"
    );
    let pages = Pages::from_text(&NAMES, &text).unwrap();
    assert_eq!(names(&pages), ["Three", "One"]);
    assert_eq!(pages.name(pages.current()), Some("One"));
}

#[test]
fn reordering_does_not_swap_the_panels_a_restart_gives_each_page() {
    // Two Channel Viewers (Panels 0 and 2) and a Waveform (1). Page A holds the first instances, page B the second
    // Channel Viewer. With B moved first, a restart must not hand B the first instance (and with it A's settings).
    let display = ["Channel Viewer", "Waveform", "Channel Viewer"];
    let keys = ["Channel Viewer", "Waveform", "Channel Viewer 2"];
    let a = LayoutTree::default_for(&["Channel Viewer", "Waveform"]);
    let mut b = LayoutTree::default_for(&["Channel Viewer"]);
    b.remap(|_| 2);
    let mut pages = Pages::new(a.clone());
    pages.new_with(b.clone());
    pages.rename(0, "A");
    pages.rename(1, "B");
    assert!(pages.move_page(1, 0));
    let mut back = Pages::from_text(&keys, &pages.to_text(&keys)).unwrap();
    back.own_instances(&display, |_| panic!("no new instance is needed"));
    assert_eq!(names(&back), ["B", "A"]);
    assert_eq!(*back.tree(), b, "B still holds the second Channel Viewer");
    back.go(1);
    assert_eq!(*back.tree(), a);
}

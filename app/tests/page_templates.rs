//! The All Panels page at the pure layout seam (#215, spec #196, ADR 0041; the only built-in page left, #341): it
//! holds every display of the registry, arranged by Auto layout for the footage's aspect and fitting every minimum;
//! a page made from it is named after it, renamable, independent of the other pages and remembered like any page.
use scopecreep::auto_layout::{self, Item};
use scopecreep::layout_tree::LayoutTree;
use scopecreep::page_templates::{ALL_PANELS, all_panels_displays, all_panels_tree};
use scopecreep::pages::Pages;
use scopecreep::panel_grid::{min_panel_size, shown};

const NAMES: [&str; 7] = [
    "Channel Viewer",
    "Waveform",
    "False Colour - Arri",
    "Vectorscope",
    "Saturation",
    "Skin Tone",
    "False Colour - Stops",
];
/// Every display the Window registers (`DisplaySet::standard`), in registry order: eleven now, more later.
const REGISTRY: [&str; 11] = [
    "Channel Viewer",
    "Waveform",
    "Gamut Warning",
    "Neutrals",
    "False Colour - Arri",
    "Vectorscope",
    "Vectorscope - White Balance",
    "Saturation",
    "Skin Tone",
    "False Colour - Stops",
    "Chromaticity",
];
const GAP: f32 = 8.0;
const WINDOW: [f32; 4] = [0.0, 0.0, 1424.0, 738.0];

fn items() -> Vec<Item> {
    NAMES.iter().map(|n| auto_layout::item_of(n)).collect()
}

fn built(aspect: f32, area: [f32; 4], scale: f32) -> LayoutTree {
    let panels: Vec<usize> = (0..NAMES.len()).collect();
    all_panels_tree(&panels, &items(), aspect, area, GAP * scale, scale)
}

#[test]
fn the_all_panels_page_is_called_all_panels_and_never_says_how_many() {
    assert_eq!(ALL_PANELS, "All Panels");
    assert!(!ALL_PANELS.chars().any(|c| c.is_ascii_digit()));
}

#[test]
fn the_all_panels_page_adds_every_display_of_the_registry_whatever_their_number() {
    // Today's ten, each once, in registry order.
    assert_eq!(all_panels_displays(&REGISTRY), REGISTRY.to_vec());
    // A display added to the registry later is on the page with no change here.
    let mut more = REGISTRY.to_vec();
    more.push("Parade");
    assert_eq!(all_panels_displays(&more), more);
    // Further instances of a display ("Vectorscope 2") are the same display: it is on the page once.
    let twice = [REGISTRY.to_vec(), vec!["Vectorscope", "Waveform"]].concat();
    assert_eq!(all_panels_displays(&twice), REGISTRY.to_vec());
}

#[test]
fn the_all_panels_page_holds_every_panel_and_each_fits_its_minimum() {
    for scale in [1.0, 2.0] {
        let area = [0.0, 0.0, WINDOW[2] * scale, WINDOW[3] * scale];
        for aspect in [16.0 / 9.0, 2.39, 9.0 / 16.0] {
            let tree = built(aspect, area, scale);
            let mut held = tree.panels();
            held.sort_unstable();
            assert_eq!(held, (0..NAMES.len()).collect::<Vec<_>>());
            let min = min_panel_size(scale);
            let cells = tree.cells(area, GAP * scale);
            for p in 0..NAMES.len() {
                assert!(shown(cells[p]));
                assert!(
                    cells[p][2] >= min[0] - 0.01 && cells[p][3] >= min[1] - 0.01,
                    "at {aspect}, {scale}x: Panel {p} fits"
                );
            }
        }
    }
}

#[test]
fn the_all_panels_page_is_arranged_by_auto_layout_for_the_aspect() {
    let wide = built(16.0 / 9.0, WINDOW, 1.0);
    let tall = built(9.0 / 16.0, WINDOW, 1.0);
    assert_ne!(wide, tall, "the arrangement follows the footage");
}

#[test]
fn a_window_too_small_for_the_all_panels_page_still_gets_a_page_holding_every_panel() {
    let tiny = [0.0, 0.0, 300.0, 200.0];
    let tree = built(16.0 / 9.0, tiny, 1.0);
    assert_eq!(tree.len(), 7);
}

#[test]
fn the_all_panels_page_holds_all_eleven_arranged_to_fit_their_minimums() {
    let items: Vec<Item> = REGISTRY.iter().map(|n| auto_layout::item_of(n)).collect();
    let panels: Vec<usize> = (0..REGISTRY.len()).collect();
    let area = [0.0, 0.0, 2400.0, 1300.0];
    let tree = all_panels_tree(&panels, &items, 16.0 / 9.0, area, GAP, 1.0);
    let mut held = tree.panels();
    held.sort_unstable();
    assert_eq!(held, panels);
}

#[test]
fn an_all_panels_page_is_named_after_it_renamable_and_independent() {
    let mut pages = Pages::new(LayoutTree::default_for(&NAMES));
    let tree = built(16.0 / 9.0, WINDOW, 1.0);
    assert!(pages.new_named(ALL_PANELS, tree.clone()));
    assert_eq!(pages.name(1), Some("All Panels"));
    assert_eq!(pages.current(), 1);
    assert!(pages.rename(1, "Everything"));
    assert_eq!(pages.name(1), Some("Everything"));
    // Its own tree: changing it leaves Default alone, and the other way round.
    pages.change(|g| g.swap(0, 1));
    let changed = pages.tree().clone();
    assert_ne!(changed, tree);
    pages.go(0);
    assert_eq!(*pages.tree(), LayoutTree::default_for(&NAMES));
    // Remembered like any page.
    let text = pages.to_text(&NAMES);
    let mut again = Pages::from_text(&NAMES, &text).expect("reads");
    assert_eq!(again.name(1), Some("Everything"));
    again.go(1);
    assert_eq!(*again.tree(), changed);
}

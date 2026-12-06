//! The start-up choice of pages and Panel settings at the pure pages seam (#347, spec #346, ADR 0041): a readable
//! saved pages file, else the migration of the old panel grid and named layouts, else one page holding the default
//! layout; the saved Panel settings come through.
use scopecreep::layout_tree::LayoutTree;
use scopecreep::layouts::Layouts;
use scopecreep::pages::{Pages, Saved, start_up};
use scopecreep::settings::PanelSettings;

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

/// The default layout with two Panels swapped: an arrangement that is not the default.
fn arranged() -> LayoutTree {
    let mut tree = default_tree();
    tree.swap(0, 1);
    tree
}

fn names(pages: &Pages) -> Vec<String> {
    pages.names()
}

/// Old named layouts: "Look" in slot 1 holding the arrangement.
fn old_layouts() -> String {
    let mut layouts = Layouts::default();
    layouts.save(1, &arranged(), &NAMES);
    layouts.rename(1, "Look");
    layouts.to_text()
}

#[test]
fn with_no_files_there_is_one_page_holding_the_default_layout() {
    let (pages, settings) = start_up(&Saved::default(), &NAMES);
    assert_eq!(names(&pages), ["Main"]);
    assert_eq!(pages.current(), 0);
    assert_eq!(*pages.tree(), default_tree());
    assert_eq!(settings, PanelSettings::default());
}

#[test]
fn a_saved_pages_file_is_used_and_the_old_layout_files_are_not() {
    let mut saved_pages = Pages::new(arranged());
    saved_pages.new_empty(7);
    saved_pages.rename(1, "Pictures");
    let pages_text = saved_pages.to_text(&NAMES);
    let layouts_text = old_layouts();
    let grid_text = default_tree().to_text(&NAMES);
    let saved = Saved {
        pages: Some(&pages_text),
        layouts: Some(&layouts_text),
        grid: Some(&grid_text),
        settings: None,
    };
    let (pages, _) = start_up(&saved, &NAMES);
    assert_eq!(names(&pages), ["Main", "Pictures"]);
    assert_eq!(pages.current(), 1, "the saved current page is shown");
}

#[test]
fn with_only_old_layout_files_the_grid_and_named_layouts_are_migrated() {
    let layouts_text = old_layouts();
    let grid_text = arranged().to_text(&NAMES);
    let saved = Saved {
        layouts: Some(&layouts_text),
        grid: Some(&grid_text),
        ..Saved::default()
    };
    let (mut pages, _) = start_up(&saved, &NAMES);
    assert_eq!(names(&pages), ["Main", "Look"]);
    assert_eq!(pages.current(), 0);
    assert_eq!(*pages.tree(), arranged(), "Main holds the old panel grid");
    pages.go(1);
    assert_eq!(*pages.tree(), arranged());
}

#[test]
fn named_layouts_without_a_panel_grid_follow_a_first_page_holding_the_default_layout() {
    let layouts_text = old_layouts();
    let saved = Saved {
        layouts: Some(&layouts_text),
        ..Saved::default()
    };
    let (pages, _) = start_up(&saved, &NAMES);
    assert_eq!(names(&pages), ["Main", "Look"]);
    assert_eq!(*pages.tree(), default_tree());
}

#[test]
fn a_saved_pages_file_that_cannot_be_read_falls_back_to_the_migration() {
    let grid_text = arranged().to_text(&NAMES);
    let saved = Saved {
        pages: Some("rubbish"),
        grid: Some(&grid_text),
        ..Saved::default()
    };
    let (pages, _) = start_up(&saved, &NAMES);
    assert_eq!(names(&pages), ["Main"]);
    assert_eq!(*pages.tree(), arranged());
}

#[test]
fn saved_panel_settings_come_through() {
    let mut chosen = PanelSettings::default();
    chosen.set("Waveform", "mode", "RGB parade");
    let settings_text = chosen.to_text();
    let pages_text = Pages::new(arranged()).to_text(&NAMES);
    for pages in [None, Some(pages_text.as_str())] {
        let saved = Saved {
            pages,
            settings: Some(&settings_text),
            ..Saved::default()
        };
        let (_, settings) = start_up(&saved, &NAMES);
        assert_eq!(settings, chosen);
    }
}

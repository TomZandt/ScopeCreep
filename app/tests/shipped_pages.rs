//! The shipped pages at the pure pages seam (#348, spec #346, ADR 0041 addendum): with no files the app starts on the
//! product owner's seven pages, each holding its Panels with its Chart mode, Link and Panel settings, page 1 shown.
use scopecreep::layout_tree::LayoutTree;
use scopecreep::pages::{self, Pages, SHIPPED_PAGES, Saved, start_up};
use scopecreep::settings::PanelSettings;

/// Every display the Window has, by name, in no particular order.
const DISPLAYS: [&str; 11] = [
    "Channel Viewer",
    "Waveform",
    "False Colour - Arri",
    "Vectorscope",
    "Saturation",
    "Skin Tone",
    "False Colour - Stops",
    "Gamut Warning",
    "Neutrals",
    "Chromaticity",
    "Vectorscope - White Balance",
];

/// The Panels' keys once the further instances that `saved` asks for are made, as the app makes them at start-up.
fn keys_for(saved: &Saved) -> Vec<String> {
    let mut keys: Vec<String> = DISPLAYS.iter().map(|d| d.to_string()).collect();
    for (_, key, _) in pages::wanted_copies(&pages::copies_to_make(saved, &DISPLAYS)) {
        keys.push(key);
    }
    keys
}

/// The pages a fresh start shows, after the app's start-up steps: the further instances the shipped pages name are
/// made first, then every page owns its Panels. Each page's name and its Panels' keys, in tab order, and the settings.
fn fresh_start() -> (Pages, Vec<(String, Vec<String>)>, PanelSettings) {
    let keys = keys_for(&Saved::default());
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (mut pages, settings) = start_up(&Saved::default(), &key_refs);
    let display_of = |key: &str| {
        DISPLAYS
            .iter()
            .find(|d| key == **d || is_instance_of(key, d))
            .unwrap()
            .to_string()
    };
    let names: Vec<String> = keys.iter().map(|k| display_of(k)).collect();
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut made = keys.clone();
    pages.own_instances(&name_refs, |name| {
        made.push(format!("{name} new"));
        made.len() - 1
    });
    let held = pages
        .names()
        .into_iter()
        .zip(pages.scopes())
        .map(|(name, (_, panels))| {
            let mut on_page: Vec<String> = panels.iter().map(|p| made[*p].clone()).collect();
            on_page.sort();
            (name, on_page)
        })
        .collect();
    (pages, held, settings)
}

/// Whether `key` is a further instance of `display` ("Vectorscope 2" of the Vectorscope, not its White Balance).
fn is_instance_of(key: &str, display: &str) -> bool {
    key.strip_prefix(display)
        .and_then(|n| n.strip_prefix(' '))
        .is_some_and(|n| n.parse::<usize>().is_ok())
}

fn chosen(settings: &PanelSettings, key: &str, setting: &str) -> Option<String> {
    settings
        .chosen()
        .into_iter()
        .find(|(panel, _)| panel == key)
        .and_then(|(_, own)| own.into_iter().find(|(k, _)| k == setting))
        .map(|(_, v)| v)
}

fn sorted(keys: &[&str]) -> Vec<String> {
    let mut keys: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    keys.sort();
    keys
}

#[test]
fn with_no_files_the_seven_shipped_pages_are_shown_in_order_from_page_one() {
    let (pages, held, _) = fresh_start();
    assert_eq!(
        pages.names(),
        [
            "Default",
            "Channel Viewer",
            "Colour Chart",
            "Exposure",
            "White Balance",
            "Skin Tone",
            "Warnings"
        ]
    );
    assert_eq!(pages.current(), 0, "page 1 is shown");
    let expected: [&[&str]; 7] = [
        &[
            "Channel Viewer",
            "Vectorscope",
            "Saturation",
            "Waveform",
            "False Colour - Stops",
            "False Colour - Arri",
            "Skin Tone",
        ],
        &["Channel Viewer 2"],
        &["Channel Viewer 3", "Waveform 2", "Vectorscope 2"],
        &[
            "Channel Viewer 4",
            "False Colour - Stops 2",
            "Waveform 3",
            "False Colour - Arri 2",
        ],
        &[
            "Channel Viewer 5",
            "Vectorscope - White Balance",
            "Waveform 4",
            "Vectorscope 3",
        ],
        &[
            "Channel Viewer 6",
            "Vectorscope 4",
            "Saturation 2",
            "Skin Tone 2",
        ],
        &["Neutrals", "Gamut Warning", "Chromaticity"],
    ];
    for ((page, on_page), want) in held.iter().zip(expected) {
        assert_eq!(*on_page, sorted(want), "the Panels of {page}");
    }
}

#[test]
fn with_no_files_chart_is_on_only_for_the_channel_viewer_and_colour_chart_pages_and_link_everywhere()
 {
    let (_, held, settings) = fresh_start();
    for (page, keys) in &held {
        let chart = keys
            .iter()
            .any(|k| chosen(&settings, k, "chart").as_deref() == Some("on"));
        let want = page == "Channel Viewer" || page == "Colour Chart";
        assert_eq!(chart, want, "Chart mode on {page}");
        assert!(
            scopecreep::zoom::page_link_remembered(&settings, keys),
            "Link on {page}"
        );
    }
}

#[test]
fn with_no_files_each_page_has_the_owners_panel_settings_and_nothing_else() {
    let (_, held, settings) = fresh_start();
    let on = |page: &str, display: &str| -> String {
        held.iter()
            .find(|(p, _)| p == page)
            .and_then(|(_, keys)| {
                keys.iter()
                    .find(|k| k.as_str() == display || is_instance_of(k, display))
            })
            .unwrap()
            .clone()
    };
    let exposure_viewer = on("Exposure", "Channel Viewer");
    assert_eq!(
        chosen(&settings, &exposure_viewer, "channel").as_deref(),
        Some("luma")
    );
    let skin_scope = on("Skin Tone", "Vectorscope");
    assert_eq!(
        chosen(&settings, &skin_scope, "skin-line").as_deref(),
        Some("on")
    );
    let balance_waveform = on("White Balance", "Waveform");
    assert_eq!(
        chosen(&settings, &balance_waveform, "channels").as_deref(),
        Some("rgb")
    );
    let chart_scope = on("Colour Chart", "Vectorscope");
    assert_eq!(
        chosen(&settings, &chart_scope, "chart-edition").as_deref(),
        Some("legacy")
    );
    assert_eq!(
        chosen(&settings, "Vectorscope - White Balance", "wb-range").as_deref(),
        Some("close")
    );
    // Every setting belongs to a Panel a page holds, and no loupe position is carried over.
    let all: Vec<&String> = held.iter().flat_map(|(_, keys)| keys).collect();
    for (panel, _) in settings.chosen() {
        assert!(all.contains(&&panel), "{panel} is on a page");
    }
    for key in &all {
        assert!(
            settings
                .state_of(key, &["loupe_x", "loupe_y", "link"])
                .is_empty(),
            "{key} remembers nothing"
        );
    }
}

#[test]
fn the_default_layout_is_the_default_pages_tree() {
    let (pages, _, _) = fresh_start();
    let firsts: Vec<&str> = DISPLAYS.to_vec();
    let default_page = Pages::from_text(&firsts, SHIPPED_PAGES).unwrap();
    assert_eq!(LayoutTree::default_for(&firsts), *default_page.tree());
    assert_eq!(pages.name(0), Some(pages::DEFAULT_PAGE));
}

#[test]
fn a_saved_pages_file_is_used_and_the_shipped_pages_are_not() {
    let names: Vec<&str> = DISPLAYS.to_vec();
    let mut mine = Pages::new(LayoutTree::default_for(&names));
    mine.rename(0, "Grade");
    let text = mine.to_text(&names);
    let saved = Saved {
        pages: Some(&text),
        ..Saved::default()
    };
    let (pages, settings) = start_up(&saved, &names);
    assert_eq!(pages.names(), ["Grade"]);
    assert_eq!(settings, PanelSettings::default());
    assert_eq!(
        pages::copies_to_make(&saved, &names),
        [text.as_str()],
        "no shipped copies are made"
    );
}

#[test]
fn with_only_old_layout_files_the_migration_runs_and_its_first_page_is_default() {
    let names: Vec<&str> = DISPLAYS.to_vec();
    let mut layouts = scopecreep::layouts::Layouts::default();
    layouts.save(0, &LayoutTree::default_for(&names), &names);
    layouts.rename(0, "Look");
    let text = layouts.to_text();
    let saved = Saved {
        layouts: Some(&text),
        ..Saved::default()
    };
    let (pages, _) = start_up(&saved, &names);
    assert_eq!(pages.names(), ["Default", "Look"]);
    assert!(!pages::copies_to_make(&saved, &names).contains(&SHIPPED_PAGES));
}

#[test]
fn a_pages_file_of_another_version_with_no_old_files_starts_on_the_shipped_pages() {
    let saved = Saved {
        pages: Some("rubbish"),
        ..Saved::default()
    };
    let keys = keys_for(&saved);
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (pages, _) = start_up(&saved, &keys);
    assert_eq!(pages.name(0), Some("Default"));
    assert_eq!(pages.name(6), Some("Warnings"));
}

#[test]
fn a_pages_file_of_this_version_with_no_readable_page_starts_on_all_the_shipped_pages_and_their_copies()
 {
    let saved = Saved {
        pages: Some("pages 1\ncurrent 1\npage Grade\nnot a layout\n"),
        ..Saved::default()
    };
    let keys = keys_for(&saved);
    let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (pages, _) = start_up(&saved, &keys);
    assert_eq!(
        pages.to_text(&keys),
        SHIPPED_PAGES,
        "every shipped page, each with the further instances it names"
    );
}

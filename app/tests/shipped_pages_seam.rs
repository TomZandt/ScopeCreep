//! The shipped pages against the real display set (#348, spec #346): loading the shipped files drops nothing, so a
//! display or setting renamed in the app breaks this test, not a new user's first run. Needs a GPU.
mod common;
use common::{Rig, TARGET};
use scopecreep::display::DisplaySet;
use scopecreep::pages::{self, SHIPPED_PAGES, SHIPPED_SETTINGS, Saved, start_up};

#[test]
fn loading_the_shipped_files_drops_nothing() {
    let rig = Rig::new("shipped_pages");
    let set = DisplaySet::standard(&rig.device, &rig.queue, TARGET, false);
    let fresh = Saved::default();
    pages::recreate_saved_copies(&set, &pages::copies_to_make(&fresh));
    let keys = set.keys();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();

    // Every Panel the shipped pages name is a Panel the Window has, and every page is read whole.
    for line in SHIPPED_PAGES.lines() {
        if let Some(leaf) = line.strip_prefix("leaf ") {
            let (_, names) = leaf.split_once(' ').unwrap();
            for name in names.split('|') {
                assert!(keys.iter().any(|k| k == name), "{name} is a known Panel");
            }
        }
    }
    let (pages, settings) = start_up(&fresh, &key_refs);
    assert_eq!(
        pages.to_text(&key_refs),
        SHIPPED_PAGES,
        "read and written again, the pages are unchanged"
    );

    // Every setting is one the Panel offers, with a value it takes; nothing is remembered state.
    assert_eq!(
        settings.to_text(),
        SHIPPED_SETTINGS,
        "the settings loader keeps every line"
    );
    for (panel, chosen) in settings.chosen() {
        let index = keys
            .iter()
            .position(|k| *k == panel)
            .unwrap_or_else(|| panic!("{panel} is a known Panel"));
        let offered = settings.resolve(&panel, set.setting_defs(index));
        for (key, value) in chosen {
            assert_eq!(
                offered.get(&key),
                Some(&value),
                "{panel}: {key} {value} is a setting it offers"
            );
        }
    }
}

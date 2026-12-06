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

#[test]
fn reset_all_on_a_changed_set_gives_the_shipped_pages_on_page_1_with_nothing_to_undo() {
    let rig = Rig::new("reset_all");
    let set = DisplaySet::standard(&rig.device, &rig.queue, TARGET, false);
    let (mut pages, mut settings) = pages::open(&set, &Saved::default());

    // The user's own set: pages deleted (the Channel Viewer page's "Channel Viewer 2" goes, so the later copies sit
    // before where a new one would be made), copies made of another, a Panel closed (one undo step), settings changed.
    assert!(pages.delete(6));
    assert!(pages.delete(1));
    assert!(pages.copy_page(1, |panel| set.duplicate(panel).unwrap_or(panel)));
    assert!(pages.copy_page(1, |panel| set.duplicate(panel).unwrap_or(panel)));
    assert!(pages.go(0));
    let first = pages.tree().panels()[0];
    pages.change(|tree| tree.close(first));
    assert!(pages.can_undo());
    settings.set("Waveform", "mode", "Parade");
    pages.sweep(&set, &mut settings);
    pages.bind_scopes(&set, &mut settings);
    assert_ne!(set.keys().len(), 0);

    let (mut pages, settings) = pages::reset_all(&set);
    let keys = set.keys();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    assert_eq!(
        pages.to_text(&key_refs),
        SHIPPED_PAGES,
        "the seven shipped pages, each on the instances its settings are kept under"
    );
    assert_eq!(
        settings.to_text(),
        SHIPPED_SETTINGS,
        "the shipped settings only"
    );
    assert_eq!(pages.current(), 0, "page 1 shown");
    for page in 0..pages.names().len() {
        assert!(pages.go(page));
        assert!(!pages.can_undo(), "nothing to undo on page {}", page + 1);
    }
    assert!(
        keys.iter()
            .all(|k| SHIPPED_PAGES.contains(k.as_str()) || !k.ends_with(char::is_numeric)),
        "no copy of the old set is left: {keys:?}"
    );
}

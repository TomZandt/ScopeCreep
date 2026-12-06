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
    let firsts = set.keys();
    let firsts: Vec<&str> = firsts.iter().map(String::as_str).collect();
    pages::recreate_saved_copies(&set, &pages::copies_to_make(&fresh, &firsts));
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

#[test]
fn after_reset_all_a_first_instance_keeps_no_zoom_of_its_own_from_before() {
    const AREA: [f32; 4] = [20.0, 20.0, 600.0, 400.0];
    let mut rig = Rig::new("reset_all_zoom");
    let set = DisplaySet::standard(&rig.device, &rig.queue, TARGET, false);
    let (pages, _) = pages::open(&set, &Saved::default());
    let frame: Vec<f32> = (0..800 * 450).flat_map(|_| [0.5, 0.5, 0.5, 1.0]).collect();
    rig.play(800, 450, &frame, |rig| {
        rig.poll(|encoder, frame| set.on_frame(encoder, frame))
    });
    // The Default page's Channel Viewer, the first instance, which Reset all does not make again.
    let viewer = pages.tree().panels()[0];
    assert_eq!(set.keys()[viewer], "Channel Viewer");
    let fit = set.zoom(viewer, AREA, 1.0).unwrap().text;

    // Its own zoom, with the page's Link off.
    set.set_link(false, viewer);
    set.set_zoom(viewer, AREA, 1.0, 200.0);
    assert_ne!(set.zoom(viewer, AREA, 1.0).unwrap().text, fit);

    let (pages, _) = pages::reset_all(&set);
    assert_eq!(pages.tree().panels()[0], viewer, "the same first instance");
    assert_eq!(
        set.zoom(viewer, AREA, 1.0).unwrap().text,
        fit,
        "Fit, Link on"
    );
    set.set_link(false, viewer);
    assert_eq!(
        set.zoom(viewer, AREA, 1.0).unwrap().text,
        fit,
        "with Link off it is still at Fit: nothing of the old view is carried over"
    );
}

//! Saving and loading all pages as a ScopeCreep file (#354, spec #350), on the pure pages seam: no GPU, no window.
//! The file is read back through the start-up function (#347), as Load all pages reads it. What a colourist would
//! see: which pages there are, in what order, named what, holding which Panels with which settings, Chart and Link;
//! and that a file that cannot be loaded changes nothing.
use scopecreep::pages::{self, Pages, SHIPPED_PAGES, SHIPPED_SETTINGS, Saved, start_up};
use scopecreep::previous_set::{PREVIOUS_PAGES, Replacing, keep_copy_first};
use scopecreep::scopecreep_file::{read_all_pages, save_all_pages};
use scopecreep::settings::PanelSettings;
use scopecreep::zoom;

/// Every display the Window has, by name.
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

/// The Panels' keys once the further instances that `saved` asks for are made, as the app makes them (a copy of
/// a display the Window does not have cannot be made).
fn keys_for(saved: &Saved) -> Vec<String> {
    let mut keys: Vec<String> = DISPLAYS.iter().map(|d| d.to_string()).collect();
    for (display, key, _) in pages::wanted_copies(&pages::copies_to_make(saved, &DISPLAYS)) {
        if DISPLAYS.contains(&display.as_str()) {
            keys.push(key);
        }
    }
    keys
}

fn refs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

/// A colourist's own set: the shipped pages with one renamed, one moved, one deleted, a Panel's settings changed,
/// one page's Chart on and another's Link off.
fn own_set() -> (Pages, PanelSettings, Vec<String>) {
    let keys = keys_for(&Saved::default());
    let (mut pages, mut settings) = start_up(&Saved::default(), &refs(&keys));
    assert!(pages.rename(1, "Hero"));
    assert!(pages.move_page(3, 0));
    assert!(pages.delete(5));
    assert!(pages.go(2));
    settings.set("Waveform", "mode", "Parade");
    settings.set("Vectorscope", "plots", "200");
    settings.set("Vectorscope 2", "chart", "on");
    zoom::remember_page_link(&mut settings, &["Channel Viewer 2".to_string()], false);
    (pages, settings, keys)
}

/// Settings as a load gives them, without a picture Panel's remembered Loupe spot (view state, not in a file).
fn without_view_state(settings: &PanelSettings) -> String {
    settings
        .to_text()
        .lines()
        .filter(|l| !l.contains("\tstate:loupe"))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn saving_then_loading_all_pages_gives_the_same_pages_order_chart_link_and_settings() {
    let (pages, settings, keys) = own_set();
    let text = save_all_pages(&pages.to_text(&refs(&keys)), &settings);

    let file = read_all_pages(&text).expect("loads");
    let saved = file.saved();
    let loaded_keys = keys_for(&saved);
    let (loaded, loaded_settings) = start_up(&saved, &refs(&loaded_keys));

    assert_eq!(
        loaded.names(),
        pages.names(),
        "the same pages, in tab order"
    );
    assert_eq!(
        loaded.to_text(&refs(&loaded_keys)),
        pages.to_text(&refs(&keys)),
        "each page holds the same Panels in the same layout"
    );
    assert_eq!(
        without_view_state(&loaded_settings),
        without_view_state(&settings),
        "every Panel's settings, each page's Chart chip and Link"
    );
    assert!(!zoom::page_link_remembered(
        &loaded_settings,
        &["Channel Viewer 2".to_string()]
    ));
}

/// What the notice says for a file Load all pages refuses (it is refused before anything is touched).
fn refused(text: &str) -> String {
    read_all_pages(text).expect_err("refused").message()
}

#[test]
fn a_newer_major_version_a_wrong_kind_and_a_damaged_file_are_refused_in_plain_words() {
    assert_eq!(
        refused("ScopeCreep file 2.0\nAll pages\npages 1\ncurrent 1\npage A\nlayout 2\nempty\n"),
        "This file was made by a newer ScopeCreep. Nothing changed"
    );
    assert_eq!(
        refused("ScopeCreep file 1.0\nPanel\tVectorscope\nVectorscope\tplots\t200\n"),
        "This file holds Vectorscope settings, not a whole set of pages. Nothing changed"
    );
    assert_eq!(
        refused("ScopeCreep file 1.0\nPage\tColour\n"),
        "This file holds a page, not a whole set of pages. Nothing changed"
    );
    assert_eq!(
        refused("pages 1\ncurrent 1\n"),
        "This file is not a ScopeCreep file. Nothing changed"
    );
    for text in [
        "ScopeCreep file 1.0\n",
        "ScopeCreep file 1.0\nAll pages\n",
        "ScopeCreep file 1.0\nAll pages\nhello\n",
        "ScopeCreep file 1.0\nAll pages\npages 1\ncurrent 1\n",
        "ScopeCreep file 1.0\nAll pages\npages 1\ncurrent 1\npage A\nlayout 2\nempty\nWaveform\tmode\n",
        "ScopeCreep file 1.0\nAll pages\npages 1\ncurrent 1\npage A\nWaveform\tmode\tParade\nlayout 2\n",
    ] {
        assert_eq!(
            refused(text),
            "This ScopeCreep file is damaged. Nothing changed",
            "{text:?}"
        );
    }
}

#[test]
fn the_file_holds_no_path_user_name_machine_detail_or_view_state() {
    let (pages, mut settings, keys) = own_set();
    settings.set_state("Channel Viewer", "loupe_x", "0.25");
    let text = save_all_pages(&pages.to_text(&refs(&keys)), &settings);
    assert!(!text.contains("loupe_x"), "a Loupe spot is the view");
    for detail in [
        std::env::var("USER").unwrap_or_default(),
        std::env::var("HOME").unwrap_or_default(),
    ]
    .into_iter()
    .filter(|d| !d.is_empty())
    {
        assert!(!text.contains(&detail), "no {detail:?} in the file");
    }
    assert!(!text.contains('/') && !text.contains('\\'), "no path");
}

const GOLDEN_ALL_PAGES: &str = include_str!("golden/all-pages.scopecreep");

/// Two pages, as the golden file holds them: Grade (the Waveform over the Vectorscope, its Chart on) and Look (a
/// Channel Viewer, its Link off), Look shown first.
fn golden_set() -> (Pages, PanelSettings, Vec<&'static str>) {
    let names = vec!["Channel Viewer", "Waveform", "Vectorscope"];
    let text = "pages 1\ncurrent 2\norder 2 1\npage Grade\nlayout 2\nsplit row 0.5\nleaf 0 Waveform\nleaf 0 Vectorscope\npage Look\nlayout 2\nleaf 0 Channel Viewer\n";
    let pages = Pages::from_text(&names, text).unwrap();
    let mut settings = PanelSettings::default();
    settings.set("Waveform", "mode", "Parade");
    settings.set("Vectorscope", "chart", "on");
    zoom::remember_page_link(&mut settings, &["Channel Viewer".to_string()], false);
    (pages, settings, names)
}

#[test]
fn an_all_pages_file_is_written_as_the_golden_file_and_the_golden_file_loads() {
    let (pages, settings, names) = golden_set();
    assert_eq!(
        save_all_pages(&pages.to_text(&names), &settings),
        GOLDEN_ALL_PAGES,
        "a change to this text is a format version bump (ADR 0068), not a test to update"
    );
    let file = read_all_pages(GOLDEN_ALL_PAGES).expect("the golden file loads");
    let (loaded, loaded_settings) = start_up(&file.saved(), &names);
    assert_eq!(loaded.names(), ["Look", "Grade"]);
    assert_eq!(loaded.to_text(&names), pages.to_text(&names));
    assert_eq!(loaded_settings, settings);
}

#[test]
fn the_shipped_pages_load_as_a_scopecreep_file() {
    let shipped = save_all_pages(SHIPPED_PAGES, &PanelSettings::from_text(SHIPPED_SETTINGS));
    let file = read_all_pages(&shipped).expect("the shipped pages are an all-pages file");
    let saved = file.saved();
    let keys = keys_for(&saved);
    let (pages, settings) = start_up(&saved, &refs(&keys));
    assert_eq!(pages.to_text(&refs(&keys)), SHIPPED_PAGES);
    assert_eq!(settings.to_text(), SHIPPED_SETTINGS);
}

/// A fresh settings folder for one test.
fn settings_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scopecreep-all-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn load_all_pages_keeps_the_previous_set_as_previous_pages_and_loading_that_file_restores_it() {
    let folder = settings_folder("previous");
    let (pages, settings, keys) = own_set();
    let current = pages.to_text(&refs(&keys));

    // An earlier copy is written over.
    std::fs::write(folder.join(PREVIOUS_PAGES), "an older copy").unwrap();
    keep_copy_first(&folder, Replacing::LoadAllPages, &current, &settings).unwrap();

    let kept = std::fs::read_to_string(folder.join("previous-pages.scopecreep")).unwrap();
    let file = read_all_pages(&kept).expect("the kept copy is an ordinary all-pages file");
    let saved = file.saved();
    let restored_keys = keys_for(&saved);
    let (restored, restored_settings) = start_up(&saved, &refs(&restored_keys));
    assert_eq!(restored.to_text(&refs(&restored_keys)), current);
    assert_eq!(
        without_view_state(&restored_settings),
        without_view_state(&settings)
    );
}

#[test]
fn reset_all_and_load_all_pages_both_keep_the_previous_set_through_the_one_function() {
    let (pages, settings, keys) = own_set();
    let current = pages.to_text(&refs(&keys));
    for replacing in [Replacing::ResetAll, Replacing::LoadAllPages] {
        let folder = settings_folder(&format!("{replacing:?}"));
        keep_copy_first(&folder, replacing, &current, &settings).unwrap();
        // What the colourist restores from: Reset all's copies put back by hand, or Load all pages on the file.
        let (pages_text, settings_text) = match replacing {
            Replacing::ResetAll => (
                std::fs::read_to_string(folder.join("pages.before-reset")).unwrap(),
                std::fs::read_to_string(folder.join("panel-settings.before-reset")).unwrap(),
            ),
            Replacing::LoadAllPages => {
                let kept = std::fs::read_to_string(folder.join(PREVIOUS_PAGES)).unwrap();
                let saved = read_all_pages(&kept).unwrap();
                let saved = saved.saved();
                (
                    saved.pages.unwrap().to_string(),
                    saved.settings.unwrap().to_string(),
                )
            }
        };
        let saved = Saved {
            pages: Some(&pages_text),
            settings: Some(&settings_text),
            ..Default::default()
        };
        let restored_keys = keys_for(&saved);
        let (restored, restored_settings) = start_up(&saved, &refs(&restored_keys));
        assert_eq!(
            restored.to_text(&refs(&restored_keys)),
            current,
            "{replacing:?} kept the pages"
        );
        assert_eq!(
            without_view_state(&restored_settings),
            without_view_state(&settings),
            "{replacing:?} kept the settings"
        );
    }
}

#[test]
fn a_panel_this_version_lacks_is_skipped_and_named_and_the_rest_loads() {
    let text = "ScopeCreep file 1.0\nAll pages\npages 1\ncurrent 1\npage Grade\nlayout 2\nsplit row 0.5\nleaf 0 Waveform\nleaf 0 Foo Scope 2\npage Look\nlayout 2\nleaf 0 Channel Viewer\n";
    let file = read_all_pages(text).expect("loads");
    let saved = file.saved();
    let keys = keys_for(&saved);
    let (pages, _) = start_up(&saved, &refs(&keys));
    assert_eq!(pages.names(), ["Grade", "Look"]);
    assert_eq!(file.missing(&refs(&keys)), ["Foo Scope"]);
    assert_eq!(
        file.notice("Colleague.scopecreep", &refs(&keys)),
        "Loaded 2 pages from Colleague.scopecreep. Your previous pages are kept as \
         previous-pages.scopecreep. Skipped 'Foo Scope': this version doesn't have it"
    );
    assert_eq!(
        read_all_pages(GOLDEN_ALL_PAGES).unwrap().notice(
            "Grade.scopecreep",
            &["Channel Viewer", "Waveform", "Vectorscope"]
        ),
        "Loaded 2 pages from Grade.scopecreep. Your previous pages are kept as previous-pages.scopecreep"
    );
}

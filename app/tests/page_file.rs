//! Saving and loading a page as a ScopeCreep file (#353, spec #350, ADR 0068), on the pure pages seam: no GPU, no
//! window. What a colourist would see: which pages there are, named what, holding which Panels with which settings,
//! Chart and Link, and what the notice says; a file that cannot be loaded changes nothing.
use scopecreep::layout_tree::LayoutTree;
use scopecreep::pages::Pages;
use scopecreep::scopecreep_file::{Instances, load_page, save_page};
use scopecreep::settings::{PanelSettings, SettingDef};
use scopecreep::{picture_view, vectorscope, waveform};

/// The displays a Window registers in these tests, first instances in registry order.
const DISPLAYS: [&str; 3] = ["Channel Viewer", "Waveform", "Vectorscope"];
const AREA: [f32; 4] = [0.0, 0.0, 1400.0, 700.0];

/// A stand-in for the Window's displays: each Panel's instance key and display name by index, and a new instance made
/// on request with the next free number, as the display set does.
struct Window {
    keys: Vec<String>,
    names: Vec<String>,
}

impl Window {
    fn new() -> Window {
        Window {
            keys: DISPLAYS.iter().map(|d| d.to_string()).collect(),
            names: DISPLAYS.iter().map(|d| d.to_string()).collect(),
        }
    }

    fn key(&self, panel: usize) -> &str {
        &self.keys[panel]
    }
}

impl Instances for Window {
    fn keys(&self) -> Vec<String> {
        self.keys.clone()
    }
    fn names(&self) -> Vec<String> {
        self.names.clone()
    }
    fn defs(&self, display: &str) -> Option<&'static [SettingDef]> {
        match display {
            "Channel Viewer" => Some(&picture_view::SETTINGS),
            "Waveform" => Some(&waveform::SETTINGS),
            "Vectorscope" => Some(&vectorscope::SETTINGS),
            _ => None,
        }
    }
    fn make(&mut self, display: &str) -> Option<usize> {
        self.defs(display)?;
        let n = (2..)
            .find(|n| !self.keys.contains(&format!("{display} {n}")))
            .unwrap();
        self.keys.push(format!("{display} {n}"));
        self.names.push(display.to_string());
        Some(self.keys.len() - 1)
    }
}

fn tree_of(panels: &[usize], total: usize) -> LayoutTree {
    let mut tree = LayoutTree::empty(total);
    for p in panels {
        tree.add(*p, AREA, 8.0, [50.0, 50.0]);
    }
    tree
}

/// Default holds the first Channel Viewer and Waveform; Exposure holds its own Channel Viewer 2 and Waveform 2, set up
/// away from their defaults, with Chart on and Link off.
fn two_pages() -> (Pages, Window, PanelSettings) {
    let mut window = Window::new();
    let viewer = window.make("Channel Viewer").unwrap();
    let wave = window.make("Waveform").unwrap();
    let mut pages = Pages::new(tree_of(&[0, 1], window.keys.len()));
    pages.new_named("Exposure", tree_of(&[viewer, wave], window.keys.len()));
    let mut settings = PanelSettings::default();
    settings.set("Channel Viewer", "channel", "luma");
    settings.set("Channel Viewer 2", "channel", "red");
    settings.set("Channel Viewer 2", "chart", "on");
    settings.set("Waveform 2", "chart", "on");
    settings.set("Waveform 2", waveform::CHANNELS_SETTING, "rg");
    settings.set_state("Channel Viewer 2", "link", "off");
    settings.set_state("Channel Viewer 2", "zoom", "400");
    (pages, window, settings)
}

/// Page `index`'s Panels, in the tree's order, as (display, resolved settings, remembered Link).
fn panels_of(
    pages: &mut Pages,
    index: usize,
    window: &Window,
    settings: &PanelSettings,
) -> Vec<(String, Vec<(String, String)>, Option<String>)> {
    let shown = pages.current();
    pages.go(index);
    let out = pages
        .tree()
        .panels()
        .into_iter()
        .map(|p| {
            let name = window.names[p].clone();
            let defs = window.defs(&name).unwrap();
            let key = window.key(p);
            (
                name,
                settings.resolve(key, defs).into_iter().collect(),
                settings.state_of(key, &["link"]).get("link").cloned(),
            )
        })
        .collect();
    pages.go(shown);
    out
}

/// Page `index`'s layout as its titles read it, whatever instances it holds.
fn layout_of(pages: &mut Pages, index: usize, window: &Window) -> String {
    let shown = pages.current();
    pages.go(index);
    let names: Vec<&str> = window.names.iter().map(String::as_str).collect();
    let text = pages.tree().to_text(&names);
    pages.go(shown);
    text
}

#[test]
fn saving_then_loading_a_page_adds_the_same_page_at_the_end_and_shows_it() {
    let (mut pages, mut window, mut settings) = two_pages();
    let text = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    pages.go(0);
    let loaded = load_page(
        &text,
        &mut pages,
        &mut settings,
        &mut window,
        "Exposure.scopecreep",
    )
    .expect("loads");
    assert_eq!(pages.names(), ["Default", "Exposure", "Exposure (2)"]);
    assert_eq!(pages.current(), 2, "the loaded page is shown");
    assert_eq!(loaded.page, "Exposure (2)");
    assert_eq!(
        layout_of(&mut pages, 2, &window),
        layout_of(&mut pages, 1, &window)
    );
    assert_eq!(
        panels_of(&mut pages, 2, &window, &settings),
        panels_of(&mut pages, 1, &window, &settings),
        "the same Panels, settings, Chart and Link"
    );
}

#[test]
fn a_loaded_pages_panels_never_take_another_pages_settings() {
    let (mut pages, mut window, mut settings) = two_pages();
    // A Vectorscope no page holds, with settings left from before: a loaded page that wants a Vectorscope gets the
    // file's settings for it, not these.
    settings.set("Vectorscope", "plots", "200");
    pages.go(0);
    pages.change(|tree| {
        tree.add(2, AREA, 8.0, [50.0, 50.0]);
    });
    let text = save_page(&pages, 0, &window.keys(), &window.names(), &settings);
    pages.change(|tree| tree.close(2));
    settings.set("Vectorscope", "plots", "100");
    // The undo could put the Vectorscope back on Default, so it is not free either.
    load_page(
        &text,
        &mut pages,
        &mut settings,
        &mut window,
        "D.scopecreep",
    )
    .unwrap();
    let loaded = pages.tree().panels();
    let held_elsewhere: Vec<usize> = [0, 1]
        .into_iter()
        .flat_map(|i| pages.tree_at(i).unwrap().panels())
        .collect();
    assert!(
        loaded
            .iter()
            .all(|p| !held_elsewhere.contains(p) && *p != 2),
        "the loaded page holds Panels of its own: {loaded:?}"
    );
    let vectorscope = *loaded
        .iter()
        .find(|p| window.names[**p] == "Vectorscope")
        .unwrap();
    assert_eq!(
        settings.resolve(window.key(vectorscope), &vectorscope::SETTINGS)["plots"],
        "200",
        "the file's setting"
    );
    assert_eq!(
        settings.resolve("Vectorscope", &vectorscope::SETTINGS)["plots"],
        "100",
        "the first Vectorscope keeps its own"
    );
    // A change on Default afterwards does not reach the loaded page, and the other way round.
    settings.set("Channel Viewer", "channel", "blue");
    let viewer = *loaded
        .iter()
        .find(|p| window.names[**p] == "Channel Viewer")
        .unwrap();
    assert_eq!(
        settings.resolve(window.key(viewer), &picture_view::SETTINGS)["channel"],
        "luma"
    );
}

#[test]
fn a_page_named_as_another_gets_a_number_and_the_name_still_fits() {
    let (mut pages, mut window, mut settings) = two_pages();
    let text = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    for _ in 0..2 {
        load_page(
            &text,
            &mut pages,
            &mut settings,
            &mut window,
            "E.scopecreep",
        )
        .unwrap();
    }
    assert_eq!(
        pages.names(),
        ["Default", "Exposure", "Exposure (2)", "Exposure (3)"]
    );
    let long = "W".repeat(24);
    pages.rename(1, &long);
    let text = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    let loaded = load_page(
        &text,
        &mut pages,
        &mut settings,
        &mut window,
        "L.scopecreep",
    )
    .unwrap();
    assert_eq!(loaded.page, format!("{} (2)", "W".repeat(20)));
}

#[test]
fn load_page_at_nine_pages_is_refused_and_nothing_is_lost() {
    let (mut pages, mut window, mut settings) = two_pages();
    let text = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    while !pages.is_full() {
        pages.new_empty(window.keys.len());
    }
    pages.go(3);
    let (names, keys, before) = (pages.names(), window.keys(), settings.to_text());
    let refused = load_page(
        &text,
        &mut pages,
        &mut settings,
        &mut window,
        "E.scopecreep",
    )
    .expect_err("refused");
    assert_eq!(
        refused.message(),
        "No room: there are already 9 pages. Nothing changed"
    );
    assert_eq!(pages.names(), names);
    assert_eq!(pages.current(), 3);
    assert_eq!(window.keys(), keys, "no Panel was made");
    assert_eq!(settings.to_text(), before);
}

#[test]
fn a_panel_this_version_lacks_is_dropped_and_named_and_the_rest_loads() {
    let (mut pages, mut window, mut settings) = two_pages();
    let text = save_page(&pages, 1, &window.keys(), &window.names(), &settings)
        .replace("leaf 0 Waveform\n", "leaf 0 Waveform|Foo Scope\n")
        + "Foo Scope\tglow\thigh\nWaveform\tsparkle\ton\n";
    let loaded = load_page(
        &text,
        &mut pages,
        &mut settings,
        &mut window,
        "F.scopecreep",
    )
    .unwrap();
    assert_eq!(loaded.skipped_panels, ["Foo Scope"]);
    assert_eq!(loaded.skipped_settings, ["sparkle"]);
    assert_eq!(
        loaded.notice(),
        "Added the page 'Exposure (2)' from F.scopecreep. Delete page undoes it. \
         Skipped 'Foo Scope', 'sparkle': this version doesn't have them"
    );
    let on_page: Vec<String> = pages
        .tree()
        .panels()
        .into_iter()
        .map(|p| window.names[p].clone())
        .collect();
    assert_eq!(on_page, ["Channel Viewer", "Waveform"]);
}

/// Load page with `text`, checking nothing changed; the refusal's words.
fn page_refused(text: &str) -> String {
    let (mut pages, mut window, mut settings) = two_pages();
    let (names, keys, before) = (pages.names(), window.keys(), settings.to_text());
    let words = load_page(text, &mut pages, &mut settings, &mut window, "X.scopecreep")
        .expect_err("refused")
        .message();
    assert_eq!(pages.names(), names, "no page added for {text:?}");
    assert_eq!(window.keys(), keys);
    assert_eq!(settings.to_text(), before);
    words
}

#[test]
fn a_panel_file_given_to_load_page_and_a_page_file_given_to_a_panel_are_refused() {
    let panel_file = include_str!("golden/panel-vectorscope.scopecreep");
    assert_eq!(
        page_refused(panel_file),
        "This file holds a Vectorscope's settings, not a page. Nothing changed"
    );
    let (pages, window, settings) = two_pages();
    let page_file = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    let mut panel = PanelSettings::default();
    let refused = scopecreep::scopecreep_file::load_panel(
        &page_file,
        &mut panel,
        &scopecreep::scopecreep_file::PanelTarget {
            key: "Vectorscope",
            display: vectorscope::NAME,
            defs: &vectorscope::SETTINGS,
        },
        "P.scopecreep",
    )
    .expect_err("refused");
    assert_eq!(
        refused.message(),
        "This file holds a page, not a Panel's settings. Nothing changed"
    );
    assert_eq!(panel, PanelSettings::default());
}

#[test]
fn a_damaged_newer_or_foreign_file_adds_no_page() {
    let (pages, window, settings) = two_pages();
    let good = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    assert_eq!(
        page_refused("hello\n"),
        "This file is not a ScopeCreep file. Nothing changed"
    );
    assert_eq!(
        page_refused(&good.replacen("ScopeCreep file 1.0", "ScopeCreep file 2.0", 1)),
        "This file was made by a newer ScopeCreep. Nothing changed"
    );
    for damaged in [
        good.replace("layout 2\n", "layout 2\nsplit sideways\n"),
        good.replace("pages 1\n", ""),
        good + "Waveform\tchart\n",
    ] {
        assert_eq!(
            page_refused(&damaged),
            "This ScopeCreep file is damaged. Nothing changed"
        );
    }
}

#[test]
fn the_file_holds_no_zoom_chart_position_path_or_machine_detail() {
    let (pages, window, mut settings) = two_pages();
    settings.set_state("Channel Viewer 2", "loupe-x", "0.4");
    let text = save_page(&pages, 1, &window.keys(), &window.names(), &settings);
    assert!(
        !text.contains("zoom") && !text.contains("loupe-x"),
        "{text}"
    );
    assert!(
        !text.contains('/') && !text.contains('\\'),
        "no path: {text}"
    );
    assert!(
        !text.contains(" 2\t"),
        "Panels named per page, not by instance: {text}"
    );
    for detail in ["HOME", "USER", "USERNAME", "HOSTNAME"] {
        if let Ok(value) = std::env::var(detail)
            && value.len() > 2
        {
            assert!(!text.contains(&value), "no {detail}: {text}");
        }
    }
}

/// The format of a page file, as one shared today will be read by every later build. A change here is a format
/// version bump (ADR 0068), not a test to update.
const GOLDEN_PAGE: &str = include_str!("golden/page-exposure.scopecreep");

#[test]
fn a_page_file_is_written_as_the_golden_file_and_the_golden_file_loads() {
    let (mut pages, mut window, mut settings) = two_pages();
    assert_eq!(
        save_page(&pages, 1, &window.keys(), &window.names(), &settings),
        GOLDEN_PAGE
    );
    let crlf = GOLDEN_PAGE.replace('\n', "\r\n");
    for (text, file) in [
        (GOLDEN_PAGE, "G.scopecreep"),
        (crlf.as_str(), "W.scopecreep"),
    ] {
        let loaded = load_page(text, &mut pages, &mut settings, &mut window, file).unwrap();
        assert!(loaded.skipped_panels.is_empty() && loaded.skipped_settings.is_empty());
        let at = pages.current();
        assert_eq!(
            panels_of(&mut pages, at, &window, &settings),
            panels_of(&mut pages, 1, &window, &settings)
        );
    }
}

#[test]
fn a_free_panel_reused_by_a_loaded_page_drops_what_it_held_before() {
    let (mut pages, mut window, mut settings) = two_pages();
    // A page holding a Vectorscope on its defaults, saved.
    pages.new_named("Scope", tree_of(&[2], window.keys.len()));
    let text = save_page(&pages, 2, &window.keys(), &window.names(), &settings);
    pages.delete(2);
    // The Vectorscope, now on no page, is set up and zoomed before the load.
    settings.set("Vectorscope", "plots", "200");
    settings.set_state("Vectorscope", "zoom", "400");
    load_page(
        &text,
        &mut pages,
        &mut settings,
        &mut window,
        "S.scopecreep",
    )
    .unwrap();
    assert_eq!(pages.tree().panels(), [2], "the free Vectorscope is used");
    assert_eq!(
        settings.resolve("Vectorscope", &vectorscope::SETTINGS),
        PanelSettings::default().resolve("Vectorscope", &vectorscope::SETTINGS),
        "the file's settings, which are the defaults"
    );
    assert!(settings.state_of("Vectorscope", &["zoom"]).is_empty());
}

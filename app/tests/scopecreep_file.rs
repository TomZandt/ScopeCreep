//! Saving and loading a Panel's settings as a ScopeCreep file (#351, spec #350), on the pure seam: no GPU, no window.
//! What a colourist would see: which settings the Panel has after a load, what the notice says, and that a file
//! that cannot be loaded changes nothing.
use scopecreep::scopecreep_file::{PanelTarget, load_panel, save_panel};
use scopecreep::settings::PanelSettings;
use scopecreep::{vectorscope, waveform};

fn vectorscope_panel(key: &str) -> PanelTarget<'_> {
    PanelTarget {
        key,
        display: vectorscope::NAME,
        defs: &vectorscope::SETTINGS,
    }
}

/// A Vectorscope set up away from its defaults.
fn tuned(key: &str) -> PanelSettings {
    let mut settings = PanelSettings::default();
    settings.set(key, "plots", "200");
    settings.set(key, "tonal", "shadows");
    settings.set(key, "graticule-style", "hue-vectors");
    settings.set(key, "brightness", "150");
    settings
}

#[test]
fn saving_then_loading_a_panels_settings_gives_the_same_settings() {
    let source = tuned("Vectorscope");
    let text = save_panel(&source, &vectorscope_panel("Vectorscope"));
    // Loaded onto another Vectorscope, one that had other choices of its own.
    let mut settings = PanelSettings::default();
    settings.set("Vectorscope 2", "targets", "75");
    settings.set("Vectorscope 2", "plots", "100");
    load_panel(
        &text,
        &mut settings,
        &vectorscope_panel("Vectorscope 2"),
        "Grade.scopecreep",
    )
    .expect("loads");
    assert_eq!(
        settings.resolve("Vectorscope 2", &vectorscope::SETTINGS),
        source.resolve("Vectorscope", &vectorscope::SETTINGS)
    );
}

#[test]
fn the_file_holds_no_chart_chip_link_zoom_path_or_machine_detail() {
    let mut source = tuned("Vectorscope");
    source.set("Vectorscope", "chart", "on");
    source.set_state("Vectorscope", "zoom", "400");
    let link = scopecreep::zoom::LINK_STATE_PANEL;
    source.set(link, "link", "off");
    let text = save_panel(&source, &vectorscope_panel("Vectorscope"));
    assert!(!text.contains("chart\t"), "no Chart chip: {text}");
    assert!(
        !text.contains("zoom") && !text.contains("state:"),
        "no zoom: {text}"
    );
    assert!(!text.contains(link), "no Link: {text}");
    assert!(
        !text.contains('/') && !text.contains('\\'),
        "no path: {text}"
    );
    for detail in ["HOME", "USER", "USERNAME", "HOSTNAME"] {
        if let Ok(value) = std::env::var(detail)
            && value.len() > 2
        {
            assert!(!text.contains(&value), "no {detail}: {text}");
        }
    }
    // Loading leaves the Panel's own Chart chip and zoom as they were: they belong to its page and its view.
    let mut settings = PanelSettings::default();
    settings.set_state("Vectorscope", "zoom", "200");
    load_panel(
        &text,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "A.scopecreep",
    )
    .unwrap();
    let chart = settings.resolve("Vectorscope", &vectorscope::SETTINGS)["chart"].clone();
    assert_ne!(chart, "on", "the Chart chip is not loaded");
    assert_eq!(
        settings
            .state_of("Vectorscope", &["zoom"])
            .get("zoom")
            .map(String::as_str),
        Some("200")
    );
}

#[test]
fn loading_keeps_the_panels_own_chart_chip() {
    let source = tuned("Vectorscope");
    let text = save_panel(&source, &vectorscope_panel("Vectorscope"));
    let mut settings = PanelSettings::default();
    settings.set("Vectorscope", "chart", "on");
    load_panel(
        &text,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "A.scopecreep",
    )
    .unwrap();
    assert_eq!(
        settings.resolve("Vectorscope", &vectorscope::SETTINGS)["chart"],
        "on"
    );
}

/// Loads `text` onto a tuned Vectorscope and returns the refusal's words, checking nothing changed.
fn refused(text: &str) -> String {
    let mut settings = tuned("Vectorscope");
    settings.set("Vectorscope", "chart", "on");
    let before = settings.to_text();
    let words = load_panel(
        text,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "X.scopecreep",
    )
    .expect_err("refused")
    .message();
    assert_eq!(settings.to_text(), before, "nothing changed for {text:?}");
    words
}

#[test]
fn a_file_for_another_kind_of_panel_is_refused_naming_both_kinds() {
    let mut source = PanelSettings::default();
    source.set("Waveform", "scale_units", "percent");
    let text = save_panel(
        &source,
        &PanelTarget {
            key: "Waveform",
            display: waveform::NAME,
            defs: &waveform::SETTINGS,
        },
    );
    assert_eq!(
        refused(&text),
        "This file is for a Waveform; this Panel is a Vectorscope. Nothing changed"
    );
}

#[test]
fn a_file_from_a_newer_major_version_is_refused() {
    assert_eq!(
        refused("ScopeCreep file 2.0\nPanel\tVectorscope\nVectorscope\tplots\t200\n"),
        "This file was made by a newer ScopeCreep. Nothing changed"
    );
}

#[test]
fn a_file_that_is_not_a_scopecreep_file_is_refused() {
    for text in ["", "hello\n", "{\"plots\": 200}", "\u{0}\u{1}binary"] {
        assert_eq!(
            refused(text),
            "This file is not a ScopeCreep file. Nothing changed"
        );
    }
}

#[test]
fn a_damaged_file_is_refused() {
    for text in [
        "ScopeCreep file 1.x\nPanel\tVectorscope\n",
        "ScopeCreep file 1.0\n",
        "ScopeCreep file 1.0\nShelf\tVectorscope\n",
        "ScopeCreep file 1.0\nPanel\tVectorscope\nVectorscope\tplots\n",
        "ScopeCreep file 1.0\nPanel\tVectorscope\nWaveform\tscale_units\tpercent\n",
    ] {
        assert_eq!(
            refused(text),
            "This ScopeCreep file is damaged. Nothing changed",
            "{text:?}"
        );
    }
}

#[test]
fn loading_says_what_was_loaded_and_that_reset_this_panel_undoes_it() {
    let text = save_panel(&tuned("Vectorscope"), &vectorscope_panel("Vectorscope"));
    let mut settings = PanelSettings::default();
    let loaded = load_panel(
        &text,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "Grade.scopecreep",
    )
    .unwrap();
    assert!(loaded.skipped.is_empty());
    assert_eq!(
        loaded.notice(),
        "Loaded Vectorscope settings from Grade.scopecreep. Reset this Panel undoes it"
    );
}

#[test]
fn an_unknown_key_is_skipped_and_named_and_the_rest_applies() {
    // From a newer minor version: a setting this version lacks, and a choice it does not offer.
    let text = "ScopeCreep file 1.7\nPanel\tVectorscope\nVectorscope\tplots\t200\n\
                Vectorscope\tsparkle\ton\nVectorscope\ttonal\tdeep-shadows\n";
    let mut settings = PanelSettings::default();
    let loaded = load_panel(
        text,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "New.scopecreep",
    )
    .unwrap();
    assert_eq!(loaded.skipped, ["sparkle", "tonal"]);
    let now = settings.resolve("Vectorscope", &vectorscope::SETTINGS);
    assert_eq!(now["plots"], "200");
    assert_eq!(now["tonal"], "all", "the default stays");
    assert_eq!(
        loaded.notice(),
        "Loaded Vectorscope settings from New.scopecreep. Reset this Panel undoes it. \
         Skipped 'sparkle', 'tonal': this version doesn't have them"
    );
    let one = "ScopeCreep file 1.0\nPanel\tVectorscope\nVectorscope\tsparkle\ton\n";
    let loaded = load_panel(
        one,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "One.scopecreep",
    )
    .unwrap();
    assert!(
        loaded
            .notice()
            .ends_with("Skipped 'sparkle': this version doesn't have it")
    );
}

#[test]
fn a_file_saved_under_a_former_display_name_loads() {
    let text = "ScopeCreep file 1.0\nPanel\tLuma waveform\nLuma waveform\tscale_units\tpercent\n";
    let mut settings = PanelSettings::default();
    let waveform_panel = PanelTarget {
        key: "Waveform",
        display: waveform::NAME,
        defs: &waveform::SETTINGS,
    };
    load_panel(text, &mut settings, &waveform_panel, "Old.scopecreep").unwrap();
    assert_eq!(
        settings.resolve("Waveform", &waveform::SETTINGS)["scale_units"],
        "percent"
    );
}

/// The format, as a file shared today will be read by every later build. A change here is a format version bump
/// (ADR 0068), not a test to update.
const GOLDEN_PANEL: &str = include_str!("golden/panel-vectorscope.scopecreep");

#[test]
fn a_panel_file_is_written_as_the_golden_file_and_the_golden_file_loads() {
    assert_eq!(
        save_panel(&tuned("Vectorscope"), &vectorscope_panel("Vectorscope")),
        GOLDEN_PANEL
    );
    let mut settings = PanelSettings::default();
    load_panel(
        GOLDEN_PANEL,
        &mut settings,
        &vectorscope_panel("Vectorscope 3"),
        "G.scopecreep",
    )
    .unwrap();
    assert_eq!(
        settings.resolve("Vectorscope 3", &vectorscope::SETTINGS),
        tuned("Vectorscope").resolve("Vectorscope", &vectorscope::SETTINGS)
    );
}

#[test]
fn a_file_with_windows_line_ends_loads_the_same() {
    let crlf = GOLDEN_PANEL.replace('\n', "\r\n");
    let mut settings = PanelSettings::default();
    let loaded = load_panel(
        &crlf,
        &mut settings,
        &vectorscope_panel("Vectorscope"),
        "W.scopecreep",
    )
    .unwrap();
    assert!(loaded.skipped.is_empty());
    assert_eq!(
        settings.resolve("Vectorscope", &vectorscope::SETTINGS),
        tuned("Vectorscope").resolve("Vectorscope", &vectorscope::SETTINGS)
    );
}

// ---- The popover: where Save a copy to... and Load are ----

use scopecreep::settings::{Menu, MenuRow, PanelAction};

fn popover_rows(defs: &[scopecreep::settings::SettingDef]) -> Vec<MenuRow> {
    let current = PanelSettings::default().resolve("Vectorscope", defs);
    Menu::for_panel(0, defs, &current).rows
}

#[test]
fn the_file_entries_sit_under_the_panel_heading_beside_reset_this_panel() {
    let rows = popover_rows(&vectorscope::SETTINGS);
    let heading = rows
        .iter()
        .position(|r| matches!(r, MenuRow::Heading(t) if t == "Panel"))
        .expect("the Panel section");
    assert_eq!(
        rows[heading + 1..heading + 3],
        [
            MenuRow::Panel(PanelAction::SaveCopy),
            MenuRow::Panel(PanelAction::Load)
        ]
    );
    // Each line says its scope.
    assert_eq!(
        PanelAction::SaveCopy.text(),
        "Save a copy of Panel settings to\u{2026}"
    );
    assert_eq!(PanelAction::Load.text(), "Load Panel settings\u{2026}");
    // The Panel reset icon is on the heading right above them, at both scales.
    for scale in [1.0, 2.0] {
        let menu = Menu::for_panel(
            0,
            &vectorscope::SETTINGS,
            &PanelSettings::default().resolve("Vectorscope", &vectorscope::SETTINGS),
        );
        let rect = menu.rect([40.0, 40.0], [1600.0, 1400.0], scale);
        let reset = menu.panel_reset_rect(rect, scale).unwrap();
        let save = menu.own_rect(rect, heading + 1, scale);
        assert!((reset[1] + reset[3] - save[1]).abs() < menu.own_rect(rect, heading, scale)[3]);
        let middle = [save[0] + save[2] / 2.0, save[1] + save[3] / 2.0];
        assert_eq!(
            menu.panel_action_at(rect, middle, scale),
            Some(PanelAction::SaveCopy)
        );
    }
}

#[test]
fn load_opens_a_list_with_browse_and_back() {
    let list = Menu::load_list(3);
    assert_eq!(list.panel, 3);
    assert_eq!(
        list.rows,
        [
            MenuRow::Heading("Load Panel settings".to_string()),
            MenuRow::Panel(PanelAction::Browse),
            MenuRow::Panel(PanelAction::Back),
        ]
    );
    assert_eq!(PanelAction::Browse.text(), "Browse\u{2026}");
}

#[test]
fn a_panel_with_no_settings_offers_no_file_entries() {
    let rows = popover_rows(&[]);
    assert!(!rows.contains(&MenuRow::Panel(PanelAction::SaveCopy)));
    assert!(!rows.contains(&MenuRow::Panel(PanelAction::Load)));
}

#[test]
fn no_toolbar_or_command_gained_a_file_entry() {
    let current = PanelSettings::default().resolve("Vectorscope", &vectorscope::SETTINGS);
    let bar = scopecreep::toolbar::Toolbar::new(&vectorscope::TOOLBAR, &current);
    for tip in &bar.tooltips {
        assert!(!tip.contains("Save") && !tip.contains("Load"), "{tip}");
    }
    for command in scopecreep::commands::Command::all() {
        let label = command.label();
        assert!(
            !label.contains("Panel settings") && !label.contains("ScopeCreep file"),
            "{label}: the file entries are popover rows, not Commands"
        );
    }
}

#[test]
fn a_name_typed_without_the_extension_gets_it_and_the_notice_names_only_the_file() {
    use scopecreep::scopecreep_file::{file_name, with_extension};
    use std::path::Path;
    let typed = Path::new("folder").join("Grade");
    assert_eq!(
        with_extension(&typed),
        Path::new("folder").join("Grade.scopecreep")
    );
    let full = Path::new("folder").join("Grade.scopecreep");
    assert_eq!(with_extension(&full), full);
    let dotted = Path::new("folder").join("Room 2.5");
    assert_eq!(
        with_extension(&dotted),
        Path::new("folder").join("Room 2.5.scopecreep")
    );
    assert_eq!(file_name(&full), "Grade.scopecreep");
}

//! The saved list of Panel settings (#352, spec #350), on its seam: a folder in the settings folder, one sub-list per
//! display, read and written with no GPU or window. What a colourist would see: which names the Load list shows, in
//! what order, and what a save, a browse, a rename or a delete leaves there.
use scopecreep::saved_list::{Added, SaveRefused, SavedList};
use scopecreep::scopecreep_file::{PanelTarget, save_panel};
use scopecreep::settings::PanelSettings;
use scopecreep::{vectorscope, waveform};

/// A fresh settings folder for one test.
fn settings_folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("scopecreep-saved-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A Vectorscope file showing `plots` ("100", "200" or "both").
fn vectorscope_file(plots: &str) -> String {
    let mut settings = PanelSettings::default();
    settings.set("Vectorscope", "plots", plots);
    save_panel(
        &settings,
        &PanelTarget {
            key: "Vectorscope",
            display: vectorscope::NAME,
            defs: &vectorscope::SETTINGS,
        },
    )
}

fn waveform_file() -> String {
    let mut settings = PanelSettings::default();
    settings.set("Waveform", waveform::CHANNELS_SETTING, "rg");
    save_panel(
        &settings,
        &PanelTarget {
            key: "Waveform",
            display: waveform::NAME,
            defs: &waveform::SETTINGS,
        },
    )
}

#[test]
fn the_list_is_a_to_z_whatever_the_case() {
    let list = SavedList::panel(&settings_folder("az"), vectorscope::NAME);
    for name in ["grade", "Bright room", "alpha", "Client"] {
        list.save(name, &vectorscope_file("200"), false).unwrap();
    }
    assert_eq!(list.names(), ["alpha", "Bright room", "Client", "grade"]);
}

#[test]
fn a_panels_list_shows_only_files_for_its_own_display() {
    let settings = settings_folder("kind");
    let list = SavedList::panel(&settings, vectorscope::NAME);
    list.save("Mine", &vectorscope_file("200"), false).unwrap();
    // Copied into the Vectorscope's folder by hand: a Waveform file, and a file that is not a ScopeCreep file.
    let folder = list.path("Mine").parent().unwrap().to_path_buf();
    std::fs::write(folder.join("Parade.scopecreep"), waveform_file()).unwrap();
    std::fs::write(folder.join("Notes.scopecreep"), "shopping list").unwrap();
    std::fs::write(folder.join("Copied.scopecreep"), vectorscope_file("100")).unwrap();
    assert_eq!(list.names(), ["Copied", "Mine"]);
    // The Waveform's own list is apart from the Vectorscope's.
    assert!(
        SavedList::panel(&settings, waveform::NAME)
            .names()
            .is_empty()
    );
}

#[test]
fn saving_under_a_name_in_the_list_asks_replace_first_and_only_replacing_overwrites() {
    let list = SavedList::panel(&settings_folder("replace"), vectorscope::NAME);
    list.save("Grade", &vectorscope_file("200"), false).unwrap();
    // The same name in another case is the same name: on Windows and macOS it is the same file.
    for name in ["Grade", "grade"] {
        assert!(matches!(
            list.save(name, &vectorscope_file("100"), false),
            Err(SaveRefused::Exists)
        ));
    }
    assert_eq!(
        list.read("Grade").unwrap(),
        vectorscope_file("200"),
        "nothing written"
    );
    list.save("Grade", &vectorscope_file("100"), true).unwrap();
    assert_eq!(list.read("Grade").unwrap(), vectorscope_file("100"));
    assert_eq!(list.names(), ["Grade"]);
}

#[test]
fn a_browsed_file_is_added_once_under_its_own_name() {
    let list = SavedList::panel(&settings_folder("add"), vectorscope::NAME);
    let text = vectorscope_file("200");
    assert_eq!(
        list.add("Client look", &text).unwrap(),
        Added {
            name: "Client look".to_string(),
            new: true
        }
    );
    // Browsed again, or the same text under another file name: it is in the list already, under its first name.
    for from in ["Client look", "Copy of client look"] {
        assert_eq!(
            list.add(from, &text).unwrap(),
            Added {
                name: "Client look".to_string(),
                new: false
            }
        );
    }
    assert_eq!(list.names(), ["Client look"]);
}

#[test]
fn an_identical_file_with_other_line_ends_is_not_added_twice() {
    let list = SavedList::panel(&settings_folder("crlf"), vectorscope::NAME);
    let text = vectorscope_file("200");
    list.add("Grade", &text).unwrap();
    let windows = text.replace('\n', "\r\n");
    assert!(!list.add("Grade", &windows).unwrap().new);
    assert_eq!(list.names(), ["Grade"]);
}

#[test]
fn a_different_file_with_a_name_in_the_list_gets_2_then_3() {
    let list = SavedList::panel(&settings_folder("clash"), vectorscope::NAME);
    list.save("Grade", &vectorscope_file("200"), false).unwrap();
    let second = list.add("Grade", &vectorscope_file("100")).unwrap();
    assert_eq!(second.name, "Grade (2)");
    assert!(second.new);
    let third = list.add("grade", &vectorscope_file("both")).unwrap();
    assert_eq!(third.name, "grade (3)");
    assert_eq!(list.names(), ["Grade", "Grade (2)", "grade (3)"]);
    assert_eq!(
        list.read("Grade").unwrap(),
        vectorscope_file("200"),
        "the first is untouched"
    );
}

#[test]
fn a_file_is_renamed_in_the_list_keeping_what_it_holds() {
    let list = SavedList::panel(&settings_folder("rename"), vectorscope::NAME);
    list.save("Grade", &vectorscope_file("200"), false).unwrap();
    list.save("Other", &vectorscope_file("100"), false).unwrap();
    list.rename("Grade", "Client look").unwrap();
    assert_eq!(list.names(), ["Client look", "Other"]);
    assert_eq!(list.read("Client look").unwrap(), vectorscope_file("200"));
    // Only its case changed: still one file.
    list.rename("Client look", "client look").unwrap();
    assert_eq!(list.names(), ["client look", "Other"]);
}

#[test]
fn a_rename_onto_another_files_name_or_to_nothing_is_refused_and_changes_nothing() {
    let list = SavedList::panel(&settings_folder("rename-clash"), vectorscope::NAME);
    list.save("Grade", &vectorscope_file("200"), false).unwrap();
    list.save("Other", &vectorscope_file("100"), false).unwrap();
    for to in ["other", "", "   "] {
        assert!(list.rename("Grade", to).is_err(), "{to:?} refused");
    }
    assert_eq!(list.names(), ["Grade", "Other"]);
    assert_eq!(list.read("Other").unwrap(), vectorscope_file("100"));
}

#[test]
fn a_deleted_file_leaves_the_list_and_the_folder() {
    let list = SavedList::panel(&settings_folder("delete"), vectorscope::NAME);
    list.save("Grade", &vectorscope_file("200"), false).unwrap();
    list.save("Other", &vectorscope_file("100"), false).unwrap();
    list.delete("Grade").unwrap();
    assert_eq!(list.names(), ["Other"]);
    assert!(!list.path("Grade").exists());
}

#[test]
fn a_typed_name_keeps_only_what_a_file_name_can_hold_on_every_system() {
    use scopecreep::saved_list::clean_name;
    assert_eq!(clean_name("Client: day 2/3"), "Client day 23");
    assert_eq!(clean_name("  Grade.  "), "Grade");
    assert_eq!(clean_name("a\\b*c?d\"e<f>g|h"), "abcdefgh");
    assert_eq!(clean_name("..."), "");
}

#[test]
fn hovering_a_file_says_what_is_in_it_in_the_popovers_words() {
    let list = SavedList::panel(&settings_folder("summary"), vectorscope::NAME);
    let mut settings = PanelSettings::default();
    settings.set("Vectorscope", "tonal", "shadows");
    settings.set("Vectorscope", "plots", "200");
    settings.set("Vectorscope", "brightness", "150");
    let target = PanelTarget {
        key: "Vectorscope",
        display: vectorscope::NAME,
        defs: &vectorscope::SETTINGS,
    };
    list.save("Grade", &save_panel(&settings, &target), false)
        .unwrap();
    list.save(
        "Plain",
        &save_panel(&PanelSettings::default(), &target),
        false,
    )
    .unwrap();
    // In the popover's order, each as the popover names it.
    assert_eq!(
        list.summary("Grade", &vectorscope::SETTINGS),
        "Vectorscope: Trace brightness 150 %, 200 % only, Shadows"
    );
    assert_eq!(
        list.summary("Plain", &vectorscope::SETTINGS),
        "Vectorscope: as it ships"
    );
}

// ---- The popover: Save..., the Load list, a file's menu and the confirm rows ----

use scopecreep::settings::{Menu, MenuRow, NameFor, PanelAction, Return};

fn saved(name: &str, summary: &str) -> PanelAction {
    PanelAction::Saved {
        name: name.to_string(),
        summary: summary.to_string(),
    }
}

#[test]
fn the_load_list_shows_the_saved_files_then_a_divider_browse_and_back() {
    let files = [
        (
            "Bright room".to_string(),
            "Vectorscope: 200 % only".to_string(),
        ),
        ("Grade".to_string(), "Vectorscope: Shadows".to_string()),
    ];
    let list = Menu::load_list(3, &files);
    assert_eq!(list.panel, 3);
    assert_eq!(
        list.rows,
        [
            MenuRow::Heading("Load Panel settings".to_string()),
            MenuRow::Panel(saved("Bright room", "Vectorscope: 200 % only")),
            MenuRow::Panel(saved("Grade", "Vectorscope: Shadows")),
            MenuRow::Panel(PanelAction::Browse),
            MenuRow::Panel(PanelAction::Back),
        ]
    );
    // A row says the file's name; a quiet line parts the saved files from Browse...
    assert_eq!(saved("Grade", "").text(), "Grade");
    assert_eq!(PanelAction::Browse.text(), "Browse\u{2026}");
    assert!(list.gap_before(3) > 0.0, "a divider above Browse...");
    // With nothing saved yet: Browse... and Back, no divider.
    let empty = Menu::load_list(3, &[]);
    assert_eq!(empty.rows.len(), 3);
    assert_eq!(empty.gap_before(1), 0.0);
}

#[test]
fn hovering_a_saved_file_shows_what_is_in_it() {
    let files = [("Grade".to_string(), "Vectorscope: Shadows".to_string())];
    for scale in [1.0, 2.0] {
        let list = Menu::load_list(0, &files);
        let rect = list.rect([40.0, 40.0], [1600.0, 1400.0], scale);
        let row = list.own_rect(rect, 1, scale);
        let on = [row[0] + row[2] / 2.0, row[1] + row[3] / 2.0];
        let tip = scopecreep::components::popover_tip(&list, rect, on, scale);
        assert_eq!(
            tip.map(|(_, words)| words).as_deref(),
            Some("Vectorscope: Shadows")
        );
        let browse = list.own_rect(rect, 2, scale);
        let off = [browse[0] + 4.0, browse[1] + browse[3] / 2.0];
        assert_eq!(
            scopecreep::components::popover_tip(&list, rect, off, scale),
            None
        );
    }
}

#[test]
fn a_saved_files_menu_has_rename_delete_and_show_in_folder() {
    let menu = Menu::saved_file(2, "Grade");
    assert_eq!(
        menu.rows,
        [
            MenuRow::Heading("Grade".to_string()),
            MenuRow::Panel(PanelAction::Rename("Grade".to_string())),
            MenuRow::Panel(PanelAction::Delete("Grade".to_string())),
            MenuRow::Panel(PanelAction::ShowInFolder),
            MenuRow::Panel(PanelAction::Cancel(Return::Load)),
        ]
    );
    assert_eq!(PanelAction::Rename(String::new()).text(), "Rename");
    assert_eq!(PanelAction::Delete(String::new()).text(), "Delete\u{2026}");
    assert_eq!(PanelAction::ShowInFolder.text(), "Show in folder");
}

#[test]
fn deletes_confirm_row_has_cancel_first_and_enter_takes_it() {
    let menu = Menu::delete_confirm(2, "Grade");
    assert_eq!(
        menu.rows,
        [
            // One line: a second heading would draw a group's quiet line between them.
            MenuRow::Heading("Delete 'Grade' for good?".to_string()),
            MenuRow::Panel(PanelAction::Cancel(Return::Load)),
            MenuRow::Panel(PanelAction::ConfirmDelete("Grade".to_string())),
        ]
    );
    assert_eq!(PanelAction::Cancel(Return::Load).text(), "Cancel");
    assert_eq!(menu.enter_takes(), Some(PanelAction::Cancel(Return::Load)));
}

#[test]
fn replace_asks_first_with_cancel_first_and_enter_takes_it() {
    let menu = Menu::replace_confirm(2, "Grade");
    assert_eq!(
        menu.rows,
        [
            MenuRow::Heading("Replace 'Grade'?".to_string()),
            MenuRow::Panel(PanelAction::Cancel(Return::Popover)),
            MenuRow::Panel(PanelAction::ConfirmReplace("Grade".to_string())),
        ]
    );
    assert_eq!(
        menu.enter_takes(),
        Some(PanelAction::Cancel(Return::Popover))
    );
    // The popover and the Load list have no confirm for Enter to take.
    assert_eq!(Menu::load_list(2, &[]).enter_takes(), None);
}

#[test]
fn save_asks_for_a_name_in_its_own_row_with_the_panels_name_suggested() {
    let current = PanelSettings::default().resolve("Vectorscope", &vectorscope::SETTINGS);
    let mut menu = Menu::for_panel(0, &vectorscope::SETTINGS, &current);
    let row = menu
        .rows
        .iter()
        .position(|r| *r == MenuRow::Panel(PanelAction::Save))
        .unwrap();
    menu.start_naming(NameFor::Save, "Vectorscope");
    assert_eq!(
        menu.rows[row],
        MenuRow::Name {
            purpose: NameFor::Save,
            text: "Vectorscope".to_string()
        },
        "the row it was asked from"
    );
    assert_eq!(menu.naming(), Some((&NameFor::Save, "Vectorscope")));
    // Typing adds to it, keeping only what a file name can hold; Backspace takes the last character.
    menu.type_name(" 2/b");
    menu.name_backspace();
    assert_eq!(menu.naming().map(|(_, t)| t), Some("Vectorscope 2"));
}

#[test]
fn rename_asks_in_the_files_own_row_of_the_load_list() {
    let files = [
        ("Bright room".to_string(), String::new()),
        ("Grade".to_string(), String::new()),
    ];
    let mut list = Menu::load_list(0, &files);
    list.start_naming(NameFor::Rename("Grade".to_string()), "Grade");
    assert_eq!(
        list.rows[2],
        MenuRow::Name {
            purpose: NameFor::Rename("Grade".to_string()),
            text: "Grade".to_string()
        }
    );
    assert_eq!(list.rows[1], MenuRow::Panel(saved("Bright room", "")));
}

/// An all-pages file holding pages called `names`, each an empty page.
fn all_pages_file(names: &[&str]) -> String {
    let mut pages = "pages 1\ncurrent 1\n".to_string();
    for name in names {
        pages += &format!("page {name}\nlayout 2\nempty\n");
    }
    scopecreep::scopecreep_file::save_all_pages(&pages, &PanelSettings::default())
}

#[test]
fn the_all_pages_list_shows_only_all_pages_files_a_to_z_with_what_each_holds() {
    let settings = settings_folder("all-pages");
    let list = SavedList::all_pages(&settings);
    list.save("suite B", &all_pages_file(&["Default", "Colour"]), false)
        .unwrap();
    list.save(
        "Room A",
        &all_pages_file(&["Default", "Colour", "Exposure", "Skin"]),
        false,
    )
    .unwrap();
    // Copied in by hand: a Panel file, which belongs in a Panel's list.
    let folder = list.folder().unwrap().to_path_buf();
    std::fs::write(folder.join("Scope.scopecreep"), vectorscope_file("200")).unwrap();
    assert_eq!(list.names(), ["Room A", "suite B"]);
    assert_eq!(
        list.all_pages_summary("suite B"),
        "2 pages: Default, Colour"
    );
    assert_eq!(
        list.all_pages_summary("Room A"),
        "4 pages: Default, Colour, Exposure, \u{2026}"
    );
    // A Panel's list does not show an all-pages file either.
    let panels = SavedList::panel(&settings, vectorscope::NAME);
    std::fs::create_dir_all(panels.folder().unwrap()).unwrap();
    std::fs::write(panels.path("Whole set"), all_pages_file(&["Default"])).unwrap();
    assert!(panels.names().is_empty());
}

// ---- Saved pages (#353) ----

/// A page file for a page called `name`, as the app writes one.
fn page_file(name: &str) -> String {
    format!(
        "ScopeCreep file 1.0\nPage\t{name}\npages 1\ncurrent 1\npage {name}\nlayout 2\nleaf 0 Waveform\n"
    )
}

#[test]
fn the_saved_pages_list_shows_only_page_files_a_to_z_apart_from_panel_settings() {
    let settings = settings_folder("pages");
    let pages = SavedList::pages(&settings);
    for name in ["exposure", "Client", "Bright room"] {
        pages.save(name, &page_file(name), false).unwrap();
    }
    // Copied in by hand: a Panel's settings and a stray text file are not pages.
    let folder = pages.path("Client").parent().unwrap().to_path_buf();
    std::fs::write(folder.join("Scope.scopecreep"), vectorscope_file("200")).unwrap();
    std::fs::write(folder.join("Notes.scopecreep"), "shopping list").unwrap();
    assert_eq!(pages.names(), ["Bright room", "Client", "exposure"]);
    // A page file is not a Panel's saved settings, and Panel settings are not saved pages.
    let scopes = SavedList::panel(&settings, vectorscope::NAME);
    scopes
        .save("Grade", &vectorscope_file("100"), false)
        .unwrap();
    std::fs::write(scopes.path("Page"), page_file("Exposure")).unwrap();
    assert_eq!(scopes.names(), ["Grade"]);
    assert_eq!(pages.names(), ["Bright room", "Client", "exposure"]);
}

#[test]
fn a_browsed_page_file_joins_the_saved_pages_once() {
    let pages = SavedList::pages(&settings_folder("pages-add"));
    pages
        .save("Exposure", &page_file("Exposure"), false)
        .unwrap();
    let theirs = page_file("Their exposure");
    assert_eq!(
        pages.add("Exposure", &theirs).unwrap(),
        Added {
            name: "Exposure (2)".to_string(),
            new: true
        }
    );
    assert!(!pages.add("Anything", &theirs).unwrap().new);
    assert_eq!(pages.names(), ["Exposure", "Exposure (2)"]);
}

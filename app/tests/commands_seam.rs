//! Commands and hotkeys at the pure seam (#146, ADR 0036): the defaults are the layout shortcuts as they were,
//! assigning, clearing and resetting, conflicts and reserved keys, and the hotkeys file.
use scopecreep::commands::{Command, Hotkey, Hotkeys, Key, Refused, native_shortcut};
use winit::keyboard::{KeyCode, ModifiersState};

fn key(name: &str) -> Key {
    Key::named(name).unwrap()
}

fn bare(name: &str) -> Hotkey {
    Hotkey::new(key(name))
}

fn ctrl(name: &str) -> Hotkey {
    Hotkey::ctrl(key(name))
}

fn ctrl_shift(name: &str) -> Hotkey {
    ctrl(name).with_shift()
}

#[test]
fn digits_go_to_a_page_and_ctrl_shift_digits_do_nothing_any_more() {
    let hotkeys = Hotkeys::default();
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("1"))),
        Some(Command::GoToPage(0))
    );
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("9"))),
        Some(Command::GoToPage(8))
    );
    assert_eq!(
        hotkeys.command_for(ctrl_shift("3")),
        None,
        "the save-into-slot Commands are gone"
    );
}

#[test]
fn other_keys_do_nothing_by_default() {
    let hotkeys = Hotkeys::default();
    assert_eq!(
        hotkeys.command_for(ctrl("1")),
        None,
        "Ctrl+digit is no longer a default"
    );
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("1")).with_shift()),
        None
    );
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("0"))),
        None,
        "there is no page 0"
    );
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("1")).with_alt()),
        None,
        "Alt is another hotkey"
    );
    assert_eq!(hotkeys.get(Command::DefaultLayout), None);
}

#[test]
fn every_page_up_to_nine_has_a_go_to_command_and_the_save_commands_are_gone() {
    let all = Command::all();
    assert_eq!(
        all.len(),
        1 + 9 + 3 + 2 + 12 + 7,
        "Default layout, go to each of nine pages, new, duplicate and delete page, move page left and right, auto layout, auto resize, the Fit toggle, fill the Window, the legends, add and close a Panel, undo a layout change, save and load all pages, Reset all, reset all Panels, and the seven Help entries"
    );
    for page in 0..9 {
        assert!(all.contains(&Command::GoToPage(page)));
    }
    assert_eq!(Command::GoToPage(3).label(), "Go to page 4");
    assert!(
        all.iter()
            .all(|c| !c.id().starts_with("layout-save") && !c.id().starts_with("layout-recall")),
        "no slot commands"
    );
    for command in [
        Command::NewPage,
        Command::DuplicatePage,
        Command::DeletePage,
    ] {
        assert!(all.contains(&command));
        assert_eq!(Hotkeys::default().get(command), None, "no default hotkey");
    }
}

#[test]
fn a_saved_hotkey_line_that_names_a_removed_command_is_skipped() {
    let hotkeys =
        Hotkeys::from_text("hotkeys 1\nlayout-save-1 F2\nlayout-recall-2 F3\npage-go-3 F4\n");
    assert_eq!(hotkeys.command_for(Hotkey::new(key("F2"))), None);
    assert_eq!(hotkeys.command_for(Hotkey::new(key("F3"))), None);
    assert_eq!(
        hotkeys.get(Command::GoToPage(1)),
        Some(Hotkey::new(key("2"))),
        "the line for the removed command changed nothing"
    );
    assert_eq!(
        hotkeys.get(Command::GoToPage(2)),
        Some(Hotkey::new(key("F4"))),
        "a line for a command that exists still applies"
    );
}

#[test]
fn keys_are_by_position_so_shift_does_not_change_the_digit() {
    assert_eq!(Key::from_code(KeyCode::Digit1), Some(key("1")));
    assert_eq!(Key::from_code(KeyCode::KeyZ), Some(key("Z")));
    assert_eq!(Key::from_code(KeyCode::ShiftLeft), None, "a modifier alone");
}

#[test]
fn a_hotkey_is_shown_as_desktop_menus_show_it() {
    assert_eq!(ctrl_shift("1").to_string(), native_shortcut("Ctrl+Shift+1"));
    assert_eq!(Hotkey::new(key("Z")).to_string(), "Z");
    assert_eq!(ctrl("Minus").to_string(), native_shortcut("Ctrl+-"));
    assert_eq!(Hotkey::new(key("PageUp")).to_string(), "Page Up");
}

#[test]
fn a_hotkey_stored_on_linux_reads_the_same_on_a_mac_with_cmd_in_place_of_ctrl() {
    // A hotkeys file written on Linux: Ctrl+Shift+Z for undo, Ctrl+2 for page 2 (#254).
    let stored = Hotkeys::from_text("hotkeys 1\nlayout-undo Ctrl+Shift+Z\npage-go-2 Ctrl+2\n");

    // Pressed on a Mac with Cmd (winit's "super") and Shift, it is the same hotkey: same command, same text.
    let cmd_shift = ModifiersState::SUPER | ModifiersState::SHIFT;
    let on_mac = Hotkey::from_held(key("Z"), cmd_shift, true).unwrap();
    assert_eq!(on_mac, ctrl_shift("Z"));
    assert_eq!(stored.command_for(on_mac), Some(Command::UndoLayout));
    assert_eq!(
        on_mac.to_text(),
        "Ctrl+Shift+Z",
        "stored the same everywhere"
    );
    let page = Hotkey::from_held(key("2"), ModifiersState::SUPER, true).unwrap();
    assert_eq!(stored.command_for(page), Some(Command::GoToPage(1)));

    // A Mac user is shown Cmd.
    assert_eq!(on_mac.shown_as("Cmd"), "Cmd+Shift+Z");
    assert_eq!(on_mac.shown_as("Ctrl"), "Ctrl+Shift+Z");

    // Control is the system's on a Mac (Ctrl+click and friends): with it held there is no hotkey.
    assert_eq!(
        Hotkey::from_held(key("Z"), ModifiersState::CONTROL, true),
        None
    );
}

#[test]
fn off_a_mac_ctrl_is_the_primary_modifier_and_super_belongs_to_the_system() {
    assert_eq!(
        Hotkey::from_held(key("Z"), ModifiersState::CONTROL, false),
        Some(ctrl("Z"))
    );
    assert_eq!(
        Hotkey::from_held(key("Z"), ModifiersState::SUPER, false),
        None
    );
    assert_eq!(
        Hotkey::from_held(key("Z"), ModifiersState::empty(), false),
        Some(Hotkey::new(key("Z")))
    );
}

#[test]
fn assigning_moves_the_command_to_the_new_hotkey() {
    let mut hotkeys = Hotkeys::default();
    let f5 = Hotkey::new(key("F5"));
    assert_eq!(hotkeys.assign(Command::GoToPage(0), f5), Ok(()));
    assert_eq!(hotkeys.get(Command::GoToPage(0)), Some(f5));
    assert_eq!(hotkeys.command_for(f5), Some(Command::GoToPage(0)));
    assert_eq!(
        hotkeys.command_for(bare("1")),
        None,
        "the old hotkey is free"
    );
}

#[test]
fn a_command_with_no_hotkey_can_be_given_one() {
    let mut hotkeys = Hotkeys::default();
    let d = ctrl("D");
    assert_eq!(hotkeys.assign(Command::DefaultLayout, d), Ok(()));
    assert_eq!(hotkeys.command_for(d), Some(Command::DefaultLayout));
}

#[test]
fn a_conflict_names_the_other_command_and_cancel_changes_nothing() {
    let mut hotkeys = Hotkeys::default();
    let before = hotkeys.clone();
    assert_eq!(
        hotkeys.assign(Command::GoToPage(0), bare("2")),
        Err(Refused::Conflict(Command::GoToPage(1)))
    );
    assert_eq!(hotkeys, before, "cancelling leaves every hotkey as it was");
}

#[test]
fn replace_takes_the_hotkey_from_the_other_command() {
    let mut hotkeys = Hotkeys::default();
    assert_eq!(hotkeys.replace(Command::GoToPage(0), bare("2")), Ok(()));
    assert_eq!(hotkeys.command_for(bare("2")), Some(Command::GoToPage(0)));
    assert_eq!(hotkeys.get(Command::GoToPage(1)), None);
}

#[test]
fn reassigning_the_same_hotkey_is_not_a_conflict() {
    let mut hotkeys = Hotkeys::default();
    assert_eq!(hotkeys.assign(Command::GoToPage(0), bare("1")), Ok(()));
    assert_eq!(hotkeys, Hotkeys::default());
}

#[test]
fn reserved_keys_are_refused() {
    let mut hotkeys = Hotkeys::default();
    for hotkey in [
        Hotkey::new(key("Escape")),
        ctrl("Escape"),
        Hotkey::new(key("Enter")),
        Hotkey::new(key("Backspace")),
        Hotkey::new(key("Delete")),
    ] {
        assert_eq!(
            hotkeys.assign(Command::DefaultLayout, hotkey),
            Err(Refused::Reserved),
            "{hotkey}"
        );
        assert_eq!(
            hotkeys.replace(Command::DefaultLayout, hotkey),
            Err(Refused::Reserved)
        );
    }
    assert_eq!(
        hotkeys.assign(Command::DefaultLayout, ctrl("Enter")),
        Ok(()),
        "Enter with a modifier is free"
    );
}

#[test]
fn clearing_leaves_the_command_without_a_hotkey() {
    let mut hotkeys = Hotkeys::default();
    hotkeys.clear(Command::GoToPage(4));
    assert_eq!(hotkeys.get(Command::GoToPage(4)), None);
    assert_eq!(hotkeys.command_for(bare("5")), None);
}

#[test]
fn reset_puts_one_command_back_and_takes_its_default_from_whoever_had_it() {
    let mut hotkeys = Hotkeys::default();
    hotkeys
        .assign(Command::GoToPage(0), Hotkey::new(key("F1")))
        .unwrap();
    hotkeys.assign(Command::DefaultLayout, bare("1")).unwrap();
    hotkeys.reset(Command::GoToPage(0));
    assert_eq!(hotkeys.command_for(bare("1")), Some(Command::GoToPage(0)));
    assert_eq!(
        hotkeys.get(Command::DefaultLayout),
        None,
        "no two commands share a hotkey"
    );
}

#[test]
fn reset_all_puts_every_command_back() {
    let mut hotkeys = Hotkeys::default();
    hotkeys.clear(Command::GoToPage(0));
    hotkeys.replace(Command::DuplicatePage, bare("2")).unwrap();
    hotkeys.reset_all();
    assert_eq!(hotkeys, Hotkeys::default());
}

#[test]
fn the_file_round_trips() {
    let mut hotkeys = Hotkeys::default();
    hotkeys.clear(Command::GoToPage(2));
    hotkeys
        .replace(Command::DefaultLayout, ctrl_shift("9").with_alt())
        .unwrap();
    hotkeys
        .assign(Command::GoToPage(0), Hotkey::new(key("Slash")))
        .unwrap();
    assert_eq!(Hotkeys::from_text(&hotkeys.to_text()), hotkeys);
    assert_eq!(
        Hotkeys::from_text(&Hotkeys::default().to_text()),
        Hotkeys::default()
    );
}

#[test]
fn a_damaged_line_falls_back_to_that_commands_default() {
    let text = "hotkeys 1\n\
                page-go-1 F2\n\
                page-go-2 Ctrl+Banana\n\
                page-go-3\n\
                no-such-command F3\n\
                page-go-4 Escape\n\
                page-go-5 none\n";
    let hotkeys = Hotkeys::from_text(text);
    assert_eq!(
        hotkeys.get(Command::GoToPage(0)),
        Some(Hotkey::new(key("F2")))
    );
    assert_eq!(hotkeys.get(Command::GoToPage(1)), Some(bare("2")));
    assert_eq!(hotkeys.get(Command::GoToPage(2)), Some(bare("3")));
    assert_eq!(
        hotkeys.get(Command::GoToPage(3)),
        Some(bare("4")),
        "reserved"
    );
    assert_eq!(hotkeys.get(Command::GoToPage(4)), None);
}

#[test]
fn a_file_of_another_version_or_rubbish_gives_the_defaults() {
    assert_eq!(
        Hotkeys::from_text("hotkeys 2\npage-go-1 F2\n"),
        Hotkeys::default()
    );
    assert_eq!(Hotkeys::from_text("\u{0}\u{1}garbage"), Hotkeys::default());
    assert_eq!(Hotkeys::from_text(""), Hotkeys::default());
}

#[test]
fn a_hand_edited_file_that_shares_a_hotkey_keeps_the_defaults_for_the_clash() {
    // Go to page 1 is given Go to page 2's hotkey, which keeps it: the edit is dropped, not the default.
    let hotkeys = Hotkeys::from_text("hotkeys 1\npage-go-1 2\n");
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("2"))),
        Some(Command::GoToPage(1))
    );
    assert_eq!(
        hotkeys.get(Command::GoToPage(0)),
        Some(Hotkey::new(key("1")))
    );
    // Two edits on one hotkey: neither command takes it.
    let hotkeys = Hotkeys::from_text("hotkeys 1\npage-go-1 F4\npage-go-2 F4\n");
    assert_eq!(hotkeys, Hotkeys::default());
}

#[test]
fn a_saved_replace_reads_back_whichever_order_the_lines_are_in() {
    let mut hotkeys = Hotkeys::default();
    hotkeys.replace(Command::DuplicatePage, bare("1")).unwrap();
    let text = hotkeys.to_text();
    let mut lines: Vec<&str> = text.lines().collect();
    lines[1..].reverse();
    assert_eq!(Hotkeys::from_text(&lines.join("\n")), hotkeys);
}

#[test]
fn z_is_the_fit_toggle_by_default_and_can_be_changed_like_any_hotkey() {
    let mut hotkeys = Hotkeys::default();
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("Z"))),
        Some(Command::ZoomFit)
    );
    assert_eq!(Command::ZoomFit.label(), "Zoom: Fit / last zoom");
    hotkeys
        .assign(Command::ZoomFit, Hotkey::new(key("Z")).with_shift())
        .unwrap();
    assert_eq!(hotkeys.command_for(Hotkey::new(key("Z"))), None);
    hotkeys.clear(Command::ZoomFit);
    assert_eq!(hotkeys.get(Command::ZoomFit), None);
    hotkeys.reset(Command::ZoomFit);
    assert_eq!(hotkeys, Hotkeys::default());
    let mut saved = Hotkeys::default();
    saved.assign(Command::ZoomFit, ctrl("Y")).unwrap();
    assert_eq!(Hotkeys::from_text(&saved.to_text()), saved);
}

#[test]
fn ctrl_f_fills_the_window_by_default_and_can_be_changed_like_any_hotkey() {
    let mut hotkeys = Hotkeys::default();
    assert_eq!(hotkeys.command_for(ctrl("F")), Some(Command::FillWindow));
    assert_eq!(Command::FillWindow.label(), "Panel: fill the Window");
    assert_eq!(
        hotkeys.command_for(Hotkey::new(key("F"))),
        None,
        "F alone is not it"
    );
    hotkeys
        .assign(Command::FillWindow, Hotkey::new(key("F11")))
        .unwrap();
    assert_eq!(hotkeys.command_for(ctrl("F")), None);
    hotkeys.clear(Command::FillWindow);
    assert_eq!(hotkeys.get(Command::FillWindow), None);
    hotkeys.reset(Command::FillWindow);
    assert_eq!(hotkeys, Hotkeys::default());
    let mut saved = Hotkeys::default();
    saved.assign(Command::FillWindow, ctrl("Enter")).unwrap();
    assert_eq!(Hotkeys::from_text(&saved.to_text()), saved);
}

#[test]
fn the_legends_command_has_no_hotkey_until_one_is_given_and_it_round_trips() {
    let mut hotkeys = Hotkeys::default();
    assert_eq!(Command::ToggleLegends.label(), "Legends: show / hide");
    assert_eq!(hotkeys.get(Command::ToggleLegends), None);
    assert!(Command::all().contains(&Command::ToggleLegends));
    hotkeys.assign(Command::ToggleLegends, ctrl("L")).unwrap();
    assert_eq!(hotkeys.command_for(ctrl("L")), Some(Command::ToggleLegends));
    let saved = hotkeys.clone();
    assert_eq!(Hotkeys::from_text(&saved.to_text()), saved);
    hotkeys.clear(Command::ToggleLegends);
    assert_eq!(hotkeys.get(Command::ToggleLegends), None);
    hotkeys.assign(Command::ToggleLegends, ctrl("L")).unwrap();
    hotkeys.reset(Command::ToggleLegends);
    assert_eq!(hotkeys, Hotkeys::default(), "reset puts back no hotkey");
    hotkeys.assign(Command::ToggleLegends, ctrl("L")).unwrap();
    hotkeys.reset_all();
    assert_eq!(hotkeys, Hotkeys::default());
}

#[test]
fn reset_all_panels_is_a_command_with_no_default_hotkey() {
    let command = Command::ResetAllPanels;
    assert_eq!(command.id(), "panels-reset-all");
    assert_eq!(command.label(), "Panels: reset all to defaults");
    assert!(Command::all().contains(&command));
    assert_eq!(Hotkeys::default().get(command), None);
}

#[test]
fn reset_all_is_a_command_with_no_default_hotkey_listed_in_the_hotkeys_panel() {
    let command = Command::ResetAll;
    assert_eq!(command.id(), "layout-reset-all");
    assert_eq!(command.label(), "Layout: reset all");
    assert!(Command::all().contains(&command));
    assert_eq!(Hotkeys::default().get(command), None);
    let panel = scopecreep::hotkeys_panel::HotkeysPanel::default();
    let listed = panel.menu(&Hotkeys::default()).drop.entries.iter().any(
        |e| matches!(e, scopecreep::components::MenuEntry::Item(i) if i.label == command.label()),
    );
    assert!(listed, "the Hotkeys panel lists it");
    let mut hotkeys = Hotkeys::default();
    hotkeys.assign(command, ctrl("R")).unwrap();
    assert_eq!(
        Hotkeys::from_text(&hotkeys.to_text()),
        hotkeys,
        "a key given to it is kept"
    );
}

#[test]
fn save_and_load_all_pages_are_commands_with_no_default_hotkey_listed_in_the_hotkeys_panel() {
    for (command, id, label) in [
        (
            Command::SaveAllPages,
            "pages-save-all",
            "Layout: save all pages",
        ),
        (
            Command::LoadAllPages,
            "pages-load-all",
            "Layout: load all pages",
        ),
    ] {
        assert_eq!(command.id(), id);
        assert_eq!(command.label(), label);
        assert!(Command::all().contains(&command));
        assert_eq!(
            Hotkeys::default().get(command),
            None,
            "{label}: no default hotkey"
        );
        let panel = scopecreep::hotkeys_panel::HotkeysPanel::default();
        let listed =
            panel.menu(&Hotkeys::default()).drop.entries.iter().any(
                |e| matches!(e, scopecreep::components::MenuEntry::Item(i) if i.label == label),
            );
        assert!(listed, "the Hotkeys panel lists {label}");
    }
}

#[test]
fn the_help_commands_have_stable_ids_no_default_hotkey_and_can_be_given_one() {
    let help = [
        (Command::About, "help-about", "Help: About ScopeCreep"),
        (Command::Licence, "help-licence", "Help: Licence"),
        (Command::Changelog, "help-changelog", "Help: Changelog"),
        (Command::Website, "help-website", "Help: Website"),
        (
            Command::ReportProblem,
            "help-report-problem",
            "Help: Report a problem",
        ),
        (
            Command::CheckForUpdates,
            "help-check-for-updates",
            "Help: Check for updates",
        ),
        (
            Command::BuyMeACoffee,
            "help-buy-me-a-coffee",
            "Help: Buy Me a Coffee",
        ),
    ];
    for (command, id, label) in help {
        assert_eq!(command.id(), id);
        assert_eq!(command.label(), label);
        assert!(Command::all().contains(&command));
        assert_eq!(Hotkeys::default().get(command), None);
        let mut hotkeys = Hotkeys::default();
        hotkeys.assign(command, ctrl("H")).unwrap();
        assert_eq!(hotkeys.command_for(ctrl("H")), Some(command));
        assert_eq!(Hotkeys::from_text(&hotkeys.to_text()), hotkeys);
    }
}

#[test]
fn a_help_commands_label_is_help_and_its_menu_entry_without_the_ellipsis() {
    for command in Command::HELP {
        let entry = command.help_entry();
        assert!(!entry.is_empty());
        assert_eq!(
            command.label(),
            format!("Help: {}", entry.trim_end_matches('\u{2026}'))
        );
    }
    assert_eq!(Command::DefaultLayout.help_entry(), "");
}

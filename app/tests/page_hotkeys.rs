//! Page hotkeys at the pure seam (#336): bare digits go to a page, Ctrl+digit no longer does by default, a hotkey the
//! user set is kept, and Move page left and right are Commands with defaults that clash with nothing.
use scopecreep::commands::{Command, Hotkey, Hotkeys, Key};

fn key(name: &str) -> Key {
    Key::named(name).unwrap()
}

fn bare(name: &str) -> Hotkey {
    Hotkey::new(key(name))
}

fn ctrl(name: &str) -> Hotkey {
    Hotkey::ctrl(key(name))
}

#[test]
fn a_bare_digit_goes_to_that_page_and_ctrl_digit_no_longer_does_by_default() {
    let hotkeys = Hotkeys::default();
    for n in 1..=9usize {
        let name = n.to_string();
        assert_eq!(
            hotkeys.command_for(bare(&name)),
            Some(Command::GoToPage(n - 1))
        );
        assert_eq!(hotkeys.command_for(ctrl(&name)), None, "Ctrl+{n}");
    }
    assert_eq!(hotkeys.command_for(bare("0")), None, "there is no page 0");
    assert_eq!(hotkeys.command_for(bare("1").with_shift()), None);
}

#[test]
fn a_page_hotkey_the_user_set_is_kept_and_a_saved_ctrl_digit_is_their_choice() {
    // Only differences from the default are written, so nobody who kept the old defaults has a line to migrate:
    // they get the new defaults. A line that is there is a choice and stays.
    let hotkeys = Hotkeys::from_text("hotkeys 1\npage-go-2 Ctrl+2\npage-go-3 F4\npage-go-4 none\n");
    assert_eq!(hotkeys.get(Command::GoToPage(1)), Some(ctrl("2")));
    assert_eq!(hotkeys.get(Command::GoToPage(2)), Some(bare("F4")));
    assert_eq!(hotkeys.get(Command::GoToPage(3)), None);
    assert_eq!(hotkeys.get(Command::GoToPage(0)), Some(bare("1")));
    assert_eq!(hotkeys.get(Command::GoToPage(8)), Some(bare("9")));
}

#[test]
fn move_page_left_and_right_have_default_hotkeys_that_clash_with_nothing() {
    let hotkeys = Hotkeys::default();
    let left = hotkeys.get(Command::MovePageLeft).expect("a default");
    let right = hotkeys.get(Command::MovePageRight).expect("a default");
    assert_ne!(left, right);
    for (h, command) in [
        (left, Command::MovePageLeft),
        (right, Command::MovePageRight),
    ] {
        assert!(h.ctrl || h.alt, "never a bare key, so never a digit: {h:?}");
        assert!(!h.is_reserved());
        assert_eq!(hotkeys.command_for(h), Some(command));
    }
    let held: Vec<Hotkey> = Command::all()
        .into_iter()
        .filter_map(|c| hotkeys.get(c))
        .collect();
    for (i, h) in held.iter().enumerate() {
        assert!(!held[i + 1..].contains(h), "{h:?} is shared");
    }
}

#[test]
fn the_move_commands_are_named_and_kept_in_the_hotkeys_file_by_a_stable_id() {
    assert_eq!(Command::MovePageLeft.id(), "page-move-left");
    assert_eq!(Command::MovePageRight.id(), "page-move-right");
    assert_eq!(Command::MovePageLeft.label(), "Page: move left");
    assert_eq!(Command::MovePageRight.label(), "Page: move right");
    assert!(Command::all().contains(&Command::MovePageLeft));
    assert!(Command::all().contains(&Command::MovePageRight));
    let mut hotkeys = Hotkeys::default();
    hotkeys.assign(Command::MovePageLeft, bare("F6")).unwrap();
    let back = Hotkeys::from_text(&hotkeys.to_text());
    assert_eq!(back.get(Command::MovePageLeft), Some(bare("F6")));
}

#[test]
fn a_digit_typed_in_a_page_name_is_text() {
    // The Window gives every key to a name being typed before it asks the hotkeys (`App::key`), so with bare digits
    // as page hotkeys a "2" typed into a tab is a character of the name and the page does not change.
    let mut pages = scopecreep::pages::Pages::new(scopecreep::layout_tree::LayoutTree::empty(1));
    pages.new_empty(1);
    let mut rename = scopecreep::pages::PageRename::start(&pages, 0).unwrap();
    rename.type_text("2");
    assert_eq!(rename.text, "Default2");
    assert!(rename.accept(&mut pages));
    assert_eq!(pages.name(0), Some("Default2"));
    assert_eq!(pages.current(), 1, "the shown page did not change");
}

//! The menu bar at the pure UI seam (#147, spec #142): the bar's and a menu's size and hit area at 1x and 2x,
//! their states, opening, switching and closing, the Layout menu's entries (empty, in use, current) and that each
//! entry runs the command its shown hotkey runs, and the menus on a small Window.
use scopecreep::commands::{Command, Hotkey, Hotkeys, Key, native_shortcut};
use scopecreep::components::*;
use scopecreep::layout_tree::LayoutTree;
use scopecreep::links;
use scopecreep::menu_bar::{
    self, AllPagesAction, BarState, HELP, LAYOUT, LayoutMode, MenuAction, SETTINGS, Template, VIEW,
    help_menu, layout_menu, view_menu,
};
use scopecreep::style;

const SCALES: [f32; 2] = [1.0, 2.0];
const NAMES: [&str; 7] = [
    "Channel Viewer",
    "Waveform",
    "False Colour - Arri",
    "Vectorscope",
    "Saturation",
    "Skin Tone",
    "False Colour - Stops",
];

fn fills(prims: &[Prim]) -> Vec<[f32; 4]> {
    prims
        .iter()
        .filter_map(|p| match p {
            Prim::Rect { colour, .. } => Some(*colour),
            _ => None,
        })
        .collect()
}

fn text_colours(prims: &[Prim]) -> Vec<(String, [u8; 3])> {
    prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { text, colour, .. } => Some((text.clone(), *colour)),
            _ => None,
        })
        .collect()
}

fn items(menu: &menu_bar::Menu) -> Vec<(usize, MenuItem)> {
    menu.drop
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            MenuEntry::Item(item) => Some((i, item.clone())),
            _ => None,
        })
        .collect()
}

fn item(menu: &menu_bar::Menu, label: &str) -> (usize, MenuItem) {
    items(menu)
        .into_iter()
        .find(|(_, it)| it.label == label)
        .unwrap_or_else(|| panic!("no entry {label}"))
}

fn centre(r: [f32; 4]) -> [f32; 2] {
    [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
}

// ---- The bar ----

#[test]
fn the_bar_is_thin_and_its_titles_are_hit_where_drawn() {
    let bar = menu_bar::bar();
    for scale in SCALES {
        assert_eq!(MenuBar::height(scale), style::SPACE_MENU_BAR * scale);
        assert!(
            MenuBar::height(scale) <= BarKind::Top.height(scale),
            "no taller than the top bar"
        );
        let rects = bar.title_rects(0.0, 0.0, scale);
        assert_eq!(rects.len(), bar.titles.len());
        for (i, r) in rects.iter().enumerate() {
            assert_eq!(r[1], 0.0);
            assert_eq!(r[3], MenuBar::height(scale));
            assert_eq!(bar.hit(0.0, 0.0, centre(*r), scale), Some(i));
        }
        assert_eq!(
            bar.hit(
                0.0,
                0.0,
                [rects[0][0] + 1.0, MenuBar::height(scale) + 1.0],
                scale
            ),
            None,
            "below the bar"
        );
    }
}

#[test]
fn bar_titles_sit_side_by_side_and_scale_with_the_display() {
    let bar = MenuBar {
        titles: vec!["Layout".to_string(), "Settings".to_string()],
    };
    let one = bar.title_rects(0.0, 0.0, 1.0);
    let two = bar.title_rects(0.0, 0.0, 2.0);
    assert_eq!(one[0][0] + one[0][2], one[1][0], "no gap, no overlap");
    for (a, b) in one.iter().zip(&two) {
        for k in 0..4 {
            assert!((a[k] * 2.0 - b[k]).abs() < 1e-3);
        }
    }
}

#[test]
fn the_open_title_is_pressed_and_the_one_under_the_pointer_lit() {
    let bar = menu_bar::bar();
    for scale in SCALES {
        let quiet = fills(&bar.draw(0.0, 0.0, 800.0, None, None, scale));
        assert!(!quiet.contains(&style::rgba(style::STATE_HOVER)));
        assert!(!quiet.contains(&style::rgba(style::STATE_PRESSED)));
        let hover = fills(&bar.draw(0.0, 0.0, 800.0, None, Some(0), scale));
        assert!(hover.contains(&style::rgba(style::STATE_HOVER)));
        let open = fills(&bar.draw(0.0, 0.0, 800.0, Some(0), Some(0), scale));
        // The open title is a menu-coloured tab with the accent line at its foot (ADR 0044).
        assert!(open.contains(&style::rgba(style::SURFACE_MENU)));
        assert!(open.contains(&style::rgba(style::accent())));
        assert!(!open.contains(&style::rgba(style::STATE_HOVER)));
    }
}

// ---- Opening, switching and closing ----

#[test]
fn a_click_opens_a_menu_and_a_second_click_closes_it() {
    let mut bar = BarState::default();
    bar.click_title(LAYOUT);
    assert_eq!(bar.open, Some(LAYOUT));
    bar.click_title(LAYOUT);
    assert_eq!(bar.open, None);
}

#[test]
fn with_a_menu_open_moving_along_the_bar_opens_the_next() {
    let mut bar = BarState::default();
    bar.hover_title(1);
    assert_eq!(bar.open, None, "resting on a title opens nothing");
    bar.click_title(0);
    bar.hover_title(1);
    assert_eq!(bar.open, Some(1));
    bar.click_title(0);
    assert_eq!(bar.open, Some(0), "a click on another title opens it");
}

#[test]
fn close_shuts_the_open_menu() {
    let mut bar = BarState::default();
    bar.click_title(0);
    bar.close();
    assert_eq!(bar, BarState::default());
}

// ---- A dropped menu ----

fn sample() -> DropMenu {
    let mut off = MenuItem::new("Rename layout…", "");
    off.enabled = false;
    let mut on = MenuItem::new("1  Grade", "Ctrl+1");
    on.on = true;
    DropMenu {
        entries: vec![
            MenuEntry::Item(MenuItem::new("Default layout", "")),
            MenuEntry::Separator,
            MenuEntry::Item(on),
            MenuEntry::Heading("Save into".to_string()),
            MenuEntry::Item(off),
        ],
    }
}

#[test]
fn a_menu_drops_under_its_title_and_stays_in_the_window() {
    let menu = sample();
    for scale in SCALES {
        let title = [40.0 * scale, 0.0, 60.0 * scale, MenuBar::height(scale)];
        let window = [1280.0 * scale, 760.0 * scale];
        let r = menu.rect(title, window, scale);
        assert_eq!([r[0], r[1]], [title[0], title[3]]);
        assert_eq!([r[2], r[3]], menu.size(scale));
        assert!(r[2] >= style::SPACE_MENU_WIDTH * scale);
        let small = [300.0 * scale, 320.0 * scale];
        let r = menu.rect(
            [180.0 * scale, 0.0, 60.0 * scale, 24.0 * scale],
            small,
            scale,
        );
        assert!(r[0] >= 0.0 && r[0] + r[2] <= small[0] + 0.01);
        assert!(r[1] >= 0.0 && r[1] + r[3] <= small[1] + 0.01);
    }
}

#[test]
fn a_menu_is_rows_and_thin_separators_and_scales_with_the_display() {
    let menu = sample();
    for scale in SCALES {
        let area = menu.rect([0.0, 0.0, 10.0, 10.0], [4000.0, 4000.0], scale);
        let rows = menu.entry_rects(area, scale);
        assert_eq!(rows[0][3], style::SPACE_MENU_ROW * scale);
        assert_eq!(rows[1][3], style::SPACE_MENU_SEPARATOR * scale);
        assert_eq!(rows[0][1], area[1] + style::SPACE_MENU_PAD * scale);
        for pair in rows.windows(2) {
            assert!(
                (pair[0][1] + pair[0][3] - pair[1][1]).abs() < 1e-3,
                "rows touch"
            );
        }
        let last = rows.last().unwrap();
        assert!(
            (last[1] + last[3] + style::SPACE_MENU_PAD * scale - (area[1] + area[3])).abs() < 1e-3
        );
    }
}

#[test]
fn only_enabled_items_are_hit() {
    let menu = sample();
    for scale in SCALES {
        let area = menu.rect([0.0, 0.0, 10.0, 10.0], [4000.0, 4000.0], scale);
        let rows = menu.entry_rects(area, scale);
        assert_eq!(menu.hit(area, centre(rows[0]), scale), Some(0));
        assert_eq!(menu.hit(area, centre(rows[1]), scale), None, "separator");
        assert_eq!(menu.hit(area, centre(rows[2]), scale), Some(2));
        assert_eq!(menu.hit(area, centre(rows[3]), scale), None, "heading");
        assert_eq!(menu.hit(area, centre(rows[4]), scale), None, "disabled");
        assert_eq!(
            menu.hit(area, [area[0] - 1.0, rows[0][1] + 1.0], scale),
            None,
            "left of the menu"
        );
    }
}

#[test]
fn an_item_lights_on_hover_darkens_on_press_and_a_disabled_one_is_grey_and_never_lights() {
    let menu = sample();
    for scale in SCALES {
        let area = menu.rect([0.0, 0.0, 10.0, 10.0], [4000.0, 4000.0], scale);
        let quiet = fills(&menu.draw(area, None, false, scale));
        assert!(!quiet.contains(&style::rgba(style::STATE_HOVER)));
        assert!(
            fills(&menu.draw(area, Some(0), false, scale))
                .contains(&style::rgba(style::STATE_HOVER))
        );
        assert!(
            fills(&menu.draw(area, Some(0), true, scale))
                .contains(&style::rgba(style::STATE_PRESSED))
        );
        let disabled = menu.draw(area, Some(4), false, scale);
        assert!(!fills(&disabled).contains(&style::rgba(style::STATE_HOVER)));
        let texts = text_colours(&disabled);
        assert!(texts.contains(&("Rename layout…".to_string(), style::TEXT_DISABLED)));
        assert!(texts.contains(&("Default layout".to_string(), style::TEXT_PRIMARY)));
        assert!(
            texts.contains(&("Ctrl+1".to_string(), style::TEXT_SECONDARY)),
            "the hotkey beside its entry, quieter"
        );
        assert!(
            quiet.contains(&style::rgba(style::accent())),
            "the current entry is marked"
        );
    }
}

#[test]
fn an_entry_with_no_hotkey_draws_no_hotkey_text() {
    let menu = DropMenu {
        entries: vec![MenuEntry::Item(MenuItem::new("Back", ""))],
    };
    let area = menu.rect([0.0, 0.0, 10.0, 10.0], [4000.0, 4000.0], 1.0);
    assert_eq!(text_colours(&menu.draw(area, None, false, 1.0)).len(), 1);
}

#[test]
fn a_long_hotkey_widens_the_menu_so_name_and_key_never_meet() {
    let wide = DropMenu {
        entries: vec![MenuEntry::Item(MenuItem::new(
            "Save current layout into slot 9 for the grade",
            "Ctrl+Shift+Alt+Page Down",
        ))],
    };
    assert!(wide.size(1.0)[0] > style::SPACE_MENU_WIDTH);
}

// ---- The Layout menu ----

fn pages(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn the_layout_menu_lists_the_pages_then_what_to_do_with_them() {
    let menu = layout_menu(
        &pages(&["Default", "Pictures", "Scopes"]),
        1,
        &Hotkeys::default(),
        LayoutMode::Show,
    );
    let labels: Vec<String> = items(&menu).into_iter().map(|(_, i)| i.label).collect();
    assert_eq!(
        labels,
        [
            "1  Default",
            "2  Pictures",
            "3  Scopes",
            "New page from…",
            "Duplicate page",
            "Rename page",
            "Delete page",
            "Move page left",
            "Move page right",
            "Add panel…",
            "Close panel",
            "Auto layout",
            "Auto resize",
            "Undo layout change",
            "Default layout",
            "Save all pages…",
            "Load all pages…",
            "Save a copy of all pages to…",
            "Reset all…",
        ]
    );
}

#[test]
fn the_layout_menu_offers_reset_all_which_asks_first_and_a_tabs_menu_does_not() {
    let hk = Hotkeys::default();
    let names = pages(&["Default", "Pictures", "Scopes"]);
    let menu = layout_menu(&names, 1, &hk, LayoutMode::Show);
    let (i, reset) = item(&menu, "Reset all…");
    assert!(reset.enabled);
    assert_eq!(reset.hotkey, "", "no default hotkey");
    assert_eq!(menu.action(i), Some(MenuAction::Run(Command::ResetAll)));

    // A tab's right-click menu keeps the per-page entries only: the same rows, without Reset all, and with saving
    // the page clicked as a file (#353).
    let tab = menu_bar::tab_menu(&names, 1, &hk, true);
    let labels = |m: &menu_bar::Menu| -> Vec<String> {
        items(m).into_iter().map(|(_, i)| i.label).collect()
    };
    let mut expected = labels(&menu);
    expected.retain(|l| !l.contains("all"));
    expected.extend([
        "Save page…".to_string(),
        "Save a copy of page to…".to_string(),
    ]);
    assert_eq!(labels(&tab), expected);
    assert!(
        !tab.actions
            .contains(&Some(MenuAction::Run(Command::ResetAll))),
        "nothing in a tab's menu runs Reset all"
    );
}

#[test]
fn auto_resize_is_a_command_in_the_layout_menu_with_no_default_hotkey() {
    let hk = Hotkeys::default();
    let menu = layout_menu(&pages(&["Default"]), 0, &hk, LayoutMode::Show);
    let (i, resize) = item(&menu, "Auto resize");
    assert!(resize.enabled);
    assert_eq!(resize.hotkey, "");
    assert_eq!(menu.action(i), Some(MenuAction::Run(Command::AutoResize)));
    assert!(Command::all().contains(&Command::AutoResize));
    assert_eq!(hk.get(Command::AutoResize), None);
}

#[test]
fn auto_layout_is_a_command_in_the_layout_menu_with_no_default_hotkey() {
    let hk = Hotkeys::default();
    let menu = layout_menu(&pages(&["Default"]), 0, &hk, LayoutMode::Show);
    let (i, layout) = item(&menu, "Auto layout");
    assert!(layout.enabled);
    assert_eq!(layout.hotkey, "");
    assert_eq!(menu.action(i), Some(MenuAction::Run(Command::AutoLayout)));
    assert!(Command::all().contains(&Command::AutoLayout));
    assert_eq!(hk.get(Command::AutoLayout), None);
    assert_eq!(Command::AutoLayout.label(), "Page: auto layout");
}

#[test]
fn a_page_goes_to_itself_and_shows_the_hotkey_that_does_the_same() {
    let menu = layout_menu(
        &pages(&["Default", "Pictures"]),
        0,
        &Hotkeys::default(),
        LayoutMode::Show,
    );
    let (i, entry) = item(&menu, "2  Pictures");
    assert_eq!(menu.action(i), Some(MenuAction::Page(1)));
    assert_eq!(entry.hotkey, native_shortcut("2"));
    // A tenth page has no hotkey.
    let many: Vec<String> = (1..=10).map(|n| format!("P{n}")).collect();
    let menu = layout_menu(&many, 0, &Hotkeys::default(), LayoutMode::Show);
    let (i, tenth) = item(&menu, "10  P10");
    assert_eq!(tenth.hotkey, "");
    assert_eq!(menu.action(i), Some(MenuAction::Page(9)));
}

#[test]
fn the_current_page_is_marked() {
    let hk = Hotkeys::default();
    let marked = |current| {
        items(&layout_menu(
            &pages(&["Default", "Pictures", "Scopes"]),
            current,
            &hk,
            LayoutMode::Show,
        ))
        .into_iter()
        .filter(|(_, i)| i.on)
        .map(|(_, i)| i.label)
        .collect::<Vec<_>>()
    };
    assert_eq!(marked(0), ["1  Default"]);
    assert_eq!(marked(2), ["3  Scopes"]);
}

#[test]
fn delete_is_greyed_with_one_page_and_the_page_entries_are_commands() {
    let hk = Hotkeys::default();
    let one = layout_menu(&pages(&["Default"]), 0, &hk, LayoutMode::Show);
    let (i, delete) = item(&one, "Delete page");
    assert!(!delete.enabled);
    assert_eq!(one.action(i), None);
    let two = layout_menu(&pages(&["Default", "B"]), 0, &hk, LayoutMode::Show);
    let (i, delete) = item(&two, "Delete page");
    assert!(delete.enabled);
    assert_eq!(two.action(i), Some(MenuAction::Run(Command::DeletePage)));
    let (i, _) = item(&two, "Duplicate page");
    assert_eq!(two.action(i), Some(MenuAction::Run(Command::DuplicatePage)));
    let (i, _) = item(&two, "Rename page");
    assert_eq!(two.action(i), Some(MenuAction::RenamePage));
    let (i, _) = item(&two, "Default layout");
    assert_eq!(two.action(i), Some(MenuAction::Run(Command::DefaultLayout)));
    let (i, _) = item(&two, "New page from…");
    assert_eq!(two.action(i), Some(MenuAction::Mode(LayoutMode::NewFrom)));
}

#[test]
fn undo_is_greyed_when_there_is_nothing_to_undo() {
    let hk = Hotkeys::default();
    let names = pages(&["Default"]);
    let menu = menu_bar::layout_menu_with_undo(&names, 0, &hk, LayoutMode::Show, false);
    let (i, undo) = item(&menu, "Undo layout change");
    assert!(!undo.enabled);
    assert_eq!(menu.action(i), None);
}

#[test]
fn the_new_page_menu_lists_empty_all_panels_then_every_page_in_tab_order_and_goes_back() {
    let menu = layout_menu(
        &pages(&["Default", "Grade", "Look 2"]),
        1,
        &Hotkeys::default(),
        LayoutMode::NewFrom,
    );
    let labels: Vec<String> = items(&menu).into_iter().map(|(_, i)| i.label).collect();
    assert_eq!(
        labels,
        [
            "Empty",
            "All Panels",
            "Default",
            "Grade",
            "Look 2",
            "Browse…",
            "Back"
        ],
        "no built-in preset but All Panels; the pages as named, in tab order; then Browse... for a saved page"
    );
    for (label, template) in [
        ("Empty", Template::Empty),
        ("All Panels", Template::AllPanels),
        ("Default", Template::Page(0)),
        ("Grade", Template::Page(1)),
        ("Look 2", Template::Page(2)),
    ] {
        let (i, entry) = item(&menu, label);
        assert!(entry.enabled, "{label}");
        assert_eq!(menu.action(i), Some(MenuAction::NewPage(template)));
    }
    let (i, _) = item(&menu, "Back");
    assert_eq!(menu.action(i), Some(MenuAction::Mode(LayoutMode::Show)));
    // At 1x and 2x the menu fits under the bar of the smallest Window (which counts the largest menus).
    let [min_w, min_h] = scopecreep::layout::min_window(
        &LayoutTree::default_for(&NAMES),
        &menu_bar::largest_menus(),
    );
    for scale in SCALES {
        let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[LAYOUT];
        let window = [min_w * scale, min_h * scale];
        let r = menu.drop.rect(title, window, scale);
        assert!(r[1] + r[3] <= window[1] + 0.01, "fits at {scale}x");
    }
}

#[test]
fn the_new_page_menu_follows_pages_added_deleted_renamed_and_reordered() {
    let hk = Hotkeys::default();
    let labels = |names: &[&str]| -> Vec<String> {
        let menu = layout_menu(&pages(names), 0, &hk, LayoutMode::NewFrom);
        items(&menu).into_iter().map(|(_, i)| i.label).collect()
    };
    // Built from the pages each time it opens: a rename, a move and a delete show at once.
    assert_eq!(
        labels(&["Default"]),
        ["Empty", "All Panels", "Default", "Browse…", "Back"]
    );
    assert_eq!(
        labels(&["Default", "Grade"]),
        ["Empty", "All Panels", "Default", "Grade", "Browse…", "Back"]
    );
    assert_eq!(
        labels(&["Look", "Default"]),
        ["Empty", "All Panels", "Look", "Default", "Browse…", "Back"]
    );
    assert_eq!(
        labels(&["Default", "Grade 2"]),
        [
            "Empty",
            "All Panels",
            "Default",
            "Grade 2",
            "Browse…",
            "Back"
        ]
    );
    assert_eq!(
        labels(&["Default"]),
        ["Empty", "All Panels", "Default", "Browse…", "Back"]
    );
}

#[test]
fn the_new_page_menu_greys_every_way_to_make_a_page_at_the_limit_but_not_back() {
    let names: Vec<String> = (1..=scopecreep::pages::MAX_PAGES)
        .map(|i| format!("Page {i}"))
        .collect();
    let menu = layout_menu(&names, 0, &Hotkeys::default(), LayoutMode::NewFrom);
    for (i, entry) in items(&menu) {
        if entry.label == "Back" {
            assert!(entry.enabled);
            assert!(menu.action(i).is_some());
        } else {
            assert!(!entry.enabled, "{} is greyed", entry.label);
            assert_eq!(menu.action(i), None, "{} does nothing", entry.label);
        }
    }
    // One short of the limit, everything is on offer.
    let menu = layout_menu(
        &names[..names.len() - 1],
        0,
        &Hotkeys::default(),
        LayoutMode::NewFrom,
    );
    assert!(items(&menu).iter().all(|(_, e)| e.enabled));
}

#[test]
fn the_new_page_menu_has_no_built_in_preset_but_empty_and_all_panels() {
    let menu = layout_menu(
        &pages(&["Default"]),
        0,
        &Hotkeys::default(),
        LayoutMode::NewFrom,
    );
    for gone in [
        "Picture views",
        "Scopes",
        "Picture only",
        "Default layout (7 Panels)",
        "Copy of this page",
        "Empty page",
    ] {
        assert!(
            !items(&menu).iter().any(|(_, e)| e.label == gone),
            "{gone} is gone"
        );
    }
}

// ---- Saving and loading a page as a ScopeCreep file (#353) ----

#[test]
fn save_page_is_in_a_tabs_menu_and_nowhere_else() {
    let hk = Hotkeys::default();
    let names = pages(&["Default", "Exposure"]);
    let tab = menu_bar::tab_menu(&names, 1, &hk, true);
    let (i, save) = item(&tab, "Save page…");
    assert!(save.enabled);
    assert_eq!(save.hotkey, "");
    assert_eq!(tab.action(i), Some(MenuAction::SavePage));
    let (i, copy) = item(&tab, "Save a copy of page to…");
    assert_eq!(copy.hotkey, "");
    assert_eq!(tab.action(i), Some(MenuAction::SavePageCopy));
    // Not in the menu bar's Layout menu (it is about the page clicked), not a Command, not on a toolbar.
    let bar = layout_menu(&names, 1, &hk, LayoutMode::Show);
    assert!(!bar.actions.contains(&Some(MenuAction::SavePage)));
    for command in Command::all() {
        assert!(
            !command.label().contains("Save page"),
            "{}",
            command.label()
        );
    }
    use scopecreep::page_bar::{ADD_TOOLTIP, LAYOUT_TOOLTIP, PLUS_TOOLTIP, RESIZE_TOOLTIP};
    for tip in [PLUS_TOOLTIP, ADD_TOOLTIP, LAYOUT_TOOLTIP, RESIZE_TOOLTIP] {
        assert!(!tip.contains("Save") && !tip.contains("Load"), "{tip}");
    }
}

#[test]
fn the_new_page_menu_lists_saved_pages_after_your_own_then_browse() {
    let names = pages(&["Default", "Grade"]);
    let saved = pages(&["Bright room", "Client", "exposure"]);
    let menu = menu_bar::new_page_menu_with(&names, &saved);
    let rows: Vec<String> = menu
        .drop
        .entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Item(item) => Some(item.label.clone()),
            MenuEntry::Heading(h) => Some(format!("# {h}")),
            _ => None,
        })
        .collect();
    assert_eq!(
        rows,
        [
            "# New page from",
            "Empty",
            "All Panels",
            "Default",
            "Grade",
            "# Saved pages",
            "Bright room",
            "Client",
            "exposure",
            "Browse…",
            "Back",
        ]
    );
    for (label, template) in [
        ("Bright room", Template::Saved(0)),
        ("exposure", Template::Saved(2)),
        ("Browse…", Template::Browse),
    ] {
        let (i, _) = item(&menu, label);
        assert_eq!(
            menu.action(i),
            Some(MenuAction::NewPage(template)),
            "{label}"
        );
    }
    // With nothing saved yet the section still offers Browse...; the + list and Layout > New page from are one list.
    let empty = menu_bar::new_page_menu_with(&names, &[]);
    item(&empty, "Browse…");
    assert_eq!(
        layout_menu(&names, 0, &Hotkeys::default(), LayoutMode::NewFrom),
        empty
    );
    // At the most pages a saved page and Browse... are greyed like every other way to make a page.
    let full: Vec<String> = (1..=scopecreep::pages::MAX_PAGES)
        .map(|i| format!("Page {i}"))
        .collect();
    let menu = menu_bar::new_page_menu_with(&full, &saved);
    for label in ["Client", "Browse…"] {
        let (i, entry) = item(&menu, label);
        assert!(!entry.enabled, "{label}");
        assert_eq!(menu.action(i), None);
    }
}

#[test]
fn saving_a_page_asks_its_name_in_the_menu_and_a_name_in_use_asks_replace_with_cancel_first() {
    use menu_bar::{SaveAs, SaveNameAction};
    let mut save = SaveAs::new("Save page as", "Exposure");
    save.type_text(" 2/");
    save.type_text("bc");
    save.backspace();
    assert_eq!(save.text, "Exposure 2b", "a slash is not a name character");
    let menu = save.menu();
    let (_, field) = item(&menu, "Name");
    assert_eq!(field.hotkey, "Exposure 2b|");
    let (i, _) = item(&menu, "Save");
    assert_eq!(
        menu.action(i),
        Some(MenuAction::SaveName(SaveNameAction::Save))
    );
    assert_eq!(save.enter_takes(), SaveNameAction::Save);
    save.replacing = Some("exposure 2B".to_string());
    let menu = save.menu();
    let labels: Vec<String> = items(&menu).into_iter().map(|(_, i)| i.label).collect();
    assert_eq!(labels, ["Cancel", "Replace"], "Cancel first");
    assert!(matches!(
        &menu.drop.entries[0],
        MenuEntry::Heading(h) if h == "Replace 'exposure 2B'?"
    ));
    assert_eq!(save.enter_takes(), SaveNameAction::Cancel);
    let (i, _) = item(&menu, "Replace");
    assert_eq!(
        menu.action(i),
        Some(MenuAction::SaveName(SaveNameAction::Replace))
    );
    for _ in 0..40 {
        save.type_text("W");
    }
    assert_eq!(
        save.text.chars().count(),
        scopecreep::saved_list::NAME_LENGTH
    );
}

#[test]
fn every_entry_runs_the_command_its_shown_hotkey_runs() {
    // With changed hotkeys too: the menu follows them at once.
    let mut changed = Hotkeys::default();
    changed
        .assign(
            Command::DefaultLayout,
            Hotkey::ctrl(Key::named("D").unwrap()),
        )
        .unwrap();
    changed.clear(Command::GoToPage(3));
    changed
        .replace(
            Command::DuplicatePage,
            Hotkey::new(Key::named("F9").unwrap()),
        )
        .unwrap();
    let names = pages(&["A", "B", "C", "D", "E"]);
    for hotkeys in [Hotkeys::default(), changed] {
        let all_hotkeys: Vec<(String, Command)> = Command::all()
            .into_iter()
            .filter_map(|c| hotkeys.get(c).map(|h| (h.to_string(), c)))
            .collect();
        for mode in [LayoutMode::Show, LayoutMode::NewFrom] {
            let menu = layout_menu(&names, 0, &hotkeys, mode);
            for (i, entry) in items(&menu) {
                let command = match menu.action(i) {
                    Some(MenuAction::Run(command)) => command,
                    // A page entry goes to its page: the same as Go to page n.
                    Some(MenuAction::Page(page)) if page < 9 => Command::GoToPage(page),
                    // New page: Empty is the command of that name.
                    Some(MenuAction::NewPage(Template::Empty)) => Command::NewPage,
                    // A greyed entry (Move page left on the first page) runs nothing while it is greyed.
                    _ if !entry.enabled => continue,
                    _ => {
                        assert!(
                            entry.hotkey.is_empty(),
                            "{} shows a key but runs no command",
                            entry.label
                        );
                        continue;
                    }
                };
                let shown = hotkeys
                    .get(command)
                    .map(|h| h.to_string())
                    .unwrap_or_default();
                assert_eq!(entry.hotkey, shown, "{}", entry.label);
                if !shown.is_empty() {
                    let by_key = all_hotkeys
                        .iter()
                        .find(|(t, _)| *t == shown)
                        .map(|(_, c)| *c);
                    assert_eq!(
                        by_key,
                        Some(command),
                        "{}: the key runs the same command",
                        entry.label
                    );
                }
            }
        }
    }
}

#[test]
fn every_layout_menu_fits_the_smallest_window() {
    // The smallest the Window can be made counts the Layout menu with the most pages.
    let names: Vec<String> = (0..scopecreep::pages::MAX_PAGES)
        .map(|_| "A long page name here".to_string())
        .collect();
    let [min_w, min_h] = scopecreep::layout::min_window(
        &LayoutTree::default_for(&NAMES),
        &menu_bar::largest_menus(),
    );
    for scale in SCALES {
        let window = [min_w * scale, min_h * scale];
        let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[LAYOUT];
        for mode in [LayoutMode::Show, LayoutMode::NewFrom] {
            let menu = layout_menu(&names, 0, &Hotkeys::default(), mode);
            let r = menu.drop.rect(title, window, scale);
            assert!(
                r[0] >= 0.0 && r[0] + r[2] <= window[0] + 0.01,
                "{mode:?} fits across"
            );
            assert!(
                r[1] >= MenuBar::height(scale) - 0.01 && r[1] + r[3] <= window[1] + 0.01,
                "{mode:?} fits under the bar"
            );
        }
    }
}

// ---- The View menu (#191, spec #192) ----

#[test]
fn the_view_title_sits_between_layout_and_settings_and_is_hit_where_drawn() {
    let bar = menu_bar::bar();
    assert_eq!(bar.titles, ["Layout", "View", "Settings", "Help"]);
    assert_eq!((LAYOUT, VIEW, SETTINGS, HELP), (0, 1, 2, 3));
    for scale in SCALES {
        let rects = bar.title_rects(0.0, 0.0, scale);
        assert_eq!(rects.len(), 4);
        assert_eq!(rects[0][0] + rects[0][2], rects[1][0], "no gap");
        assert_eq!(rects[1][0] + rects[1][2], rects[2][0], "no gap");
        assert_eq!(rects[VIEW][3], MenuBar::height(scale));
        assert_eq!(bar.hit(0.0, 0.0, centre(rects[VIEW]), scale), Some(VIEW));
    }
    let (one, two) = (
        bar.title_rects(0.0, 0.0, 1.0)[VIEW],
        bar.title_rects(0.0, 0.0, 2.0)[VIEW],
    );
    for k in 0..4 {
        assert!((one[k] * 2.0 - two[k]).abs() < 1e-3, "doubles at 2x");
    }
}

#[test]
fn the_views_first_entry_shows_or_hides_the_legends_and_is_marked_when_every_legend_is_on() {
    let hotkeys = Hotkeys::default();
    for on in [false, true] {
        let menu = view_menu(&hotkeys, on);
        let (i, entry) = item(&menu, "Show legends");
        assert_eq!(i, 0, "the first entry");
        assert_eq!(entry.on, on);
        assert!(entry.enabled);
        assert_eq!(entry.hotkey, "", "no default hotkey");
        assert_eq!(
            menu.action(i),
            Some(MenuAction::Run(Command::ToggleLegends))
        );
        for scale in SCALES {
            let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[VIEW];
            let r = menu.drop.rect(title, [800.0 * scale, 600.0 * scale], scale);
            assert_eq!(r[0], title[0], "drops under its title");
            let row = menu.drop.entry_rects(r, scale)[0];
            let hit = menu.drop.hit(r, centre(row), scale);
            assert_eq!(hit, Some(0), "the entry is hit at {scale}x");
        }
    }
}

#[test]
fn the_views_entry_shows_the_hotkey_the_command_has() {
    let mut hotkeys = Hotkeys::default();
    hotkeys
        .assign(
            Command::ToggleLegends,
            Hotkey::ctrl(Key::named("L").unwrap()),
        )
        .unwrap();
    let (_, entry) = item(&view_menu(&hotkeys, true), "Show legends");
    assert_eq!(entry.hotkey, native_shortcut("Ctrl+L"));
}

#[test]
fn the_view_menu_is_among_the_menus_the_minimum_size_is_worked_out_from_with_its_widest_hotkey() {
    let menus = menu_bar::largest_menus();
    assert!(
        menus.iter().any(|m| m.entries.iter().any(|e| matches!(
            e,
            MenuEntry::Item(i) if i.label == "Show legends" && i.hotkey == native_shortcut("Ctrl+Shift+Alt+Page Down")
        ))),
        "{menus:?}"
    );
}

#[test]
fn the_settings_menu_offers_reset_all_panels_which_asks_first() {
    let menu = menu_bar::settings_menu();
    let (i, entry) = menu
        .drop
        .entries
        .iter()
        .enumerate()
        .find_map(|(i, e)| match e {
            MenuEntry::Item(it) if it.label == "Reset all Panels to defaults…" => {
                Some((i, it.clone()))
            }
            _ => None,
        })
        .expect("a Reset all Panels entry");
    assert!(entry.enabled);
    assert_eq!(entry.hotkey, "");
    assert_eq!(
        menu.action(i),
        Some(MenuAction::Run(Command::ResetAllPanels))
    );
}

#[test]
fn the_confirm_row_names_what_goes_back_and_offers_cancel_first_then_reset_at_1x_and_2x() {
    let menu = menu_bar::reset_confirm_menu();
    let headings: Vec<&str> = menu
        .drop
        .entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Heading(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        headings,
        [
            "Reset all Panels to defaults?",
            "Settings of every Panel on every page go back to default"
        ]
    );
    let items: Vec<(usize, String)> = menu
        .drop
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            MenuEntry::Item(it) => Some((i, it.label.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].1, "Cancel", "focus starts on Cancel");
    assert_eq!(items[1].1, "Reset");
    assert_eq!(menu.action(items[0].0), Some(MenuAction::CancelReset));
    assert_eq!(menu.action(items[1].0), Some(MenuAction::ConfirmReset));
    for scale in SCALES {
        let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[SETTINGS];
        let window = [800.0 * scale, 600.0 * scale];
        let r = menu.drop.rect(title, window, scale);
        assert!(
            r[0] + r[2] <= window[0] && r[1] + r[3] <= window[1],
            "fits at {scale}x"
        );
        let rows = menu.drop.entry_rects(r, scale);
        for (i, _) in &items {
            assert_eq!(menu.drop.hit(r, centre(rows[*i]), scale), Some(*i));
        }
        // The long line is not cut: the menu is wider than the text.
        assert!(
            r[2] >= text_width(headings[1], scale),
            "wide enough at {scale}x"
        );
    }
}

#[test]
fn reset_alls_confirm_row_names_the_saved_copy_and_offers_cancel_first_then_reset_at_1x_and_2x() {
    let menu = menu_bar::reset_all_confirm_menu();
    let headings: Vec<&str> = menu
        .drop
        .entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Heading(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        headings,
        [
            "Reset all pages?",
            "The seven pages and every Panel's settings go back to the shipped set",
            "Yours are kept as pages.before-reset",
        ]
    );
    let items: Vec<(usize, String)> = menu
        .drop
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| match e {
            MenuEntry::Item(it) => Some((i, it.label.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].1, "Cancel", "focus starts on Cancel");
    assert_eq!(items[1].1, "Reset");
    assert_eq!(menu.action(items[0].0), Some(MenuAction::CancelReset));
    assert_eq!(menu.action(items[1].0), Some(MenuAction::ConfirmResetAll));
    for scale in SCALES {
        let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[LAYOUT];
        let window = [800.0 * scale, 600.0 * scale];
        let r = menu.drop.rect(title, window, scale);
        assert!(
            r[0] + r[2] <= window[0] && r[1] + r[3] <= window[1],
            "fits at {scale}x"
        );
        let rows = menu.drop.entry_rects(r, scale);
        for (i, _) in &items {
            assert_eq!(menu.drop.hit(r, centre(rows[*i]), scale), Some(*i));
        }
        // The long line is not cut: the menu is wider than the text.
        assert!(
            r[2] >= text_width(headings[1], scale),
            "wide enough at {scale}x"
        );
    }
    assert!(
        menu_bar::largest_menus().contains(&menu.drop),
        "the Window's minimum size allows for it"
    );
}

// ---- The Help menu (#231, spec #230) ----

const REPO: &str = "https://github.com/TomZandt/ScopeCreep";

#[test]
fn help_is_the_last_title_after_settings() {
    let bar = menu_bar::bar();
    assert_eq!(bar.titles.last().map(String::as_str), Some("Help"));
    assert_eq!(HELP, SETTINGS + 1);
}

#[test]
fn the_help_menu_lists_its_entries_in_order_each_running_its_command() {
    let menu = help_menu(&Hotkeys::default());
    let want = [
        ("About ScopeCreep…", Command::About),
        ("Licence…", Command::Licence),
        ("Changelog…", Command::Changelog),
        ("Website", Command::Website),
        ("Report a problem…", Command::ReportProblem),
        ("Check for updates", Command::CheckForUpdates),
        ("Buy Me a Coffee…", Command::BuyMeACoffee),
    ];
    let got: Vec<String> = items(&menu).into_iter().map(|(_, it)| it.label).collect();
    assert_eq!(got, want.map(|(l, _)| l));
    for (label, command) in want {
        let (i, entry) = item(&menu, label);
        assert!(entry.enabled);
        assert_eq!(entry.hotkey, "", "no default hotkey");
        assert_eq!(menu.action(i), Some(MenuAction::Run(command)));
    }
}

#[test]
fn a_help_entry_shows_the_hotkey_it_is_given() {
    let mut hotkeys = Hotkeys::default();
    hotkeys
        .assign(Command::Website, Hotkey::ctrl(Key::named("H").unwrap()))
        .unwrap();
    let (_, entry) = item(&help_menu(&hotkeys), "Website");
    assert_eq!(entry.hotkey, native_shortcut("Ctrl+H"));
}

#[test]
fn each_link_command_gives_its_address() {
    let at = |c| links::address(c);
    assert_eq!(
        at(Command::Licence).as_deref(),
        Some(format!("{REPO}/blob/main/LICENSING.md").as_str())
    );
    assert_eq!(
        at(Command::Changelog).as_deref(),
        Some(format!("{REPO}/blob/main/CHANGELOG.md").as_str())
    );
    assert_eq!(
        at(Command::Website).as_deref(),
        Some("https://www.tomzandtvalentine.co.uk/")
    );
    assert_eq!(
        at(Command::CheckForUpdates).as_deref(),
        Some(format!("{REPO}/releases").as_str())
    );
    assert_eq!(
        at(Command::BuyMeACoffee).as_deref(),
        Some("https://www.buymeacoffee.com/tomzandtvalentine")
    );
    assert_eq!(at(Command::DefaultLayout), None, "not a link");
}

#[test]
fn report_a_problem_is_not_a_plain_link_it_opens_the_preview() {
    assert_eq!(links::address(Command::ReportProblem), None);
}

#[test]
fn the_help_menu_fits_a_small_window_at_1x_and_2x() {
    let menu = help_menu(&Hotkeys::default());
    for scale in SCALES {
        let window = [1015.0 * scale, 645.0 * scale];
        let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[HELP];
        let r = menu.drop.rect(title, window, scale);
        assert!(r[0] >= 0.0 && r[0] + r[2] <= window[0] + 0.01, "across");
        assert!(r[1] + r[3] <= window[1] + 0.01, "down");
        for (i, _) in items(&menu) {
            let row = menu.drop.entry_rects(r, scale)[i];
            assert_eq!(menu.drop.hit(r, centre(row), scale), Some(i));
        }
    }
    assert!(
        menu_bar::largest_menus().contains(&menu.drop),
        "the Window's least size is checked against it"
    );
}

#[test]
fn a_menu_taller_than_the_cap_flows_into_a_second_column_with_every_row_hit() {
    let long = DropMenu {
        entries: (0..40)
            .map(|i| MenuEntry::Item(MenuItem::new(&format!("Entry {i}"), "")))
            .collect(),
    };
    let one = DropMenu {
        entries: long.entries[..5].to_vec(),
    };
    for scale in SCALES {
        let [w1, h1] = one.size(scale);
        let [w, h] = long.size(scale);
        assert!(w >= 2.0 * w1 - 0.01, "a second column is as wide again");
        assert!(h <= style::SPACE_MENU_MAX_HEIGHT * scale + 2.0 * style::SPACE_MENU_PAD * scale);
        assert!(h > h1);
        let area = [0.0, 0.0, w, h];
        for (i, r) in long.entry_rects(area, scale).into_iter().enumerate() {
            assert!(r[0] >= 0.0 && r[0] + r[2] <= w + 0.01 && r[1] + r[3] <= h + 0.01);
            assert_eq!(long.hit(area, centre(r), scale), Some(i));
        }
    }
}

// ---- The quiet strip after a crash (#278, spec #264, ADR 0054) ----

mod crash_strip {
    use scopecreep::build_info::Build;
    use scopecreep::crash::{self, CrashStrip, StripHit};
    use scopecreep::report::Machine;
    use scopecreep::report_preview::ReportPreview;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("scopecreep-strip-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn machine() -> Machine {
        Machine {
            os: "Linux".into(),
            os_version: "6".into(),
            cpu: "cpu".into(),
            gpu: "gpu".into(),
            driver: "d".into(),
            backend: "Vulkan".into(),
            sender: "connected".into(),
            extra: vec![],
            home: "/home/colourist".into(),
            user: "colourist".into(),
        }
    }

    fn crash_once(dir: &std::path::Path) {
        crash::write(
            dir,
            &Build::current(),
            &machine(),
            "",
            "   0: scopecreep::boom\n             at /home/colourist/Grades/Smith Film/src/lib.rs:7",
        )
        .unwrap();
    }

    fn centre(r: [f32; 4]) -> [f32; 2] {
        [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]
    }

    #[test]
    fn no_crash_means_no_strip() {
        assert!(crash::take_unseen(&folder("none")).is_none());
    }

    #[test]
    fn the_strip_is_shown_once_per_crash() {
        let dir = folder("once");
        crash_once(&dir);
        assert!(
            crash::take_unseen(&dir).is_some(),
            "the next launch shows it"
        );
        assert!(
            crash::take_unseen(&dir).is_none(),
            "and the one after does not"
        );
        crash_once(&dir);
        assert!(
            crash::take_unseen(&dir).is_some(),
            "a new crash is shown again"
        );
    }

    #[test]
    fn dismiss_closes_the_strip_and_a_click_elsewhere_passes_through() {
        let dir = folder("dismiss");
        crash_once(&dir);
        let strip = CrashStrip::new(crash::take_unseen(&dir).unwrap());
        for scale in [1.0, 2.0] {
            let window = [1420.0 * scale, 800.0 * scale];
            let l = strip.layout(window, scale);
            assert!(l.area[3] < window[1] / 4.0, "a strip, not a dialog");
            assert_eq!(
                strip.hit(window, centre(l.dismiss), scale),
                Some(StripHit::Dismiss)
            );
            assert_eq!(
                strip.hit(window, centre(l.report), scale),
                Some(StripHit::Report)
            );
            assert_eq!(
                strip.hit(window, [window[0] / 2.0, 10.0 * scale], scale),
                None,
                "not modal: the Window behind still takes clicks"
            );
        }
    }

    #[test]
    fn report_opens_the_preview_with_the_backtrace_and_no_path_or_name() {
        let dir = folder("report");
        crash_once(&dir);
        let crash = crash::take_unseen(&dir).unwrap();
        let preview = ReportPreview::for_crash(Build::current(), machine(), String::new(), &crash);
        let text = preview.report().text;
        assert!(
            text.contains("## Backtrace") && text.contains("scopecreep::boom"),
            "{text}"
        );
        for secret in ["colourist", "Smith Film", "/home"] {
            assert!(!text.contains(secret), "{secret} leaked: {text}");
        }
        let file = std::fs::read_dir(dir.join("crashes"))
            .unwrap()
            .filter_map(|e| e.ok())
            .find(|e| e.path().extension().is_some_and(|x| x == "md"))
            .unwrap();
        let saved = std::fs::read_to_string(file.path()).unwrap();
        assert!(saved.contains("## Diagnostics") && saved.contains("## Backtrace"));
        assert!(!saved.contains("colourist") && !saved.contains("Smith Film"));
    }

    #[test]
    fn only_the_last_few_crash_reports_are_kept() {
        let dir = folder("keep");
        for _ in 0..(crash::KEEP + 4) {
            crash_once(&dir);
        }
        let n = std::fs::read_dir(dir.join("crashes"))
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .path()
                    .extension()
                    .is_some_and(|x| x == "md")
            })
            .count();
        assert_eq!(n, crash::KEEP);
    }
}

// ---- Save and load all pages (#354) ----

/// The headings (quiet lines) of a menu, in order.
fn headings(menu: &menu_bar::Menu) -> Vec<String> {
    menu.drop
        .entries
        .iter()
        .filter_map(|e| match e {
            MenuEntry::Heading(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn save_and_load_all_pages_are_under_layout_not_in_a_tabs_menu_and_have_no_default_hotkey() {
    let hk = Hotkeys::default();
    let names = pages(&["Default", "Pictures"]);
    let menu = layout_menu(&names, 0, &hk, LayoutMode::Show);
    for (label, action) in [
        ("Save all pages…", MenuAction::Run(Command::SaveAllPages)),
        ("Load all pages…", MenuAction::Run(Command::LoadAllPages)),
        (
            "Save a copy of all pages to…",
            MenuAction::AllPages(AllPagesAction::SaveCopy),
        ),
    ] {
        let (i, entry) = item(&menu, label);
        assert!(entry.enabled);
        assert_eq!(entry.hotkey, "", "{label}: no default hotkey");
        assert_eq!(menu.action(i), Some(action));
    }
    let tab = menu_bar::tab_menu(&names, 0, &hk, true);
    assert!(
        items(&tab)
            .iter()
            .all(|(_, i)| !i.label.contains("all pages")),
        "a tab's menu is about its page, not the whole set"
    );
}

#[test]
fn load_all_pages_lists_the_saved_sets_a_to_z_with_what_each_holds_then_browse_and_back() {
    let files = vec![
        (
            "Room A".to_string(),
            "4 pages: Default, Colour, Exposure, …".to_string(),
        ),
        (
            "suite B".to_string(),
            "2 pages: Default, Colour".to_string(),
        ),
    ];
    let menu = menu_bar::load_all_menu(&files);
    assert_eq!(headings(&menu)[0], "Load all pages");
    let rows = items(&menu);
    let labels: Vec<&str> = rows.iter().map(|(_, i)| i.label.as_str()).collect();
    assert_eq!(labels, ["Room A", "suite B", "Browse…", "Back"]);
    assert_eq!(rows[0].1.hotkey, "4 pages", "what it holds, in brief");
    assert_eq!(
        menu.action(rows[1].0),
        Some(MenuAction::AllPages(AllPagesAction::Load(1)))
    );
    assert_eq!(
        menu.action(rows[2].0),
        Some(MenuAction::AllPages(AllPagesAction::Browse))
    );
    assert_eq!(
        menu.action(rows[3].0),
        Some(MenuAction::Mode(LayoutMode::Show))
    );
}

#[test]
fn save_all_pages_asks_for_a_name_as_save_page_does_and_a_name_in_use_asks_replace_with_cancel_first()
 {
    let mut save = menu_bar::SaveAs::new(menu_bar::SAVE_ALL_HEADING, "All pages");
    let menu = save.menu();
    assert_eq!(headings(&menu), ["Save all pages as"]);
    assert_eq!(
        items(&menu)[0].1.hotkey,
        "All pages|",
        "the name being typed, with a caret"
    );
    assert_eq!(save.enter_takes(), menu_bar::SaveNameAction::Save);
    save.replacing = Some("All pages".to_string());
    let confirm = save.menu();
    assert_eq!(headings(&confirm), ["Replace 'All pages'?"]);
    let labels: Vec<String> = items(&confirm).into_iter().map(|(_, i)| i.label).collect();
    assert_eq!(labels, ["Cancel", "Replace"], "focus starts on Cancel");
    assert_eq!(save.enter_takes(), menu_bar::SaveNameAction::Cancel);
}

#[test]
fn load_all_pages_confirm_row_says_what_it_replaces_names_previous_pages_and_offers_cancel_first() {
    let incoming = pages(&["Default", "Colour", "Exposure", "Skin", "Night"]);
    let menu = menu_bar::load_all_confirm_menu(7, &incoming);
    assert_eq!(
        headings(&menu),
        [
            "Load all pages?",
            "Replaces your 7 pages with 5: Default, Colour, Exposure, …",
            "Your current pages are kept as previous-pages.scopecreep",
        ]
    );
    let rows = items(&menu);
    let labels: Vec<&str> = rows.iter().map(|(_, i)| i.label.as_str()).collect();
    assert_eq!(labels, ["Cancel", "Load"], "focus starts on Cancel");
    assert_eq!(
        menu.action(rows[0].0),
        Some(MenuAction::AllPages(AllPagesAction::Cancel))
    );
    assert_eq!(
        menu.action(rows[1].0),
        Some(MenuAction::AllPages(AllPagesAction::ConfirmLoad))
    );
    // Nine pages with the longest names still fit, wide enough not to cut a line, at 1x and 2x.
    let long = "W".repeat(scopecreep::layouts::NAME_LENGTH);
    let menu = menu_bar::load_all_confirm_menu(9, &vec![long; 9]);
    for scale in SCALES {
        let title = menu_bar::bar().title_rects(0.0, 0.0, scale)[LAYOUT];
        let window = [1420.0 * scale, 764.0 * scale];
        let r = menu.drop.rect(title, window, scale);
        assert!(
            r[0] + r[2] <= window[0] && r[1] + r[3] <= window[1],
            "fits at {scale}x"
        );
        let rows = menu.drop.entry_rects(r, scale);
        for (i, _) in items(&menu) {
            assert_eq!(menu.drop.hit(r, centre(rows[i]), scale), Some(i));
        }
    }
}

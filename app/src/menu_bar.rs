//! The menu bar's behaviour (#147, spec #142): which menu is open, and what the Layout menu lists and does. Pure:
//! no GPU, no window. The drawing is the style components' [`MenuBar`] and [`DropMenu`]; every entry that does
//! something runs a [`Command`] from the command table, so it does what its hotkey does, and shows that hotkey.
use crate::commands::{Command, Hotkeys};
use crate::components::{DropMenu, MenuBar, MenuEntry, MenuItem};

/// The menus on the bar, left to right.
pub const LAYOUT: usize = 0;
pub const VIEW: usize = 1;
pub const SETTINGS: usize = 2;
pub const HELP: usize = 3;

/// The menu bar's titles.
pub fn bar() -> MenuBar {
    MenuBar {
        titles: vec![
            "Layout".to_string(),
            "View".to_string(),
            "Settings".to_string(),
            "Help".to_string(),
        ],
    }
}

/// Which menu is open. Menus open on a click on their title and close on a second click, a click elsewhere or
/// Escape; while one is open, resting on another title opens that one instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarState {
    pub open: Option<usize>,
}

impl BarState {
    /// A click on title `title`: opens its menu, or closes it when it is the open one.
    pub fn click_title(&mut self, title: usize) {
        self.open = if self.open == Some(title) {
            None
        } else {
            Some(title)
        };
    }

    /// The pointer moved onto title `title`: with a menu open, that menu opens instead.
    pub fn hover_title(&mut self, title: usize) {
        if self.open.is_some() {
            self.open = Some(title);
        }
    }

    pub fn close(&mut self) {
        self.open = None;
    }
}

/// What the Layout menu is showing: the pages and what to do with them, or the templates a new page can start from
/// (the menu's own entries switch between them, so no click needs a modifier), or the Add list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutMode {
    #[default]
    Show,
    /// "New page from": Empty, All Panels, then each page as a preset (ADR 0041, #212, #341).
    NewFrom,
    /// The list of displays to add as a Panel (ADR 0038, #206).
    Add,
}

/// What a new page starts from (ADR 0041, #341).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Template {
    /// No Panel at all.
    Empty,
    /// Every display the Window has, arranged for the footage (#215).
    AllPanels,
    /// A copy of page `.0` (the Duplicate page operation), with each Panel's settings, Chart mode and Link.
    Page(usize),
    /// Saved page `.0` of the saved pages list, A to Z, loaded as a new page (#353).
    Saved(usize),
    /// A page file the system's file dialog picks, loaded as a new page (#353).
    Browse,
}

/// What a click on a menu entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    /// Run a command, as its hotkey does, and close the menu.
    Run(Command),
    /// Switch the Layout menu to other entries; it stays open.
    Mode(LayoutMode),
    /// Go to page `.0` and close the menu.
    Page(usize),
    /// A new page from a template.
    NewPage(Template),
    /// Start typing a new name for the current page in its tab, and close the menu.
    RenamePage,
    /// Save the current page into the saved pages: its name is asked in the menu (#353).
    SavePage,
    /// Save a copy of the current page to a file the system's file dialog names (#353).
    SavePageCopy,
    /// Something in the menu that asks a saved file's name ([`SaveAs`]).
    SaveName(SaveNameAction),
    /// Add Panel `.0` to the page.
    Add(usize),
    /// Turn "Check for updates at start-up" on or off (#245).
    ToggleUpdateCheck,
    /// Show the Hotkeys panel in place of the Settings menu.
    OpenHotkeys,
    /// Reset all Panels was confirmed (#228).
    ConfirmReset,
    /// Reset all was confirmed (#349).
    ConfirmResetAll,
    /// Reset all Panels or Reset all was cancelled: the menu closes.
    CancelReset,
    /// Something in the Hotkeys panel.
    Hotkeys(crate::hotkeys_panel::PanelAction),
    /// Show the Appearance panel in place of the Settings menu.
    OpenAppearance,
    /// Something in the Appearance panel.
    Appearance(crate::appearance_panel::AppearanceAction),
    /// Something in Save all pages or Load all pages (#354).
    AllPages(AllPagesAction),
}

/// What a click in Save all pages or Load all pages does (#354, spec #350).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllPagesAction {
    /// Save a copy of all pages to... a file the system's file dialog names.
    SaveCopy,
    /// Load the saved set at this place in the Load all pages list (it asks first).
    Load(usize),
    /// Pick a file to load with the system's file dialog (it asks first).
    Browse,
    /// The confirm row said Load: the file's pages replace the user's.
    ConfirmLoad,
    /// The confirm row was cancelled: the menu closes, nothing loaded.
    Cancel,
}

/// A menu with what each entry does (`None` for a separator, a heading or a disabled entry).
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub drop: DropMenu,
    pub actions: Vec<Option<MenuAction>>,
}

impl Menu {
    pub(crate) fn new() -> Menu {
        Menu {
            drop: DropMenu {
                entries: Vec::new(),
            },
            actions: Vec::new(),
        }
    }

    /// Add an entry; its action is dropped when it is not an enabled item.
    pub(crate) fn push(&mut self, entry: MenuEntry, action: Option<MenuAction>) {
        let usable = matches!(&entry, MenuEntry::Item(item) if item.enabled);
        self.drop.entries.push(entry);
        self.actions.push(action.filter(|_| usable));
    }

    /// What clicking entry `entry` does.
    pub fn action(&self, entry: usize) -> Option<MenuAction> {
        self.actions.get(entry).copied().flatten()
    }
}

fn hotkey_text(hotkeys: &Hotkeys, command: Command) -> String {
    hotkeys
        .get(command)
        .map_or_else(String::new, |h| h.to_string())
}

/// The Layout menu (ADR 0041, #212).
///
/// - Show: every page (the current one marked, the first nine with their number key beside them), then New page
///   from, Duplicate page, Rename page and Delete page (greyed with one page), Move page left and right (greyed at the
///   ends), then Add panel, Close panel,
///   Undo layout change and Default layout, then the whole set: Save all pages, Load all pages, Save a copy of all
///   pages to (#354) and Reset all (ADR 0041 addendum, #349).
/// - NewFrom: [`new_page_menu`], then "Back".
pub fn layout_menu(names: &[String], current: usize, hotkeys: &Hotkeys, mode: LayoutMode) -> Menu {
    layout_menu_with_undo(names, current, hotkeys, mode, true)
}

/// [`layout_menu`] that knows whether there is a layout change to undo: "Undo layout change" is greyed when not.
/// ([`layout_menu`] itself shows it enabled, for the menus that only measure sizes.)
pub fn layout_menu_with_undo(
    names: &[String],
    current: usize,
    hotkeys: &Hotkeys,
    mode: LayoutMode,
    can_undo: bool,
) -> Menu {
    layout_entries(names, current, hotkeys, mode, can_undo, true)
}

/// A page tab's right-click menu (#224, ADR 0042): the Layout menu's entries for that page, without the entries
/// about every page, not the one clicked: Save all pages, Load all pages, Save a copy of all pages and Reset all
/// (#349, #354).
pub fn tab_menu(names: &[String], current: usize, hotkeys: &Hotkeys, can_undo: bool) -> Menu {
    layout_entries(names, current, hotkeys, LayoutMode::Show, can_undo, false)
}

fn layout_entries(
    names: &[String],
    current: usize,
    hotkeys: &Hotkeys,
    mode: LayoutMode,
    can_undo: bool,
    reset_all: bool,
) -> Menu {
    let mut menu = Menu::new();
    let item = |label: String, command: Option<Command>, enabled: bool, on: bool| {
        MenuEntry::Item(MenuItem {
            label,
            hotkey: command.map_or_else(String::new, |c| hotkey_text(hotkeys, c)),
            enabled,
            on,
        })
    };
    match mode {
        // The Add list is [`add_menu`], which needs to know what is on the page; as a mode it opens as Show.
        LayoutMode::Show | LayoutMode::Add => {
            for (i, name) in names.iter().enumerate() {
                let command = (i < crate::pages::NUMBERED).then_some(Command::GoToPage(i));
                menu.push(
                    item(format!("{}  {}", i + 1, name), command, true, i == current),
                    Some(MenuAction::Page(i)),
                );
            }
            menu.push(MenuEntry::Separator, None);
            menu.push(
                item("New page from…".to_string(), None, true, false),
                Some(MenuAction::Mode(LayoutMode::NewFrom)),
            );
            menu.push(
                item(
                    "Duplicate page".to_string(),
                    Some(Command::DuplicatePage),
                    true,
                    false,
                ),
                Some(MenuAction::Run(Command::DuplicatePage)),
            );
            menu.push(
                item("Rename page".to_string(), None, true, false),
                Some(MenuAction::RenamePage),
            );
            menu.push(
                item(
                    "Delete page".to_string(),
                    Some(Command::DeletePage),
                    names.len() > 1,
                    false,
                ),
                Some(MenuAction::Run(Command::DeletePage)),
            );
            for (label, command, enabled) in [
                ("Move page left", Command::MovePageLeft, current > 0),
                (
                    "Move page right",
                    Command::MovePageRight,
                    current + 1 < names.len(),
                ),
            ] {
                menu.push(
                    item(label.to_string(), Some(command), enabled, false),
                    Some(MenuAction::Run(command)),
                );
            }
            menu.push(MenuEntry::Separator, None);
            for (label, command, enabled) in [
                ("Add panel…", Command::AddPanel, true),
                ("Close panel", Command::ClosePanel, true),
                ("Auto layout", Command::AutoLayout, true),
                ("Auto resize", Command::AutoResize, true),
                ("Undo layout change", Command::UndoLayout, can_undo),
                ("Default layout", Command::DefaultLayout, true),
            ] {
                menu.push(
                    item(label.to_string(), Some(command), enabled, false),
                    Some(MenuAction::Run(command)),
                );
            }
            if !reset_all {
                // A tab's menu is about the page clicked: it can be kept as a file (#353).
                menu.push(MenuEntry::Separator, None);
                menu.push(
                    item("Save page\u{2026}".to_string(), None, true, false),
                    Some(MenuAction::SavePage),
                );
                menu.push(
                    item(
                        "Save a copy of page to\u{2026}".to_string(),
                        None,
                        true,
                        false,
                    ),
                    Some(MenuAction::SavePageCopy),
                );
            }
            if reset_all {
                menu.push(MenuEntry::Separator, None);
                for (label, command) in [
                    ("Save all pages\u{2026}", Command::SaveAllPages),
                    ("Load all pages\u{2026}", Command::LoadAllPages),
                ] {
                    menu.push(
                        item(label.to_string(), Some(command), true, false),
                        Some(MenuAction::Run(command)),
                    );
                }
                menu.push(
                    item(
                        "Save a copy of all pages to\u{2026}".to_string(),
                        None,
                        true,
                        false,
                    ),
                    Some(MenuAction::AllPages(AllPagesAction::SaveCopy)),
                );
                menu.push(
                    item(
                        "Reset all\u{2026}".to_string(),
                        Some(Command::ResetAll),
                        true,
                        false,
                    ),
                    Some(MenuAction::Run(Command::ResetAll)),
                );
            }
        }
        LayoutMode::NewFrom => return new_page_menu(names),
    }
    menu
}

/// The New page list (ADR 0041, #341) with no saved pages: [`new_page_menu_with`].
pub fn new_page_menu(names: &[String]) -> Menu {
    new_page_menu_with(names, &[])
}

/// The New page list (ADR 0041, #341): Empty, All Panels, then one entry for each page, named as the page is named,
/// in tab order; choosing one makes a copy of that page. Then the Saved pages (#353): each page file in the saved
/// list (`saved`, A to Z), loaded as a new page, and Browse... for one from elsewhere. Built from `names` and `saved`
/// each time the menu opens, so it is right after pages are added, deleted, renamed or moved, or a page is saved. At
/// the most pages ([`crate::pages::MAX_PAGES`]) every way to make one is greyed; "Back" (to the Layout menu) is not.
pub fn new_page_menu_with(names: &[String], saved: &[String]) -> Menu {
    let full = names.len() >= crate::pages::MAX_PAGES;
    let mut menu = Menu::new();
    let entry = |label: &str| {
        MenuEntry::Item(MenuItem {
            label: label.to_string(),
            hotkey: String::new(),
            enabled: !full,
            on: false,
        })
    };
    menu.push(MenuEntry::Heading("New page from".to_string()), None);
    menu.push(entry("Empty"), Some(MenuAction::NewPage(Template::Empty)));
    menu.push(
        entry(crate::page_templates::ALL_PANELS),
        Some(MenuAction::NewPage(Template::AllPanels)),
    );
    if !names.is_empty() {
        menu.push(MenuEntry::Separator, None);
    }
    for (i, name) in names.iter().enumerate() {
        menu.push(entry(name), Some(MenuAction::NewPage(Template::Page(i))));
    }
    menu.push(MenuEntry::Separator, None);
    menu.push(MenuEntry::Heading(SAVED_PAGES.to_string()), None);
    for (i, name) in saved.iter().enumerate() {
        menu.push(entry(name), Some(MenuAction::NewPage(Template::Saved(i))));
    }
    menu.push(
        entry("Browse\u{2026}"),
        Some(MenuAction::NewPage(Template::Browse)),
    );
    menu.push(MenuEntry::Separator, None);
    menu.push(
        MenuEntry::Item(MenuItem::new("Back", "")),
        Some(MenuAction::Mode(LayoutMode::Show)),
    );
    menu
}

/// The heading of the saved pages in the New page list (#353).
pub const SAVED_PAGES: &str = "Saved pages";

/// What a click in [`SaveAs`] does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveNameAction {
    /// Save under the name typed.
    Save,
    /// The name is in the saved list: write over that file.
    Replace,
    /// Save nothing; the menu closes.
    Cancel,
}

/// A name being typed for a file saved into the saved list (#353, spec #350), in a menu's place: the name field
/// (suggested, a caret after it), Save and Cancel; when the name is in the list already, Replace? with Cancel first,
/// the one Enter takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveAs {
    /// The menu's heading ("Save page as").
    pub heading: &'static str,
    /// The name typed so far.
    pub text: String,
    /// The saved file's own name, when the typed one is in the list and Replace? is asked.
    pub replacing: Option<String>,
}

impl SaveAs {
    /// Start with `suggested` (the page's name) typed.
    pub fn new(heading: &'static str, suggested: &str) -> SaveAs {
        let mut save = SaveAs {
            heading,
            text: String::new(),
            replacing: None,
        };
        save.type_text(suggested);
        save
    }

    /// Typed text: only characters a file name can hold on every system, up to the saved list's name length.
    pub fn type_text(&mut self, typed: &str) {
        for c in typed.chars().filter(|c| crate::saved_list::name_char(*c)) {
            if self.text.chars().count() < crate::saved_list::NAME_LENGTH {
                self.text.push(c);
            }
        }
        self.replacing = None;
    }

    pub fn backspace(&mut self) {
        self.text.pop();
        self.replacing = None;
    }

    /// What Enter does: Save while naming, Cancel while Replace? is asked.
    pub fn enter_takes(&self) -> SaveNameAction {
        if self.replacing.is_some() {
            SaveNameAction::Cancel
        } else {
            SaveNameAction::Save
        }
    }

    /// Its rows.
    pub fn menu(&self) -> Menu {
        let mut menu = Menu::new();
        let action = |a| Some(MenuAction::SaveName(a));
        if let Some(name) = &self.replacing {
            menu.push(MenuEntry::Heading(format!("Replace '{name}'?")), None);
            menu.push(
                MenuEntry::Item(MenuItem::new("Cancel", "")),
                action(SaveNameAction::Cancel),
            );
            menu.push(
                MenuEntry::Item(MenuItem::new("Replace", "")),
                action(SaveNameAction::Replace),
            );
            return menu;
        }
        menu.push(MenuEntry::Heading(self.heading.to_string()), None);
        let mut field = MenuItem::new("Name", &format!("{}|", self.text));
        field.on = true;
        menu.push(MenuEntry::Item(field), None);
        menu.push(MenuEntry::Separator, None);
        menu.push(
            MenuEntry::Item(MenuItem::new("Save", "")),
            action(SaveNameAction::Save),
        );
        menu.push(
            MenuEntry::Item(MenuItem::new("Cancel", "")),
            action(SaveNameAction::Cancel),
        );
        menu
    }
}

/// A display the Add list offers: the Panel it would bring onto the page, its name, and whether it can be added now
/// (a display already on the page cannot be added again until Panels can be copied, ADR 0039).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddEntry {
    pub panel: usize,
    pub name: String,
    pub enabled: bool,
}

/// The Add list (ADR 0038, #206): each display, then "Back" to the Layout menu.
pub fn add_menu(entries: &[AddEntry]) -> Menu {
    let mut menu = Menu::new();
    for e in entries {
        menu.push(
            MenuEntry::Item(MenuItem {
                label: e.name.clone(),
                hotkey: String::new(),
                enabled: e.enabled,
                on: false,
            }),
            Some(MenuAction::Add(e.panel)),
        );
    }
    menu.push(MenuEntry::Separator, None);
    menu.push(
        MenuEntry::Item(MenuItem::new("Back", "")),
        Some(MenuAction::Mode(LayoutMode::Show)),
    );
    menu
}

/// The View menu (#191): window-wide display choices. Its one entry shows or hides the legend strips of every
/// Panel at once; it is marked when every legend is on (`legends_on`).
pub fn view_menu(hotkeys: &Hotkeys, legends_on: bool) -> Menu {
    let command = Command::ToggleLegends;
    let mut menu = Menu::new();
    menu.push(
        MenuEntry::Item(MenuItem {
            label: "Show legends".to_string(),
            hotkey: hotkey_text(hotkeys, command),
            enabled: true,
            on: legends_on,
        }),
        Some(MenuAction::Run(command)),
    );
    menu
}

/// The Settings menu: Appearance and Hotkeys, each of which opens its panel in its place.
pub fn settings_menu() -> Menu {
    settings_menu_with(true)
}

/// The Settings menu with "Check for updates at start-up" marked when `check_updates` is on (#245).
pub fn settings_menu_with(check_updates: bool) -> Menu {
    let mut menu = Menu::new();
    menu.push(
        MenuEntry::Item(MenuItem::new("Appearance…", "")),
        Some(MenuAction::OpenAppearance),
    );
    menu.push(
        MenuEntry::Item(MenuItem::new("Hotkeys…", "")),
        Some(MenuAction::OpenHotkeys),
    );
    menu.push(
        MenuEntry::Item(MenuItem {
            label: "Check for updates at start-up".to_string(),
            hotkey: String::new(),
            enabled: true,
            on: check_updates,
        }),
        Some(MenuAction::ToggleUpdateCheck),
    );
    menu.push(MenuEntry::Separator, None);
    menu.push(
        MenuEntry::Item(MenuItem::new("Reset all Panels to defaults…", "")),
        Some(MenuAction::Run(Command::ResetAllPanels)),
    );
    menu
}

/// The Help menu (#231, #232): About opens the About popover; every other entry opens a page in the system browser (see [`crate::links`]). None has a default
/// hotkey; each shows the one it is given.
pub fn help_menu(hotkeys: &Hotkeys) -> Menu {
    help_menu_with(hotkeys, None)
}

/// The Help menu with the update entry reading `update` ("Update to 0.5.0…") while a newer Release is known (#245).
pub fn help_menu_with(hotkeys: &Hotkeys, update: Option<&str>) -> Menu {
    let mut menu = Menu::new();
    for command in Command::HELP {
        let label = match (command, update) {
            (Command::CheckForUpdates, Some(text)) => text,
            _ => command.help_entry(),
        };
        menu.push(
            MenuEntry::Item(MenuItem::new(label, &hotkey_text(hotkeys, command))),
            Some(MenuAction::Run(command)),
        );
    }
    menu
}

/// The confirm row Reset all Panels asks with, in the Settings menu's place (#228): what goes back, then Cancel
/// (first, and the one Enter takes) and Reset. Undo never touches display settings, so it asks first.
pub fn reset_confirm_menu() -> Menu {
    let mut menu = Menu::new();
    menu.push(
        MenuEntry::Heading("Reset all Panels to defaults?".to_string()),
        None,
    );
    menu.push(
        MenuEntry::Heading("Settings of every Panel on every page go back to default".to_string()),
        None,
    );
    menu.push(
        MenuEntry::Item(MenuItem::new("Cancel", "")),
        Some(MenuAction::CancelReset),
    );
    menu.push(
        MenuEntry::Item(MenuItem::new("Reset", "")),
        Some(MenuAction::ConfirmReset),
    );
    menu
}

/// The confirm row Reset all asks with, in the Layout menu's place (ADR 0041 addendum, #349), built like Reset all
/// Panels' ([`reset_confirm_menu`]): what goes back and where the user's set is kept, then Cancel (first, and the one
/// Enter takes) and Reset. There is no in-app undo of a reset, so it asks first.
pub fn reset_all_confirm_menu() -> Menu {
    let mut menu = Menu::new();
    for line in [
        "Reset all pages?",
        "The seven pages and every Panel's settings go back to the shipped set",
        "Yours are kept as pages.before-reset",
    ] {
        menu.push(MenuEntry::Heading(line.to_string()), None);
    }
    menu.push(
        MenuEntry::Item(MenuItem::new("Cancel", "")),
        Some(MenuAction::CancelReset),
    );
    menu.push(
        MenuEntry::Item(MenuItem::new("Reset", "")),
        Some(MenuAction::ConfirmResetAll),
    );
    menu
}

/// The heading of Save all pages' name row (#354), the [`SaveAs`] Save page uses (#353).
pub const SAVE_ALL_HEADING: &str = "Save all pages as";

/// Load all pages (#354): the saved sets (`files`, each a name and what it holds, A to Z as the saved list gives
/// them), how many pages each holds beside it, then Browse... and Back.
pub fn load_all_menu(files: &[(String, String)]) -> Menu {
    let mut menu = Menu::new();
    menu.push(MenuEntry::Heading("Load all pages".to_string()), None);
    for (i, (name, summary)) in files.iter().enumerate() {
        let count = summary.split(':').next().unwrap_or_default();
        menu.push(
            MenuEntry::Item(MenuItem::new(name, count)),
            Some(MenuAction::AllPages(AllPagesAction::Load(i))),
        );
    }
    menu.push(MenuEntry::Separator, None);
    menu.push(
        MenuEntry::Item(MenuItem::new("Browse\u{2026}", "")),
        Some(MenuAction::AllPages(AllPagesAction::Browse)),
    );
    menu.push(
        MenuEntry::Item(MenuItem::new("Back", "")),
        Some(MenuAction::Mode(LayoutMode::Show)),
    );
    menu
}

/// The confirm row Load all pages asks with, in the Layout menu's place (#354), built like Reset all's
/// ([`reset_all_confirm_menu`]): how many pages it replaces with which (`current` pages now, the file's `incoming`
/// names), where the user's set is kept, then Cancel (first, and the one Enter takes) and Load.
pub fn load_all_confirm_menu(current: usize, incoming: &[String]) -> Menu {
    let mut menu = Menu::new();
    for line in [
        "Load all pages?".to_string(),
        format!(
            "Replaces your {} with {}: {}",
            crate::scopecreep_file::pages_count(current),
            incoming.len(),
            crate::scopecreep_file::name_list(incoming)
        ),
        format!(
            "Your current pages are kept as {}",
            crate::previous_set::PREVIOUS_PAGES
        ),
    ] {
        menu.push(MenuEntry::Heading(line), None);
    }
    menu.push(
        MenuEntry::Item(MenuItem::new("Cancel", "")),
        Some(MenuAction::AllPages(AllPagesAction::Cancel)),
    );
    menu.push(
        MenuEntry::Item(MenuItem::new("Load", "")),
        Some(MenuAction::AllPages(AllPagesAction::ConfirmLoad)),
    );
    menu
}

/// Every menu at its largest, for the Window's minimum size (#172): the Layout menu in each mode with nine names of
/// the longest length and one being typed, the View menu with the widest hotkey, the Settings menu, and the Hotkeys panel asking about the longest
/// conflict.
pub fn largest_menus() -> Vec<DropMenu> {
    use crate::commands::{Hotkey, Key};
    use crate::hotkeys_panel::{HotkeysPanel, State};
    let long = "W".repeat(crate::layouts::NAME_LENGTH);
    let names: Vec<String> = (0..crate::pages::MAX_PAGES).map(|_| long.clone()).collect();
    let mut hotkeys = Hotkeys::default();
    let widest = Key::named("PageDown").map(|k| Hotkey::ctrl(k).with_shift().with_alt());
    let mut menus: Vec<DropMenu> = [LayoutMode::Show, LayoutMode::NewFrom]
        .into_iter()
        .map(|mode| layout_menu(&names, 0, &hotkeys, mode).drop)
        .collect();
    menus.push(settings_menu().drop);
    let appearance = crate::appearance_panel::AppearancePanel {
        editing: Some("#ffffff".to_string()),
    };
    menus.push(
        appearance
            .menu(crate::accent::Accent(crate::accent::DEFAULT))
            .drop,
    );
    menus.push(reset_confirm_menu().drop);
    menus.push(reset_all_confirm_menu().drop);
    menus.push(load_all_confirm_menu(crate::pages::MAX_PAGES, &names).drop);
    let names = crate::layout_tree::default_names();
    let all: Vec<AddEntry> = names
        .iter()
        .enumerate()
        .map(|(panel, name)| AddEntry {
            panel,
            name: name.to_string(),
            enabled: true,
        })
        .collect();
    menus.push(add_menu(&all).drop);
    // The longest name with the widest hotkey beside it is the widest row.
    let longest = Command::all()
        .into_iter()
        .max_by_key(|c| c.label().chars().count())
        .unwrap_or(Command::DefaultLayout);
    // The View menu with the widest hotkey beside its entry (and without one, if there is no widest).
    let mut view = Hotkeys::default();
    if let Some(hotkey) = widest {
        let _ = hotkeys.replace(longest, hotkey);
        let _ = view.replace(Command::ToggleLegends, hotkey);
    }
    menus.push(view_menu(&view, true).drop);
    menus.push(help_menu(&Hotkeys::default()).drop);
    menus.push(help_menu_with(&Hotkeys::default(), Some("Update to 99.99.99\u{2026}")).drop);
    if let Some(hotkey) = widest {
        let mut help = Hotkeys::default();
        let _ = help.replace(Command::BuyMeACoffee, hotkey);
        menus.push(help_menu(&help).drop);
    }
    if let Some(hotkey) = widest {
        let panel = HotkeysPanel {
            state: State::Conflict {
                command: Command::DefaultLayout,
                hotkey,
                other: longest,
            },
        };
        menus.push(panel.menu(&hotkeys).drop);
        let panel = HotkeysPanel {
            state: State::Capturing {
                command: longest,
                refused: true,
            },
        };
        menus.push(panel.menu(&hotkeys).drop);
    }
    menus
}

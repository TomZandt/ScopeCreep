//! Pages (#212, spec #196, ADR 0041): the Window's layouts shown as tabs in the Page bar. A page is a name and its own
//! layout tree, focus (the tree's) and undo ([`LayoutHistory`]); the pages and the current page are remembered.
//! Only the current page's Panels measure and draw (the Window gives that to the displays, see
//! [`crate::display::DisplaySet::set_shown`]). Pure: no GPU, no window, no fonts.
//!
//! A page with one Panel on another page's tree is the same Panel; a copy of a page asks its caller for a copy of
//! each Panel ([`Pages::copy_current`]), so the copy's settings can be copied with it (ADR 0039).
use crate::layout_history::LayoutHistory;
use crate::layout_tree::LayoutTree;
use crate::layouts::{Layouts, NAME_LENGTH, SLOTS, clean};

/// The most pages there can be: nine, one for each number key that goes to a page, so every page has its hotkey and
/// shows its number. The Layout menu lists every page, so the limit is also what the Window's minimum height has room for.
pub const MAX_PAGES: usize = 9;
/// How many pages show their number and have a number key to go to them.
pub const NUMBERED: usize = 9;
/// The first line of the saved pages.
const HEADER: &str = "pages 1";
/// What the first page is called: a fresh one, a migrated one and the first shipped page. Its arrangement is the
/// default layout ([`LayoutTree::default_for`]).
pub const DEFAULT_PAGE: &str = "Default";
/// The pages a fresh install starts on (#348, ADR 0041 addendum): the product owner's seven, in the user's pages
/// format and in tab order, so the first page holds the first instances and the next pages the next.
pub const SHIPPED_PAGES: &str = include_str!("../shipped/pages");
/// The shipped pages' Panel settings, in the user's panel-settings format, keyed as [`SHIPPED_PAGES`] names its
/// Panels. Chart mode is carried by each Panel's Chart chip; no Link state is saved, so Link is on on every page.
pub const SHIPPED_SETTINGS: &str = include_str!("../shipped/panel-settings");

#[derive(Clone, Debug)]
struct Page {
    /// Where the page sits in the saved sequence: set when it is made, never changed by a move, so a restart gives
    /// each page the same Panels whatever order the tabs are in ([`Pages::own_instances`], #336).
    seq: usize,
    /// Told apart from every other page for the run of the app (never saved), whatever its place in the tab order:
    /// what the page's Chart mode and Link are kept under (#334).
    id: u64,
    name: String,
    tree: LayoutTree,
    history: LayoutHistory,
}

impl Page {
    fn new(name: String, tree: LayoutTree) -> Page {
        static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Page {
            seq: 0,
            id: NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            name,
            tree,
            history: LayoutHistory::default(),
        }
    }
}

/// The files the app starts from, as read; each may be absent (#347).
#[derive(Clone, Copy, Debug, Default)]
pub struct Saved<'a> {
    /// The saved pages.
    pub pages: Option<&'a str>,
    /// The named layouts from before pages.
    pub layouts: Option<&'a str>,
    /// The panel grid from before pages: the arrangement there was.
    pub grid: Option<&'a str>,
    /// The saved Panel settings.
    pub settings: Option<&'a str>,
}

/// The pages and Panel settings the app starts with, given the files it found and the display names (after the
/// further instances named by [`copies_to_make`] are made again): a readable saved pages file; else, when the old
/// layout files are there, the first run with pages, where Default holds the arrangement there was (the old panel
/// grid, or the default layout) and the named layouts follow ([`Pages::migrate`]); else, a fresh install
/// ([`is_fresh`]), the shipped pages and their Panel settings ([`SHIPPED_PAGES`], #348). Panels are owned, swept and
/// bound by the caller afterwards (#347).
pub fn start_up(saved: &Saved, names: &[&str]) -> (Pages, crate::settings::PanelSettings) {
    let settings = |text: Option<&str>| {
        text.map_or_else(
            crate::settings::PanelSettings::default,
            crate::settings::PanelSettings::from_text,
        )
    };
    if let Some(pages) = saved.pages.and_then(|text| Pages::from_text(names, text)) {
        return (pages, settings(saved.settings));
    }
    if is_fresh(saved, names)
        && let Some(pages) = Pages::from_text(names, SHIPPED_PAGES)
    {
        return (pages, settings(Some(SHIPPED_SETTINGS)));
    }
    let default = saved.grid.map_or_else(
        || LayoutTree::default_for(names),
        |text| LayoutTree::from_text(names, text),
    );
    let layouts = saved
        .layouts
        .map_or_else(Layouts::default, Layouts::from_text);
    (
        Pages::migrate(default, &layouts, names),
        settings(saved.settings),
    )
}

/// Whether the app starts as a fresh install, on the shipped pages: no old layout files, and no page of the saved
/// pages file (if there is one) can be read with the display names `names`. [`start_up`] and [`copies_to_make`] both
/// decide by this, so the shipped pages are read only once their further instances are made.
pub fn is_fresh(saved: &Saved, names: &[&str]) -> bool {
    saved.layouts.is_none()
        && saved.grid.is_none()
        && saved
            .pages
            .and_then(|text| Pages::from_text(names, text))
            .is_none()
}

/// The pages and Panel settings to show from the files the app found, with every Panel made and bound as at
/// start-up: the further instances the pages name are made again ([`copies_to_make`]), [`start_up`] chooses the pages,
/// then every page owns its Panels, what no page holds is swept, and the pages are bound to the displays and shown.
pub fn open(
    displays: &crate::display::DisplaySet,
    saved: &Saved,
) -> (Pages, crate::settings::PanelSettings) {
    let keys = displays.keys();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    recreate_saved_copies(displays, &copies_to_make(saved, &key_refs));
    let keys = displays.keys();
    let key_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
    let (mut pages, mut settings) = start_up(saved, &key_refs);
    pages.own_instances(&displays.names(), |name| {
        displays.make_named(name).unwrap_or(0)
    });
    pages.sweep(displays, &mut settings);
    pages.bind_scopes(displays, &mut settings);
    pages.show_on(displays);
    (pages, settings)
}

/// Reset all (ADR 0041 addendum, #349): the shipped pages and their Panel settings, as a fresh install opens them,
/// in place of whatever the displays held. Every further instance goes first, so the shipped pages' instances get the
/// numbers their settings are kept under; the old pages' Chart mode, Link and drawn chart go with their pages, and the
/// first instances that stay are put back to Fit ([`crate::display::DisplaySet::reset_views`]). The caller replaces
/// its pages and settings with the result; the new pages have nothing to undo, page 1 shown.
pub fn reset_all(displays: &crate::display::DisplaySet) -> (Pages, crate::settings::PanelSettings) {
    replace_all(displays, &Saved::default())
}

/// The pages and Panel settings of `saved` in place of whatever the displays held, as Reset all puts the shipped
/// set in place (Load all pages, #354, gives an all-pages file's): every further instance goes first, so the new
/// pages' instances are made fresh under the numbers their settings are kept under and none takes an old page's
/// settings; the first instances that stay are put back to Fit; then [`open`] reads `saved` as start-up does. Page 1
/// is shown and no page has anything to undo.
pub fn replace_all(
    displays: &crate::display::DisplaySet,
    saved: &Saved,
) -> (Pages, crate::settings::PanelSettings) {
    for i in (0..displays.len()).rev() {
        if displays.is_duplicate(i) {
            displays.remove(i);
        }
    }
    displays.reset_views();
    let (mut pages, mut settings) = open(displays, saved);
    if pages.current() != 0 && pages.go(0) {
        pages.bind_scopes(displays, &mut settings);
        pages.show_on(displays);
    }
    (pages, settings)
}

/// The texts whose further instances ("Channel Viewer 2") the app makes again before [`start_up`] reads them, given
/// the display names there are (`names`): the saved pages and old layout files there are, and the shipped pages when,
/// once the saved texts' instances are made, the app starts fresh ([`is_fresh`]).
pub fn copies_to_make<'a>(saved: &Saved<'a>, names: &[&str]) -> Vec<&'a str> {
    let mut texts: Vec<&'a str> = [saved.pages, saved.layouts, saved.grid]
        .into_iter()
        .flatten()
        .collect();
    let mut after: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    for (_, key, _) in wanted_copies(&texts) {
        if !after.contains(&key) {
            after.push(key);
        }
    }
    let after: Vec<&str> = after.iter().map(String::as_str).collect();
    if is_fresh(saved, &after) {
        texts.push(SHIPPED_PAGES);
    }
    texts
}

/// The Window's pages, at least one, and which is shown.
#[derive(Clone, Debug)]
pub struct Pages {
    pages: Vec<Page>,
    current: usize,
}

impl Pages {
    /// One page, Default, holding `tree`.
    pub fn new(tree: LayoutTree) -> Pages {
        Pages {
            pages: vec![Page::new(DEFAULT_PAGE.to_string(), tree)],
            current: 0,
        }
    }

    /// The first run after named layouts: Default holds `default` (the arrangement the user had), then each saved
    /// layout in slot order becomes a page named as it was. An empty slot adds nothing and a layout that cannot be
    /// read is dropped (ADR 0041).
    pub fn migrate(default: LayoutTree, layouts: &Layouts, names: &[&str]) -> Pages {
        let mut pages = Pages::new(default);
        for slot in 0..SLOTS {
            if let (Some(name), Some(tree)) =
                (layouts.name(slot), layouts.recall_readable(slot, names))
            {
                pages.append(Page::new(name.to_string(), tree));
            }
        }
        pages
    }

    pub fn len(&self) -> usize {
        self.pages.len()
    }

    /// Whether the Window holds as many pages as it can ([`MAX_PAGES`]): a new page is refused.
    pub fn is_full(&self) -> bool {
        self.pages.len() >= MAX_PAGES
    }

    /// There is always a page.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// The shown page's position.
    pub fn current(&self) -> usize {
        self.current
    }

    /// Page `index`'s name.
    pub fn name(&self, index: usize) -> Option<&str> {
        self.pages.get(index).map(|p| p.name.as_str())
    }

    /// Every page's name, in tab order.
    pub fn names(&self) -> Vec<String> {
        self.pages.iter().map(|p| p.name.clone()).collect()
    }

    /// `name` as a page loaded from a file is called (#353): as it is when no page has it, else with " (2)", " (3)"...
    /// after it, shortened to leave room so the whole name fits [`NAME_LENGTH`].
    pub fn free_name(&self, name: &str) -> String {
        let name = clean(name);
        let taken = |n: &str| self.pages.iter().any(|p| p.name == n);
        if !taken(&name) {
            return name;
        }
        (2..)
            .map(|n| {
                let tail = format!(" ({n})");
                let room = NAME_LENGTH.saturating_sub(tail.chars().count());
                let head: String = name.chars().take(room).collect();
                format!("{}{tail}", head.trim_end())
            })
            .find(|n| !taken(n))
            .unwrap_or(name)
    }

    /// Page `index`'s layout, shown or not.
    pub fn tree_at(&self, index: usize) -> Option<&LayoutTree> {
        self.pages.get(index).map(|p| &p.tree)
    }

    /// The shown page's layout.
    pub fn tree(&self) -> &LayoutTree {
        &self.pages[self.current].tree
    }

    pub fn tree_mut(&mut self) -> &mut LayoutTree {
        &mut self.pages[self.current].tree
    }

    /// Show page `index`. False (and nothing changes) when there is no such page.
    pub fn go(&mut self, index: usize) -> bool {
        if index >= self.pages.len() {
            return false;
        }
        self.current = index;
        true
    }

    /// Add `page` at the end, last in the saved sequence.
    fn append(&mut self, mut page: Page) {
        page.seq = self.pages.iter().map(|p| p.seq + 1).max().unwrap_or(0);
        self.pages.push(page);
    }

    fn push(&mut self, page: Page) -> bool {
        if self.pages.len() >= MAX_PAGES {
            return false;
        }
        self.append(page);
        self.current = self.pages.len() - 1;
        true
    }

    /// Move page `from` to be at index `to` (its final place, as [`reorder`] reads it): the other pages shift along,
    /// the shown page stays the shown page, and every page keeps its layout, focus and undo. False (and nothing
    /// changes) when either is not a page or they are the same.
    pub fn move_page(&mut self, from: usize, to: usize) -> bool {
        if from == to || from >= self.pages.len() || to >= self.pages.len() {
            return false;
        }
        reorder(&mut self.pages, from, to);
        self.current = after_move(self.current, from, to);
        true
    }

    /// Whether the shown page has a page to its left to swap with.
    pub fn can_move_left(&self) -> bool {
        self.current > 0
    }

    /// Whether the shown page has a page to its right to swap with.
    pub fn can_move_right(&self) -> bool {
        self.current + 1 < self.pages.len()
    }

    /// Move the shown page one place left. False at the first page.
    pub fn move_current_left(&mut self) -> bool {
        self.can_move_left() && self.move_page(self.current, self.current - 1)
    }

    /// Move the shown page one place right. False at the last page.
    pub fn move_current_right(&mut self) -> bool {
        self.can_move_right() && self.move_page(self.current, self.current + 1)
    }

    fn next_name(&self) -> String {
        format!("Page {}", self.pages.len() + 1)
    }

    /// A new page with no Panel, for a Window with `total` Panels, at the end and shown. False at the limit.
    pub fn new_empty(&mut self, total: usize) -> bool {
        let name = self.next_name();
        self.push(Page::new(name, LayoutTree::empty(total)))
    }

    /// A new page holding `tree` (see [`default_tree`]), at the end and shown.
    pub fn new_with(&mut self, tree: LayoutTree) -> bool {
        let name = self.next_name();
        self.push(Page::new(name, tree))
    }

    /// [`Self::new_with`] with a name of its own (a page from a template is named after it).
    pub fn new_named(&mut self, name: &str, tree: LayoutTree) -> bool {
        self.push(Page::new(clean(name), tree))
    }

    /// A copy of the shown page, at the end and shown: [`Self::copy_page`] of the current one.
    pub fn copy_current(&mut self, copy_panel: impl FnMut(usize) -> usize) -> bool {
        self.copy_page(self.current, copy_panel)
    }

    /// A copy of page `index` (the New page menu lists every page as a preset, #341), at the end and shown.
    /// `copy_panel` is asked once for each Panel on that page and answers the Panel the copy holds in its place (so
    /// the Panel's settings can be copied with it). The copy starts with nothing to undo. False at the limit, or
    /// when there is no such page (and `copy_panel` is not asked).
    pub fn copy_page(&mut self, index: usize, mut copy_panel: impl FnMut(usize) -> usize) -> bool {
        if self.pages.len() >= MAX_PAGES || index >= self.pages.len() {
            return false;
        }
        let from = &self.pages[index];
        let mut tree = from.tree.clone();
        let mapping: Vec<(usize, usize)> = tree
            .panels()
            .into_iter()
            .map(|p| (p, copy_panel(p)))
            .collect();
        tree.remap(|p| {
            mapping
                .iter()
                .find(|(old, _)| *old == p)
                .map_or(p, |(_, new)| *new)
        });
        let name: String = format!("Copy of {}", from.name)
            .chars()
            .take(NAME_LENGTH)
            .collect();
        self.push(Page::new(name, tree))
    }

    /// Rename page `index`. An empty name, or a page that is not there, changes nothing. Returns whether it changed.
    pub fn rename(&mut self, index: usize, name: &str) -> bool {
        let name = clean(name);
        match self.pages.get_mut(index) {
            Some(page) if !name.is_empty() && page.name != name => {
                page.name = name;
                true
            }
            _ => false,
        }
    }

    /// Delete page `index`: never the last one. The shown page stays shown, or when it was the one deleted, the page
    /// that took its place is. Returns whether a page went.
    pub fn delete(&mut self, index: usize) -> bool {
        if self.pages.len() <= 1 || index >= self.pages.len() {
            return false;
        }
        self.pages.remove(index);
        if index < self.current {
            self.current -= 1;
        }
        self.current = self.current.min(self.pages.len() - 1);
        true
    }

    /// Run `change` on the shown page's tree; when it changed the arrangement, that is one step of the page's undo.
    pub fn change<R>(&mut self, change: impl FnOnce(&mut LayoutTree) -> R) -> R {
        let page = &mut self.pages[self.current];
        page.history.change(&mut page.tree, change)
    }

    /// Every page's tree and undo, for the Window to keep Panel numbers right across all of them.
    fn trees_mut(&mut self) -> impl Iterator<Item = (&mut LayoutTree, &mut LayoutHistory)> {
        self.pages.iter_mut().map(|p| (&mut p.tree, &mut p.history))
    }

    /// Give every page Panels of its own, in the saved sequence (the order the pages were made in, Default first, whatever
    /// order the tabs are in now): a Panel that an earlier page already holds is
    /// swapped for the lowest instance of the same display that no earlier page holds, and `make` (the display's
    /// name, returns the new instance's index) makes one when there is none. So the first page ends up on the first
    /// instances, which are the ones the user's saved settings are kept under, and the next pages on the next, whatever
    /// the file said (a migration leaves the named layouts on the same first instances; a page saved on "Clean
    /// picture 3" comes back on the first free one). Within a page, two Panels of one display get two instances.
    /// `names` is each display's name by Panel index.
    pub fn own_instances(&mut self, names: &[&str], mut make: impl FnMut(&str) -> usize) {
        let mut names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        let mut claimed: Vec<usize> = Vec::new();
        let mut sequence: Vec<usize> = (0..self.pages.len()).collect();
        sequence.sort_by_key(|i| self.pages[*i].seq);
        for at in sequence {
            let page = &mut self.pages[at];
            let mut map: Vec<(usize, usize)> = Vec::new();
            for panel in page.tree.panels() {
                if map.iter().any(|(from, _)| *from == panel) {
                    continue;
                }
                let Some(name) = names.get(panel).cloned() else {
                    continue;
                };
                let own = (0..names.len())
                    .find(|i| names[*i] == name && !claimed.contains(i))
                    .unwrap_or_else(|| {
                        let made = make(&name);
                        if made >= names.len() {
                            names.resize(made + 1, String::new());
                        }
                        names[made] = name.clone();
                        made
                    });
                claimed.push(own);
                map.push((panel, own));
            }
            page.tree.remap(|p| {
                map.iter()
                    .find(|(from, _)| *from == p)
                    .map_or(p, |(_, to)| *to)
            });
        }
    }

    /// Whether a page other than the shown one holds Panel `panel`.
    pub fn holds_elsewhere(&self, panel: usize) -> bool {
        self.pages
            .iter()
            .enumerate()
            .any(|(i, p)| i != self.current && p.tree.contains(panel))
    }

    /// Whether any page holds Panel `panel`.
    pub fn holds(&self, panel: usize) -> bool {
        self.pages.iter().any(|p| p.tree.contains(panel))
    }

    /// Whether Panel `panel` is free to put on a new page: no page holds it and no page's undo could put it back.
    pub fn is_free(&self, panel: usize) -> bool {
        !self.holds(panel) && !self.undo_names(panel)
    }

    /// Whether any page's undo could put Panel `panel` back.
    fn undo_names(&self, panel: usize) -> bool {
        self.pages.iter().any(|p| p.history.names(panel))
    }

    /// Remove every further instance ("Name 2") that no page holds (closed, replaced, or left behind by an undo or
    /// another layout), forgetting its settings; a Panel on another page, or one an undo step on any page would
    /// bring back, is kept until nothing names it. Every Panel after a removed one
    /// moves up an index in every page and in every page's undo. Returns the indices removed, highest first. The
    /// first instance of a display is never removed. Afterwards tell the displays which Panels are on the page shown
    /// ([`Pages::show_on`]).
    pub fn sweep(
        &mut self,
        displays: &crate::display::DisplaySet,
        settings: &mut crate::settings::PanelSettings,
    ) -> Vec<usize> {
        let gone: Vec<usize> = (0..displays.len())
            .rev()
            .filter(|i| displays.is_duplicate(*i) && !self.holds(*i) && !self.undo_names(*i))
            .collect();
        for i in &gone {
            settings.forget_panel(&displays.key(*i));
            displays.remove(*i);
            for (tree, history) in self.trees_mut() {
                tree.forget_index(*i);
                history.forget_index(*i);
            }
        }
        gone
    }

    /// Which of `count` Panels are live: the shown page's shown Panels (ADR 0038). Every other Panel, on another
    /// page or on none, is hidden and costs nothing.
    pub fn live(&self, count: usize) -> Vec<bool> {
        let mut live = self.tree().shown_panels();
        live.resize(count, false);
        live
    }

    /// Every page's id and the Panels its layout holds, in tab order (#334).
    pub fn scopes(&self) -> Vec<(u64, Vec<usize>)> {
        self.pages.iter().map(|p| (p.id, p.tree.panels())).collect()
    }

    /// The shown page's id (see [`Pages::scopes`]).
    pub fn current_id(&self) -> u64 {
        self.pages[self.current].id
    }

    /// Give each page its own Chart mode and Link (#334, ADR 0041, ADR 0065): the Panels of a page join that page's
    /// two switches, and the displays are told which page is shown. A page keeps its switches while another is shown
    /// and through a delete or a move of its tab. Link comes from `settings` the first time a page is seen, as it was
    /// saved with the page's picture Panels; files saved when Link was the Window's one switch are moved to the pages
    /// here, once. Call it whenever the pages or Panels change, before [`Pages::show_on`].
    pub fn bind_scopes(
        &self,
        displays: &crate::display::DisplaySet,
        settings: &mut crate::settings::PanelSettings,
    ) {
        let keys_of = |panels: &[usize]| displays.link_keys_of(panels);
        let scopes = self.scopes();
        let pages: Vec<Vec<String>> = scopes.iter().map(|(_, panels)| keys_of(panels)).collect();
        crate::zoom::move_window_link_to_pages(settings, &pages);
        let link: Vec<bool> = pages
            .iter()
            .map(|keys| crate::zoom::page_link_remembered(settings, keys))
            .collect();
        let pages: Vec<crate::display::PageScope> = scopes
            .into_iter()
            .zip(link)
            .map(|((id, panels), link)| crate::display::PageScope { id, panels, link })
            .collect();
        displays.bind_pages(&pages, self.current_id());
    }

    /// Tell the displays that only the shown page's shown Panels measure and draw.
    pub fn show_on(&self, displays: &crate::display::DisplaySet) {
        displays.set_shown(&self.live(displays.len()));
    }

    /// A divider drag begins on the shown page.
    pub fn begin_drag(&mut self) {
        let page = &mut self.pages[self.current];
        page.history.begin_drag(&page.tree);
    }

    /// The drag is let go: when it moved the divider, the whole drag is one step.
    pub fn end_drag(&mut self) {
        let page = &mut self.pages[self.current];
        page.history.end_drag(&page.tree);
    }

    /// Whether the shown page has a change to undo.
    pub fn can_undo(&self) -> bool {
        self.pages[self.current].history.can_undo()
    }

    /// Undo the shown page's last change. False when there is nothing to undo.
    pub fn undo(&mut self) -> bool {
        let page = &mut self.pages[self.current];
        page.history.undo(&mut page.tree)
    }

    /// The pages, to remember between sessions (`names` in display order): the shown page's number, the order of
    /// the tabs when it is not the order the pages are written in, then each page's name and its layout. The pages
    /// are written in the sequence they were made in, so a moved tab changes one short line and an older version of
    /// the app reads the file as it always did (#336).
    pub fn to_text(&self, names: &[&str]) -> String {
        let mut file: Vec<usize> = (0..self.pages.len()).collect();
        file.sort_by_key(|i| self.pages[*i].seq);
        let position = |display: usize| file.iter().position(|i| *i == display).unwrap_or(0) + 1;
        let mut text = format!("{HEADER}\ncurrent {}\n", position(self.current));
        if file.iter().enumerate().any(|(at, i)| at != *i) {
            let order: Vec<String> = (0..self.pages.len())
                .map(|i| position(i).to_string())
                .collect();
            text += &format!("order {}\n", order.join(" "));
        }
        for i in &file {
            let page = &self.pages[*i];
            text += &format!("page {}\n{}", page.name, page.tree.to_text(names));
        }
        text
    }

    /// The pages `text` holds. A page whose layout cannot be read is dropped; `None` when the text is not this
    /// version's or no page is left (the caller then migrates or starts from the shipped pages). A shown page that is gone or
    /// out of range is the first.
    pub fn from_text(names: &[&str], text: &str) -> Option<Pages> {
        let RawPages {
            shown,
            order,
            pages: raw,
        } = RawPages::read(text)?;
        let raw_count = raw.len();
        // Each page that can be read, with its place in the file.
        let mut kept: Vec<(usize, Page)> = Vec::new();
        for (i, (name, tree)) in raw.into_iter().enumerate() {
            let name = clean(&name);
            let Some(tree) = LayoutTree::parse_text(names, &tree).filter(|_| !name.is_empty())
            else {
                continue;
            };
            let mut page = Page::new(name, tree);
            page.seq = kept.len();
            kept.push((i, page));
            if kept.len() == MAX_PAGES {
                break;
            }
        }
        // The tabs' order: a saved one that is every file place exactly once; anything else is the file's order.
        if let Some(order) = order.and_then(|line| tab_order(line, raw_count)) {
            kept.sort_by_key(|(i, _)| order.iter().position(|o| o == i));
        }
        let current = kept.iter().position(|(i, _)| i + 1 == shown).unwrap_or(0);
        let pages: Vec<Page> = kept.into_iter().map(|(_, page)| page).collect();
        (!pages.is_empty()).then_some(Pages { pages, current })
    }
}

/// A pages file split into its parts before any layout is read: the shown page's 1-based place, the "order" line if
/// there is one, and each page's name and layout text in file order.
struct RawPages<'a> {
    shown: usize,
    order: Option<&'a str>,
    pages: Vec<(String, String)>,
}

impl RawPages<'_> {
    /// `None` when `text` is not this version's.
    fn read(text: &str) -> Option<RawPages<'_>> {
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return None;
        }
        let shown: usize = lines
            .next()?
            .strip_prefix("current ")?
            .trim()
            .parse()
            .ok()?;
        let mut pages: Vec<(String, String)> = Vec::new();
        let mut order: Option<&str> = None;
        for line in lines {
            if pages.is_empty() && (line == "order" || line.starts_with("order ")) {
                order = Some(line);
            } else if let Some(name) = line.strip_prefix("page ") {
                pages.push((name.to_string(), String::new()));
            } else if let Some((_, tree)) = pages.last_mut() {
                *tree += line;
                *tree += "\n";
            }
        }
        Some(RawPages {
            shown,
            order,
            pages,
        })
    }
}

/// The names of the pages a pages file holds, in tab order, as its tabs would read before any layout is checked
/// (what Load all pages' confirm row names, #354); `None` when `text` is not a pages file this version reads.
pub fn names_in(text: &str) -> Option<Vec<String>> {
    let raw = RawPages::read(text)?;
    let mut names: Vec<String> = raw.pages.iter().map(|(name, _)| clean(name)).collect();
    if let Some(order) = raw.order.and_then(|line| tab_order(line, names.len())) {
        names = order.into_iter().map(|i| names[i].clone()).collect();
    }
    names.retain(|n| !n.is_empty());
    names.truncate(MAX_PAGES);
    Some(names)
}

/// The first shipped page's layout, Default's, as saved text: what the default layout is
/// ([`LayoutTree::default_for`]), split out of [`SHIPPED_PAGES`] as [`Pages::from_text`] splits a pages file.
pub fn shipped_default_text() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        RawPages::read(SHIPPED_PAGES)
            .and_then(|raw| raw.pages.into_iter().next())
            .map(|(_, tree)| tree)
            .unwrap_or_default()
    })
}

/// Take the page at `from` out of `items` and put it back at index `to`, the others shifting along. Nothing happens
/// when either is out of range or they are equal.
pub fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from == to || from >= items.len() || to >= items.len() {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

/// Where page `current` is after the page at `from` was moved to `to` ([`reorder`]): where it moved to if it was the one
/// moved, else shifted by the one leaving from before it and the one arriving at or before it.
pub fn after_move(current: usize, from: usize, to: usize) -> usize {
    if current == from {
        return to;
    }
    let mut at = current;
    if from < at {
        at -= 1;
    }
    if to <= at {
        at += 1;
    }
    at
}

/// The index a tab dragged from page `from` ends at when dropped in `slot` (the gap before page `slot`, so `len` is the
/// gap after the last): dropped where it was, or beside itself, it stays.
pub fn slot_to_index(from: usize, slot: usize) -> usize {
    if slot > from { slot - 1 } else { slot }
}

/// The tab order a saved "order" line holds: each page's 1-based file place, left to right, as 0-based places. `None`
/// unless every one of the `count` places is there exactly once.
fn tab_order(line: &str, count: usize) -> Option<Vec<usize>> {
    let places: Vec<usize> = line
        .strip_prefix("order")?
        .split_whitespace()
        .map(|n| n.parse::<usize>().ok().and_then(|n| n.checked_sub(1)))
        .collect::<Option<_>>()?;
    let mut seen = vec![false; count];
    let whole = places.len() == count
        && places.iter().all(|p| {
            seen.get_mut(*p)
                .is_some_and(|s| !std::mem::replace(s, true))
        });
    whole.then_some(places)
}

/// A page's name being typed in its tab: the tab shows it, with a caret, until it is accepted or dropped. The text is
/// the name alone: the number in front of a tab is not part of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageRename {
    pub page: usize,
    pub text: String,
}

impl PageRename {
    /// Start renaming page `page`, from its current name; `None` when there is no such page.
    pub fn start(pages: &Pages, page: usize) -> Option<PageRename> {
        pages.name(page).map(|name| PageRename {
            page,
            text: name.to_string(),
        })
    }

    /// Typed text: control characters are ignored and the name stops at [`NAME_LENGTH`] characters.
    pub fn type_text(&mut self, typed: &str) {
        for c in typed.chars().filter(|c| !c.is_control()) {
            if self.text.chars().count() < NAME_LENGTH {
                self.text.push(c);
            }
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    /// Accept the name. Returns whether the page's name changed (an empty name keeps the old one).
    pub fn accept(&self, pages: &mut Pages) -> bool {
        pages.rename(self.page, &self.text)
    }
}

/// The default layout for a page, over each display's first instance: a first instance that `claimed` says another
/// page holds is not shared, a new instance of that display is made for this page (with the display's defaults).
pub fn default_tree(
    displays: &crate::display::DisplaySet,
    claimed: impl Fn(usize) -> bool,
) -> LayoutTree {
    let keys = displays.keys();
    let names = displays.names();
    let firsts: Vec<usize> = (0..keys.len()).filter(|i| keys[*i] == names[*i]).collect();
    let first_names: Vec<&str> = firsts.iter().map(|i| names[*i]).collect();
    let mut tree = LayoutTree::default_for(&first_names);
    let own: Vec<usize> = firsts
        .iter()
        .map(|&p| {
            if claimed(p) {
                displays.make_named(names[p]).unwrap_or(p)
            } else {
                p
            }
        })
        .collect();
    tree.remap(|p| own.get(p).copied().unwrap_or(p));
    tree
}

/// Make again the further instances ("Channel Viewer 2") that saved pages or layouts (`texts`) name and the displays do
/// not have yet, so a saved page can be read with its copies. A key that cannot be made is left, and read as a
/// Panel that no longer exists.
pub fn recreate_saved_copies(displays: &crate::display::DisplaySet, texts: &[&str]) {
    for (base, key, n) in wanted_copies(texts) {
        for _ in 0..n {
            if displays.keys().contains(&key) || displays.make_named(&base).is_none() {
                break;
            }
        }
    }
}

/// The further instances the saved `texts` name, as (display, key, number), fewest copies first. A key saved under a
/// display's former name ("Clean picture 2") is the same instance under the new one ("Channel Viewer 2").
pub fn wanted_copies(texts: &[&str]) -> Vec<(String, String, usize)> {
    let mut wanted: Vec<(usize, String, String)> = Vec::new();
    for line in texts.iter().flat_map(|t| t.lines()) {
        let Some((_, list)) = line.strip_prefix("leaf ").and_then(|r| r.split_once(' ')) else {
            continue;
        };
        for key in list.split('|') {
            let key = crate::settings::modern_key(key);
            let Some((base, n)) = key.rsplit_once(' ') else {
                continue;
            };
            let Ok(n) = n.parse::<usize>() else { continue };
            if (2..=MAX_COPIES).contains(&n) && !wanted.iter().any(|(_, _, k)| *k == key) {
                wanted.push((n, base.to_string(), key.clone()));
            }
        }
    }
    wanted.sort();
    wanted.into_iter().map(|(n, b, k)| (b, k, n)).collect()
}

/// The most copies of one display a saved page can ask to be made again.
const MAX_COPIES: usize = 16;

/// What each Panel's title says for the shown page: the display's name, with the instance's number ("Vectorscope 2")
/// only when the page holds two or more Panels of that display. `names` and `keys` are each Panel's display name and
/// instance key by index; `on_page` the Panels the page holds. Keys and ids are untouched: only what is shown changes.
pub fn title_names(names: &[&str], keys: &[String], on_page: &[usize]) -> Vec<String> {
    (0..names.len())
        .map(|p| {
            let twice = on_page
                .iter()
                .filter(|q| names.get(**q) == names.get(p))
                .count()
                >= 2;
            match keys.get(p).and_then(|k| k.strip_prefix(names[p])) {
                Some(number) if twice => format!("{}{}", names[p], number),
                _ => names[p].to_string(),
            }
        })
        .collect()
}

/// What the Add list offers: each display once, by its first instance (the Panel that stands for the display),
/// whatever instances exist, A to Z by name (case does not matter).
pub fn add_offers(names: &[&str]) -> Vec<usize> {
    let mut offers: Vec<usize> = (0..names.len())
        .filter(|i| !names[..*i].contains(&names[*i]))
        .collect();
    offers.sort_by_key(|i| names[*i].to_lowercase());
    offers
}

/// The instance an Add of the display of Panel `offered` puts on the page: the first instance of that display that no
/// page holds, or `None` when every instance is held (the caller makes a new one). `holds` says whether any page holds
/// an instance.
pub fn instance_to_add(
    names: &[&str],
    offered: usize,
    holds: impl Fn(usize) -> bool,
) -> Option<usize> {
    (0..names.len()).find(|i| names[*i] == names[offered] && !holds(*i))
}

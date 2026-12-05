//! Chart mode and Link are per page (#334, spec #322, ADR 0041 and ADR 0065), at the pure seam: pages of stand-in
//! displays (no GPU). The Chart chip is one switch among the chart-aware Panels of a page, never across pages; Link
//! is one switch among the picture Panels of a page; both are kept with the page's Panels in the saved settings, so
//! a copy of a page copies them and files saved before (one switch for the Window) load as they were.
use scopecreep::chart_reference::Edition;
use scopecreep::display::{Display, DisplayContext, DisplaySet};
use scopecreep::gpu_frame::GpuFrame;
use scopecreep::layout_tree::LayoutTree;
use scopecreep::pages::Pages;
use scopecreep::settings::{PanelSettings, SettingDef};
use scopecreep::vectorscope_chart::{MODE_DEF, MODE_SETTING};
use scopecreep::zoom::{
    LINK_KEY, LINK_STATE_PANEL, PanelZoom, PictureZoom, page_link_remembered, remember_page_link,
};
use std::sync::Arc;

const AREA: [f32; 4] = [0.0, 0.0, 1400.0, 700.0];

/// A display with the Chart chip (a Vectorscope, a Waveform or a Channel Viewer, in place of the real ones).
struct Scope(&'static str);

impl Display for Scope {
    fn name(&self) -> &'static str {
        self.0
    }
    fn on_frame(&self, _: &mut wgpu::CommandEncoder, _: &GpuFrame) {}
    fn configure(&self, _: &DisplayContext) {}
    fn setting_defs(&self) -> &'static [SettingDef] {
        &[MODE_DEF]
    }
    fn label(&self) -> String {
        self.0.into()
    }
    fn draw(&self, _: &mut wgpu::RenderPass<'_>, _: [f32; 4], _: [f32; 2], _: f32) {}
}

/// A picture display that zooms (so it takes part in Link), with no Chart chip.
struct Picture(&'static str, PanelZoom);

impl PictureZoom for Picture {
    fn panel_zoom(&self) -> &PanelZoom {
        &self.1
    }
    fn picture_size(&self) -> Option<[u32; 2]> {
        None
    }
}

impl Display for Picture {
    fn name(&self) -> &'static str {
        self.0
    }
    fn on_frame(&self, _: &mut wgpu::CommandEncoder, _: &GpuFrame) {}
    fn configure(&self, _: &DisplayContext) {}
    fn picture_zoom(&self) -> Option<&dyn PictureZoom> {
        Some(self)
    }
    fn label(&self) -> String {
        self.0.into()
    }
    fn draw(&self, _: &mut wgpu::RenderPass<'_>, _: [f32; 4], _: [f32; 2], _: f32) {}
}

fn make(name: &'static str) -> Arc<dyn Display> {
    match name {
        "Arri" => Arc::new(Picture(name, PanelZoom::default())),
        _ => Arc::new(Scope(name)),
    }
}

/// Panels 0 (Vectorscope), 1 (Waveform) and 2 (Arri) on page 1; their copies 3, 4 and 5 on page 2. Page 1 is shown.
fn two_pages() -> (DisplaySet, Pages) {
    let mut set = DisplaySet::default();
    for name in ["Vectorscope", "Waveform", "Arri"] {
        set.register_with(make(name), Arc::new(move || make(name)));
    }
    for name in ["Vectorscope", "Waveform", "Arri"] {
        set.make_named(name).unwrap();
    }
    let mut pages = Pages::new(LayoutTree::automatic(3));
    let mut second = LayoutTree::empty(6);
    for panel in [3, 4, 5] {
        second.add(panel, AREA, 8.0, [50.0, 50.0]);
    }
    pages.new_with(second);
    pages.go(0);
    (set, pages)
}

/// What the window does whenever the pages or Panels change.
fn bind(pages: &Pages, set: &DisplaySet, settings: &mut PanelSettings) {
    pages.bind_scopes(set, settings);
    pages.show_on(set);
}

fn show(pages: &mut Pages, page: usize, set: &DisplaySet, settings: &mut PanelSettings) {
    assert!(pages.go(page));
    bind(pages, set, settings);
}

fn on(settings: &PanelSettings, set: &DisplaySet, panel: usize) -> bool {
    set.settings_of(panel, settings)
        .get(MODE_SETTING)
        .map(String::as_str)
        == Some("on")
}

#[test]
fn a_page_holds_its_own_panels() {
    let (_, pages) = two_pages();
    let held = pages.scopes();
    assert_eq!(held.len(), 2);
    assert_ne!(
        held[0].0, held[1].0,
        "each page is told apart by an id of its own"
    );
    let sorted = |mut v: Vec<usize>| {
        v.sort_unstable();
        v
    };
    assert_eq!(sorted(held[0].1.clone()), [0, 1, 2]);
    assert_eq!(sorted(held[1].1.clone()), [3, 4, 5]);
    assert_eq!(pages.current_id(), held[0].0);
}

#[test]
fn the_chart_chip_turns_chart_mode_on_for_the_charts_of_its_page_only() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    set.choose(0, &mut settings, MODE_SETTING, "on");
    assert!(
        on(&settings, &set, 0) && on(&settings, &set, 1),
        "page 1's charts"
    );
    assert!(
        !on(&settings, &set, 3) && !on(&settings, &set, 4),
        "page 2's are not"
    );
    // Page 2 on and off again leaves page 1 as it was.
    show(&mut pages, 1, &set, &mut settings);
    set.choose(3, &mut settings, MODE_SETTING, "on");
    assert!(on(&settings, &set, 4) && on(&settings, &set, 0));
    set.choose(3, &mut settings, MODE_SETTING, "off");
    assert!(on(&settings, &set, 0) && on(&settings, &set, 1));
    assert!(!on(&settings, &set, 3) && !on(&settings, &set, 4));
}

#[test]
fn each_page_has_its_own_chart_mode_switch_and_keeps_it_while_another_page_is_shown() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    set.chart_mode().want(set.id(0), true);
    assert!(set.chart_mode().on());
    show(&mut pages, 1, &set, &mut settings);
    assert!(!set.chart_mode().on(), "page 2 starts off");
    set.chart_mode().want(set.id(3), true);
    show(&mut pages, 0, &set, &mut settings);
    assert!(set.chart_mode().on(), "page 1 kept its switch");
    set.chart_mode().want(set.id(0), false);
    assert!(!set.chart_mode().on());
    show(&mut pages, 1, &set, &mut settings);
    assert!(set.chart_mode().on(), "and page 2 its own");
}

#[test]
fn each_page_keeps_its_own_chart_carrier_and_edition() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    let first = set.chart_mode();
    show(&mut pages, 1, &set, &mut settings);
    let second = set.chart_mode();
    first.choose(Some(set.id(0)));
    assert_eq!(second.chosen(), None, "a choice on page 1 is not page 2's");
    second.set_edition(Edition::Legacy);
    assert_eq!(first.edition(), Edition::Classic);
    assert_eq!(set.chart_mode().edition(), Edition::Legacy);
}

#[test]
fn files_saved_with_one_chart_switch_load_each_page_as_it_was_and_a_page_without_one_starts_off() {
    let (set, pages) = two_pages();
    // Before: one switch, so every chip was on.
    let mut settings = PanelSettings::default();
    for panel in [0, 1, 3, 4] {
        settings.set(&set.key(panel), MODE_SETTING, "on");
    }
    bind(&pages, &set, &mut settings);
    set.sync_chart(&mut settings);
    assert!([0, 1, 3, 4].iter().all(|p| on(&settings, &set, *p)));
    // Never touched: off. Only page 1 had a chip on: page 1 is brought in line, page 2 starts off.
    let mut settings = PanelSettings::default();
    set.sync_chart(&mut settings);
    assert!([0, 1, 3, 4].iter().all(|p| !on(&settings, &set, *p)));
    settings.set(&set.key(0), MODE_SETTING, "on");
    set.sync_chart(&mut settings);
    assert!(on(&settings, &set, 0) && on(&settings, &set, 1));
    assert!(!on(&settings, &set, 3) && !on(&settings, &set, 4));
    // Saved per page: it comes back as saved.
    let back = PanelSettings::from_text(&settings.to_text());
    assert!(on(&back, &set, 1) && !on(&back, &set, 4));
}

#[test]
fn a_chart_panel_added_to_a_page_joins_that_pages_switch_not_the_others() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    set.choose(0, &mut settings, MODE_SETTING, "on");
    let added = set.make_named("Waveform").unwrap();
    pages.change(|tree| {
        tree.add(added, AREA, 8.0, [50.0, 50.0]);
    });
    bind(&pages, &set, &mut settings);
    set.sync_chart(&mut settings);
    assert!(
        on(&settings, &set, added),
        "page 1 is on, so is its new chart"
    );
    assert!(!on(&settings, &set, 4), "page 2 stays off");
}

#[test]
fn link_is_one_switch_per_page() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    assert!(set.link_on(), "Link opens on");
    set.set_link(false, 2);
    assert!(!set.link_on());
    show(&mut pages, 1, &set, &mut settings);
    assert!(set.link_on(), "another page is unaffected");
    show(&mut pages, 0, &set, &mut settings);
    assert!(!set.link_on(), "and this page kept its own");
}

#[test]
fn link_is_saved_with_the_pages_picture_panels_and_comes_back_per_page() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    assert_eq!(
        set.link_keys(),
        [set.key(2)],
        "the picture Panels of the shown page"
    );
    assert!(remember_page_link(&mut settings, &set.link_keys(), false));
    assert!(
        !remember_page_link(&mut settings, &set.link_keys(), false),
        "no change"
    );
    // A new run: fresh displays and pages, bound from the saved settings.
    let mut saved = PanelSettings::from_text(&settings.to_text());
    let (again, mut again_pages) = two_pages();
    bind(&again_pages, &again, &mut saved);
    assert!(!again.link_on(), "page 1 was left off");
    show(&mut again_pages, 1, &again, &mut saved);
    assert!(again.link_on(), "page 2 was never turned off");
    show(&mut pages, 1, &set, &mut settings);
    assert!(set.link_on());
}

#[test]
fn a_page_without_a_saved_link_is_on() {
    let keys = ["Arri".to_string()];
    assert!(page_link_remembered(&PanelSettings::default(), &keys));
    assert!(page_link_remembered(&PanelSettings::default(), &[]));
}

#[test]
fn files_saved_with_one_link_for_the_window_give_every_page_that_link_once() {
    let (set, pages) = two_pages();
    let mut settings = PanelSettings::default();
    settings.set_state(LINK_STATE_PANEL, LINK_KEY, "off");
    bind(&pages, &set, &mut settings);
    assert!(!set.link_on(), "page 1 was off");
    assert!(
        !page_link_remembered(&settings, &[set.key(5)]),
        "so was page 2"
    );
    // The Window's own entry is gone, so a page made later starts on.
    assert!(settings.state_of(LINK_STATE_PANEL, &[LINK_KEY]).is_empty());
    let mut later = pages.clone();
    let third = set.make_named("Arri").unwrap();
    let mut tree = LayoutTree::empty(set.len());
    tree.add(third, AREA, 8.0, [50.0, 50.0]);
    later.new_with(tree);
    bind(&later, &set, &mut settings);
    assert!(set.link_on(), "a page made after the move starts on");
}

#[test]
fn a_page_deleted_leaves_the_other_pages_switches_as_they_were() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    show(&mut pages, 1, &set, &mut settings);
    set.set_link(false, 5);
    set.chart_mode().want(set.id(3), true);
    assert!(pages.delete(0));
    bind(&pages, &set, &mut settings);
    assert!(!set.link_on());
    assert!(set.chart_mode().on());
}

#[test]
fn a_copy_of_a_page_copies_its_chart_and_link_with_its_panels() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    set.choose(0, &mut settings, MODE_SETTING, "on");
    remember_page_link(&mut settings, &set.link_keys(), false);
    assert!(pages.copy_current(|panel| {
        let copy = set.duplicate(panel).unwrap();
        settings.copy_panel(&set.key(panel), &set.key(copy));
        copy
    }));
    bind(&pages, &set, &mut settings);
    set.sync_chart(&mut settings);
    assert!(!set.link_on(), "the copy is linked as its original was");
    let first_in_copy = pages.tree().panels()[0];
    assert!(on(&settings, &set, first_in_copy));
}

#[test]
fn a_copy_of_another_page_from_the_new_page_menu_copies_that_pages_chart_and_link() {
    let (set, mut pages) = two_pages();
    let mut settings = PanelSettings::default();
    bind(&pages, &set, &mut settings);
    // Set up page 2 (Chart on, Link off), then be on page 1 when its entry is chosen in the New page menu (#341).
    show(&mut pages, 1, &set, &mut settings);
    set.choose(3, &mut settings, MODE_SETTING, "on");
    remember_page_link(&mut settings, &set.link_keys(), false);
    show(&mut pages, 0, &set, &mut settings);
    assert!(set.link_on(), "page 1 is as it was");
    assert!(pages.copy_page(1, |panel| {
        let copy = set.duplicate(panel).unwrap();
        settings.copy_panel(&set.key(panel), &set.key(copy));
        copy
    }));
    bind(&pages, &set, &mut settings);
    set.sync_chart(&mut settings);
    assert_eq!(pages.len(), 3);
    assert!(!set.link_on(), "the copy is linked as page 2 was");
    let first_in_copy = pages.tree().panels()[0];
    assert!(on(&settings, &set, first_in_copy), "and charts as it did");
    // The page copied from is unchanged.
    show(&mut pages, 0, &set, &mut settings);
    assert!(set.link_on());
    assert!(!on(&settings, &set, 0));
}

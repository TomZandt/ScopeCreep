//! Chart mode is per page (#334, spec #322, ADR 0065, ADR 0041), driven at the Feed seam: a stand-in Resolve plays
//! cards through the Feed, the app's Feed loop converts and shows them, and two pages each hold a Channel Viewer and a
//! Vectorscope of their own. The tests turn the Chart chip on in one page and read what the other page's Panels still
//! do (the Vectorscope's bins, the Channel Viewer's overlay) and what each page's chart probe holds. Needs a GPU.
mod common;
use common::{Rig, TARGET, solid};
use scopecreep::chart_quad::Quad;
use scopecreep::display::{DisplayContext, DisplaySet};
use scopecreep::feed_loop::FeedLoop;
use scopecreep::layout_tree::LayoutTree;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::pages::Pages;
use scopecreep::picture_view::PictureView;
use scopecreep::settings::PanelSettings;
use scopecreep::vectorscope::Vectorscope;
use std::sync::{Arc, Mutex};

const PW: u32 = 720;
const PH: u32 = 480;
const AREA: [f32; 4] = [20.0, 20.0, 600.0, 400.0];
const SETUP: &str = "timeline=Rec.709 Gamma 2.4\noutput=Rec.709 Gamma 2.4\n";
const AREA_TREE: [f32; 4] = [0.0, 0.0, 1400.0, 700.0];

/// Page 1 holds Panels 0 (Channel Viewer) and 1 (Vectorscope), page 2 holds 2 and 3, their own.
struct Bench {
    rig: Rig,
    feed: FeedLoop,
    set: DisplaySet,
    pages: Pages,
    viewers: [Arc<PictureView>; 2],
    scopes: [Arc<Vectorscope>; 2],
    settings: Arc<Mutex<PanelSettings>>,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let mut rig = Rig::with_colour_setup(name, Some(SETUP));
        let mut set = DisplaySet::default();
        let mut viewers = Vec::new();
        let mut scopes = Vec::new();
        for _ in 0..2 {
            let view = Arc::new(PictureView::new(&rig.device, &rig.queue, TARGET, false));
            let scope = Arc::new(Vectorscope::new(&rig.device, &rig.queue, TARGET));
            set.register(view.clone());
            set.register(scope.clone());
            viewers.push(view);
            scopes.push(scope);
        }
        let mut pages = Pages::new(LayoutTree::empty(4));
        pages.change(|tree| {
            for panel in [0, 1] {
                tree.add(panel, AREA_TREE, 8.0, [50.0, 50.0]);
            }
        });
        let mut second = LayoutTree::empty(4);
        for panel in [2, 3] {
            second.add(panel, AREA_TREE, 8.0, [50.0, 50.0]);
        }
        pages.new_with(second);
        pages.go(0);
        let settings = Arc::new(Mutex::new(PanelSettings::default()));
        let mut feed = FeedLoop::new(
            set.clone(),
            settings.clone(),
            OutputConversion::new(&rig.device, &rig.queue),
        );
        pages.bind_scopes(&set, &mut settings.lock().unwrap());
        pages.show_on(&set);
        rig.step(&mut feed);
        Bench {
            rig,
            feed,
            set,
            pages,
            viewers: viewers.try_into().ok().unwrap(),
            scopes: scopes.try_into().ok().unwrap(),
            settings,
        }
    }

    /// What the window does when a page is picked.
    fn go(&mut self, page: usize) {
        assert!(self.pages.go(page));
        self.pages
            .bind_scopes(&self.set, &mut self.settings.lock().unwrap());
        self.pages.show_on(&self.set);
    }

    /// The Chart chip of Panel `panel`, as the window sets it, and the Panels configured with it.
    fn chart(&self, panel: usize, on: bool) {
        let mut settings = self.settings.lock().unwrap();
        self.set
            .choose(panel, &mut settings, "chart", if on { "on" } else { "off" });
        self.set.configure(&DisplayContext::default(), &settings);
    }

    fn play(&mut self, pixels: &[f32]) {
        let feed = &mut self.feed;
        self.rig.play(PW, PH, pixels, |rig| {
            rig.step(feed);
        });
        self.rig
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }

    fn plotted(&self, page: usize) -> u64 {
        self.scopes[page].plots().x1.total()
    }
}

/// A picture with plenty of colour in it, so a Vectorscope that plots it counts pixels.
fn wall() -> Vec<f32> {
    solid(PW, PH, [0.62, 0.42, 0.22])
}

#[test]
fn chart_mode_on_in_one_page_leaves_the_other_pages_scope_plotting_the_whole_picture() {
    let mut b = Bench::new("cp-scope");
    b.play(&wall());
    assert!(b.plotted(0) > 0, "plots with the mode off");
    b.chart(1, true);
    assert!(b.set.chart_mode().on(), "page 1 is in Chart mode");
    b.play(&wall());
    assert_eq!(b.plotted(0), 0, "page 1 plots only the chart: none drawn");
    assert!(
        b.viewers[0].awaiting_chart(),
        "and asks for one to be drawn"
    );
    b.go(1);
    assert!(!b.set.chart_mode().on(), "page 2 is not");
    b.play(&wall());
    assert!(b.plotted(1) > 0, "page 2's Vectorscope plots the picture");
    assert!(!b.viewers[1].awaiting_chart());
    assert!(b.viewers[1].chart_drawn(AREA, 1.0).is_none());
}

#[test]
fn each_page_keeps_its_own_chart_in_memory() {
    let mut b = Bench::new("cp-quad");
    b.play(&wall());
    b.chart(1, true);
    let quad = Quad::from_diagonal([100.0, 100.0], [400.0, 300.0]);
    b.set.chart_mode().probe(&b.rig.device).set_quad(Some(quad));
    b.go(1);
    assert_eq!(
        b.set.chart_mode().probe(&b.rig.device).quad(),
        None,
        "page 2 has no chart of its own yet"
    );
    b.chart(3, true);
    let other = Quad::from_diagonal([50.0, 60.0], [300.0, 200.0]);
    b.set
        .chart_mode()
        .probe(&b.rig.device)
        .set_quad(Some(other));
    b.go(0);
    assert_eq!(b.set.chart_mode().probe(&b.rig.device).quad(), Some(quad));
    b.play(&wall());
    assert!(
        b.viewers[0].chart_drawn(AREA, 1.0).is_some(),
        "page 1 draws its chart"
    );
    b.go(1);
    assert_eq!(b.set.chart_mode().probe(&b.rig.device).quad(), Some(other));
}

#[test]
fn turning_chart_mode_off_in_one_page_leaves_the_other_on() {
    let mut b = Bench::new("cp-off");
    b.chart(1, true);
    b.go(1);
    b.chart(3, true);
    b.chart(3, false);
    assert!(!b.set.chart_mode().on());
    b.go(0);
    assert!(b.set.chart_mode().on(), "page 1 is still in Chart mode");
}

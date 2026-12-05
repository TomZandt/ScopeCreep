//! Link is per page (#334, spec #163, ADR 0041), driven at the Feed seam: a stand-in Resolve plays a card through the
//! Feed, two pages each hold two picture Panels, and the wheel zooms them as the window hands it events. A page that
//! is linked zooms its Panels together and never moves another page's; a page that is not linked leaves its own
//! Panels apart. Needs a GPU.
mod common;
use common::{Rig, TARGET, solid};
use scopecreep::display::{DisplaySet, Pointer};
use scopecreep::feed_loop::FeedLoop;
use scopecreep::layout_tree::LayoutTree;
use scopecreep::output_conversion::OutputConversion;
use scopecreep::pages::Pages;
use scopecreep::settings::PanelSettings;
use scopecreep::skin_tone_view::SkinTone;
use scopecreep::zoom::page_link_remembered;
use std::sync::{Arc, Mutex};

const PW: u32 = 640;
const PH: u32 = 360;
const AREAS: [[f32; 4]; 2] = [[20.0, 20.0, 320.0, 240.0], [20.0, 20.0, 200.0, 160.0]];
const TREE: [f32; 4] = [0.0, 0.0, 1400.0, 700.0];

/// Page 1 holds Panels 0 and 1, page 2 holds 2 and 3; each Panel is as large as `AREAS[panel % 2]`.
struct Bench {
    rig: Rig,
    feed: FeedLoop,
    set: DisplaySet,
    pages: Pages,
    settings: Arc<Mutex<PanelSettings>>,
}

impl Bench {
    fn new(name: &str) -> Bench {
        let mut rig = Rig::new(name);
        let mut set = DisplaySet::default();
        for _ in 0..4 {
            set.register(Arc::new(SkinTone::new(
                &rig.device,
                &rig.queue,
                TARGET,
                false,
            )));
        }
        let mut pages = Pages::new(LayoutTree::empty(4));
        pages.change(|tree| {
            for panel in [0, 1] {
                tree.add(panel, TREE, 8.0, [50.0, 50.0]);
            }
        });
        let mut second = LayoutTree::empty(4);
        for panel in [2, 3] {
            second.add(panel, TREE, 8.0, [50.0, 50.0]);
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
        let mut bench = Bench {
            rig,
            feed,
            set,
            pages,
            settings,
        };
        bench.play();
        bench
    }

    fn play(&mut self) {
        let feed = &mut self.feed;
        self.rig
            .play(PW, PH, &solid(PW, PH, [0.4, 0.4, 0.4]), |rig| {
                rig.step(feed);
            });
    }

    /// Show page `page`, as the window does, and play a frame so the Panels it shows have a picture.
    fn go(&mut self, page: usize) {
        assert!(self.pages.go(page));
        self.pages
            .bind_scopes(&self.set, &mut self.settings.lock().unwrap());
        self.pages.show_on(&self.set);
        self.play();
    }

    fn wheel(&self, panel: usize, lines: f32) {
        let a = AREAS[panel % 2];
        self.set.pointer(
            panel,
            a,
            1.0,
            Pointer::Wheel {
                at: [a[0] + a[2] / 2.0, a[1] + a[3] / 2.0],
                lines,
            },
        );
    }

    fn zoom(&self, panel: usize) -> String {
        self.set
            .zoom(panel, AREAS[panel % 2], 1.0)
            .map(|r| r.text)
            .unwrap_or_default()
    }

    /// Link switched from `panel`'s block as the window does, and remembered with the page.
    fn set_link(&self, on: bool, panel: usize) {
        self.set.set_link(on, panel);
        scopecreep::zoom::remember_page_link(
            &mut self.settings.lock().unwrap(),
            &self.set.link_keys(),
            on,
        );
    }
}

#[test]
fn a_linked_page_zooms_its_panels_together_and_leaves_another_page_alone() {
    let mut b = Bench::new("lp-linked");
    assert_ne!(
        b.zoom(0),
        b.zoom(1),
        "Fit reads differently in different sizes"
    );
    let fit = (b.zoom(0), b.zoom(1));
    b.wheel(0, 3.0);
    assert_ne!(b.zoom(0), fit.0, "zoomed");
    assert_eq!(
        b.zoom(0),
        b.zoom(1),
        "Link: the other Panel of the page follows"
    );
    b.go(1);
    assert_eq!(
        (b.zoom(2), b.zoom(3)),
        fit,
        "page 2 is at Fit in each Panel"
    );
}

#[test]
fn link_off_on_one_page_leaves_the_other_page_linked() {
    let mut b = Bench::new("lp-off");
    b.set_link(false, 0);
    assert!(!b.set.link_on());
    b.wheel(0, 3.0);
    assert_ne!(
        b.zoom(0),
        b.zoom(1),
        "not linked on page 1: the Panels are apart"
    );
    b.go(1);
    assert!(b.set.link_on(), "page 2 is still linked");
    b.wheel(2, 3.0);
    assert_eq!(b.zoom(2), b.zoom(3));
    assert!(page_link_remembered(
        &b.settings.lock().unwrap(),
        &b.set.link_keys()
    ));
    b.go(0);
    assert!(!b.set.link_on());
    assert!(!page_link_remembered(
        &b.settings.lock().unwrap(),
        &b.set.link_keys()
    ));
}

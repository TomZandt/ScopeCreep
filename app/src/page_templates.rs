//! Page templates (#215, spec #196, ADR 0041): the pages the Page bar's **+** menu can make besides Empty, Default
//! and Copy. A template names the displays its page holds; the page is arranged once with Auto layout for the
//! footage's aspect, so each starts well for the picture in front of the colourist.

use crate::auto_layout::Item;
use crate::layout_tree::LayoutTree;

/// The displays the Window registers but only offers by Add panel, so no page template holds them (#222): Gamut
/// Warning, Neutrals and Chromaticity.
pub const ADD_ONLY: [&str; 3] = ["Gamut Warning", "Neutrals", "Chromaticity"];

/// A template for a new page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTemplate {
    /// Every Panel the Window shows by default, one of each, arranged for the footage. Taken from the display
    /// registry (see [`PageTemplate::displays_in`]) less the displays that are only offered by Add panel
    /// ([`ADD_ONLY`]), so a Panel added to the Window is on this page without a list to keep (the Default layout is
    /// the fixed arrangement of the seven that were there first).
    AllPanels,
    /// The clean picture with the four other picture views.
    PictureViews,
    /// The clean picture with the luma waveform and the Vectorscope.
    Scopes,
    /// The clean picture alone.
    PictureOnly,
}

impl PageTemplate {
    pub const ALL: [PageTemplate; 4] = [
        PageTemplate::AllPanels,
        PageTemplate::PictureViews,
        PageTemplate::Scopes,
        PageTemplate::PictureOnly,
    ];

    /// The menu entry and the name of a page made from it.
    pub fn name(self) -> &'static str {
        match self {
            PageTemplate::AllPanels => "All Panels",
            PageTemplate::PictureViews => "Picture views",
            PageTemplate::Scopes => "Scopes",
            PageTemplate::PictureOnly => "Picture only",
        }
    }

    /// The displays the page holds, in reading order, given the `registry` of displays the Window has (their names,
    /// an instance of a display listed as often as there are instances). All Panels is each display in the registry
    /// once, in its order, less [`ADD_ONLY`]; the others name theirs.
    pub fn displays_in(self, registry: &[&str]) -> Vec<String> {
        let fixed: &[&str] = match self {
            PageTemplate::AllPanels => {
                let mut once: Vec<String> = Vec::new();
                for name in registry {
                    if !once.iter().any(|n| n == name) && !ADD_ONLY.contains(name) {
                        once.push((*name).to_string());
                    }
                }
                return once;
            }
            PageTemplate::PictureViews => &[
                "Channel Viewer",
                "False Colour - Arri",
                "False Colour - Stops",
                "Saturation",
                "Skin Tone",
            ],
            PageTemplate::Scopes => &["Channel Viewer", "Waveform", "Vectorscope"],
            PageTemplate::PictureOnly => &["Channel Viewer"],
        };
        fixed.iter().map(|n| (*n).to_string()).collect()
    }

    /// The page's layout for `panels` (the Panel each of [`Self::displays`] is, in order), arranged by Auto layout
    /// for `aspect` in `area`. `items` are by Panel, for every Panel of the Window. When the Window has no room
    /// for an arrangement that keeps every Panel at its least size, the plain halving of the Panels is kept.
    pub fn tree(
        self,
        panels: &[usize],
        items: &[Item],
        aspect: f32,
        area: [f32; 4],
        gap: f32,
        scale: f32,
    ) -> LayoutTree {
        let mut tree = LayoutTree::automatic(panels.len());
        tree.remap(|p| panels.get(p).copied().unwrap_or(p));
        let _ = tree.auto_layout(items, aspect, area, gap, scale);
        tree
    }
}

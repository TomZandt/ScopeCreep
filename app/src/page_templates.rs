//! Page templates (#215, spec #196, ADR 0041): the pages the Page bar's **+** menu can make besides Empty, Default
//! and Copy. A template names the displays its page holds; the page is arranged once with Auto layout for the
//! footage's aspect, so each starts well for the picture in front of the colourist.

use crate::auto_layout::Item;
use crate::layout_tree::LayoutTree;

/// A template for a new page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTemplate {
    /// Every display the Window has, arranged for the footage (the Default layout is the fixed arrangement of the
    /// seven it is made for). The list comes from the registry, so it stays true when a display is added (#334).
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

    /// The displays the page holds, in reading order. `registry` is every Panel's display name, in Panel order (a
    /// display with further instances is named once for each, and held once): All Panels takes each display in it
    /// once, in registry order, with no list of its own to keep up to date.
    pub fn displays(self, registry: &[&'static str]) -> Vec<&'static str> {
        let fixed: &[&'static str] = match self {
            PageTemplate::AllPanels => {
                let mut all: Vec<&'static str> = Vec::new();
                for name in registry {
                    if !all.contains(name) {
                        all.push(name);
                    }
                }
                return all;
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
        fixed.to_vec()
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

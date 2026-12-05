//! The All Panels page (#215, spec #196, ADR 0041; the one built-in page the New page menu offers besides Empty,
//! the rest being the user's own pages, #341): every display the Window has, arranged once with Auto layout for the
//! footage's aspect, so it starts well for the picture in front of the colourist.

use crate::auto_layout::Item;
use crate::layout_tree::LayoutTree;

/// The menu entry and the name of a page made from it.
pub const ALL_PANELS: &str = "All Panels";

/// The displays the All Panels page holds, in reading order. `registry` is every Panel's display name, in Panel
/// order (a display with further instances is named once for each, and held once): each display in it once, in
/// registry order, with no list of its own to keep up to date (#334).
pub fn all_panels_displays(registry: &[&'static str]) -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Vec::new();
    for name in registry {
        if !all.contains(name) {
            all.push(name);
        }
    }
    all
}

/// The page's layout for `panels` (the Panel each of [`all_panels_displays`] is, in order), arranged by Auto
/// layout for `aspect` in `area`. `items` are by Panel, for every Panel of the Window. When the Window has no room
/// for an arrangement that keeps every Panel at its least size, the plain halving of the Panels is kept.
pub fn all_panels_tree(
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

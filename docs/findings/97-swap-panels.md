# #97: drag a Panel onto another to swap

> **Since then (2026-11-29):** the grid was replaced by a layout tree of tab groups and pages (ADR 0038 to 0041; findings [204](204-layout-tree.md) and [212](212-pages.md)); a swap is now Shift while docking by dragging (finding [210](210-dock-by-dragging.md)).

What ticket #97 showed on 2026-11-18, at the pure layout seam (`app/tests/panel_grid.rs`, no GPU).

- Swapping two Panels gives each the other's cell and span; swapping a Panel with itself changes nothing; the swap survives a save and reload of the grid text.
- A press decides between a border drag and a Panel drag by where it lands: on a border (including one in a gap) it is always a border drag, on a title bar a Panel drag, on a display nothing. The two are never both.
- The Panel under a drop point is found from its cell; a gap holds none, so a drop there cancels.

Not verified (a person at the app): the feel of the drag and the quiet outline on the target.

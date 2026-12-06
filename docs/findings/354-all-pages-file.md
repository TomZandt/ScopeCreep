# 354: saving and loading all pages as a ScopeCreep file

Ticket #354 (spec #350, ADR 0068 addendum, ADR 0041 addendum). Tested on Linux (Hyprland on Wayland), 2026-12-06, with feed-synth on its own Feed, the app with `--no-scripting` and its own settings folder (`XDG_CONFIG_HOME` in `.testdata/`), clicks by ydotool, keys by ydotool and wtype.

## In the real window

- The settings folder started with a changed set: the shipped pages without Skin Tone and Warnings (5 pages), page 3 (Colour Chart) shown, and the Waveform on Overlay. A colleague's file of two pages (Grade: Waveform over Vectorscope, the Vectorscope on 200 % only; Check: a second Waveform beside the Channel Viewer) was copied into `saved/all-pages/` by hand.
- The Layout menu ends with **Save all pages...**, **Load all pages...**, **Save a copy of all pages to...** and **Reset all...**, no hotkeys beside them. A tab's right-click menu has none of them (the menu bar seam covers it).
- **Load all pages...** listed "Colleague" with "2 pages" where a hotkey would be, a separator, Browse..., Back.
- Picking it put the confirm row in the Layout menu's place: "Load all pages?", "Replaces your 5 pages with 2: Grade, Check", "Your current pages are kept as previous-pages.scopecreep", then Cancel and Load. Enter took Cancel: the menu closed, the five pages stayed, and no `previous-pages.scopecreep` was written.
- Load replaced the set: tabs "[1] Grade" and "[2] Check", page 1 shown (the file was saved on page 2), the Vectorscope on 200 % only, the notice "Loaded 2 pages from Colleague. Your previous pages are kept as previous-pages.scopecreep". `previous-pages.scopecreep` held the five pages as an all-pages file.
- Restore: with that file copied into `saved/all-pages/` (Browse... would read it from the settings folder, but the portal's chooser cannot be driven by synthetic keys, finding 351), Load all pages listed it as "previous-pages 5 pages"; its confirm row read "Replaces your 2 pages with 5: Default, Channel Viewer, Colour Chart, ..." (three names, then an ellipsis). Load put back the five pages on page 1, each Panel as before, and the Waveform back on Overlay in `panel-settings`.
- **Save all pages...** turned the menu into "Save all pages as" with the field "All pages|" (the caret); typing " B" and Enter wrote `saved/all-pages/All pages B.scopecreep` with the notice "Saved all pages as 'All pages B'". After #353 merged, Save all pages uses Save page's name row: "Save all pages as", the field, Save, Cancel. Typing " B" again and Enter asked "Replace 'All pages B'?" with Cancel first; Enter took Cancel and the file was unchanged.

## Notes

- The restore shows page 1, not the page that was shown before the load: Load all pages always shows page 1 (spec #350), and the kept file is loaded like any other.
- A file whose every page holds only displays this version lacks has no page left to show; the start-up function then opens the shipped pages. Only a file from a later version with new displays could do that.

## Not checked here

- Browse... and Save a copy of all pages to... in the real window: the portal's file chooser cannot be driven reliably by synthetic keys (finding 351). Both use the same dialog code as the Panel's, checked in #351; the pure seam covers reading the file.
- Rename, Delete and Show in folder on a saved set, and a hover tooltip with the page names: the all-pages list in the Layout menu shows the page count instead, and the confirm row names the pages. Noted on #389, which builds the same right-click and hover for the drop menus.
- Windows and macOS.

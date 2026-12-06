# 353: saving and loading a page as a ScopeCreep file

Ticket #353 (spec #350, ADR 0068 addendum, ADR 0041 addendum). Tested on Linux (Hyprland on Wayland), 2026-12-06, with feed-synth on its own Feed, the app with `--no-scripting` and its own settings folder (`XDG_CONFIG_HOME` in `.testdata/`), a fresh install (the seven shipped pages), clicks by ydotool.

## In the real window

- A right-click on the **Exposure** tab shows the page's entries with a last group, **Save page...** and **Save a copy of page to...**; the menu bar's Layout menu has neither.
- **Save page...** put a name row in the menu's place: "Save page as", Name "Exposure|", Save, Cancel. Enter wrote `saved/pages/Exposure.scopecreep` with the notice "Saved the page 'Exposure' as 'Exposure'":
  ```
  ScopeCreep file 1.0
  Page	Exposure
  pages 1
  current 1
  page Exposure
  layout 2
  split row 0.5
  split col 0.5804688
  leaf 0 Channel Viewer
  leaf 0 False Colour - Stops
  split col 0.5804688
  leaf 0 Waveform
  leaf 0 False Colour - Arri
  Channel Viewer	chart	off
  Waveform	chart	off
  ```
  The page held Channel Viewer 4, Waveform 3 and the second False Colours; the file names them per page, with no instance number.
- **Delete page** removed Exposure. The **+** list then read: New page from, Empty, All Panels, the six pages, a line, **Saved pages**, Exposure, Browse..., a line, Back.
- Choosing **Exposure** added "[7] Exposure" at the end and showed it, with the same four Panels in the same arrangement, Link on, and the notice "Added the page 'Exposure' from Exposure. Delete page undoes it".
- **Save page...** on the loaded page with the same name asked "Replace 'Exposure'?" with Cancel then Replace; Enter took Cancel and the file was unchanged.
- The test driver had to send a small pointer movement before a click on a menu row: a cursor placed by `hyprctl` gives the Window no motion event, so the click lands where the app last saw the pointer. That is the driver, not the app.

## Not checked here

- **Browse...** and **Save a copy of page to...** in the real window: the portal's file chooser cannot be driven reliably by synthetic keys (finding 351). They use the same dialog path as the Panel's, checked in #351; the pure seam covers what a load does (`app/tests/page_file.rs`) and the adding to the saved pages (`app/tests/saved_list.rs`).
- A page with Chart on (Colour Chart) round-tripped in the window: the pure seam checks the Chart chip and Link come back, and the per-page binding is the one Duplicate page uses.
- Saved pages have no hover summary and no Rename, Delete or Show in folder in the New page list yet: #389.

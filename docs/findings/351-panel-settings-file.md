# 351: saving and loading a Panel's settings as a ScopeCreep file

Ticket #351 (spec #350, ADR 0068). Tested on Linux (Hyprland on Wayland, `xdg-desktop-portal` with the GTK and Hyprland backends), 2026-12-06.

## The rfd probe (before adopting the crate)

- `rfd` 0.18.0 is MIT. With `default-features = false, features = ["xdg-portal"]` it pulls in only `libc`, `log`, `percent-encoding`, `pollster` and `raw-window-handle` on Linux: no GTK, glib or zbus. `ldd` on the probe shows no GTK or glib library. `cargo deny check licenses` passes, and `scripts/third-party-notices.sh` lists rfd.
- The save dialog opened through the portal (the desktop's GTK file chooser), with the suggested name `Vectorscope.scopecreep` selected up to the extension, the `.scopecreep` filter named "ScopeCreep file", and the starting folder set. It returned the chosen path, and the dialog closed when the asking process ended.
- With the `wayland` feature off, rfd hands the portal no parent window. The portal logs "Unhandled parent window type" and the dialog opens as its own floating window, not attached to the ScopeCreep Window. It still works, and it opens over the Window that asked.
- Every native backend's async future is `Send` (`DialogFutureType` in rfd's `backend.rs`), so the app makes the dialog on the main thread and waits for it on another, and the Window keeps drawing while the dialog is open.

## In the real window (feed-synth, own settings folder, `--no-scripting`)

- The Vectorscope's popover shows **Save a copy of Panel settings to...** and **Load Panel settings...** right under the Panel heading, which carries the Panel reset icon. Load opens a list: "Load Panel settings", **Browse...**, Back.
- With the Vectorscope on 200 % only and Shadows, Save a copy to a typed name with no extension wrote `Grade.scopecreep` (the extension added):
  ```
  ScopeCreep file 1.0
  Panel	Vectorscope
  Vectorscope	plots	200
  Vectorscope	tonal	shadows
  ```
  The Chart chip (`chart off`) is not in it. The folder was remembered in `last-folder`, and the next dialog opened there.
- After changing the Vectorscope to 100 % only and All, Load > Browse... with that file put it back to 200 % only and Shadows. The notice read "Loaded Vectorscope settings from Grade.scopecreep. Reset this Panel undoes it". A second save noticed "Saved Vectorscope settings as Vectorscope.scopecreep".
- Typing a path into the GTK name field by synthetic keys is unreliable: the field scrolls so the leading `/` is out of sight, and text typed over a selection can double up. That is the test driver's problem, not the app's.

## Not checked here

- The dialog on Windows and macOS: CI builds them. The first Windows and macOS runs of the spec's checks will show it.
- A file refused in the real window (wrong kind, damaged, newer). The pure seam covers each (`app/tests/scopecreep_file.rs`).
- Seen in passing: other Panels' title-bar text is drawn over an open popover (#385). It is believed to predate this ticket.

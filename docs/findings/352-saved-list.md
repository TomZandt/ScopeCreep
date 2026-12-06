# 352: the saved list of Panel settings

Ticket #352 (spec #350, ADR 0068 addendum). Tested on Linux (Hyprland on Wayland), 2026-12-06, with feed-synth on its own Feed, the app with `--no-scripting` and its own settings folder (`XDG_CONFIG_HOME` in `.testdata/`), clicks by ydotool.

## In the real window

- Three Vectorscope files were put in `saved/panels/Vectorscope/` by hand (Bright room: 200 % only; Client: Hue vectors, Shadows; Night: 100 % only, Highlights). The Vectorscope's popover reads **Save Panel settings...**, **Load Panel settings...**, **Save a copy of Panel settings to...** under the Panel heading and its reset.
- **Load Panel settings...** listed Bright room, Client, Night (A to Z), a quiet line, Browse..., Back. Hovering Client lit the row with the accent edge and showed the tooltip "Vectorscope: Hue vectors, Shadows". Checked against the style showcase (`cargo run -p scopecreep --example style_showcase`): the same frame, rows, hover, group line and tooltip as its popover.
- The three loaded one after another, each changing the Vectorscope at once (one 200 % plot; one 100 % plot with Highlights; both plots with hue vectors), each with the notice "Loaded Vectorscope settings from <name>. Reset this Panel undoes it".
- A right-click on a file put its menu in the popover's place: the file's name, Rename, Delete..., Show in folder, Cancel. Delete... asks "Delete '<name>' for good?" with Cancel first; Enter took Cancel and the file stayed; Delete removed it and went back to the Load list. Rename turned the file's row into a name field; typing and Enter renamed the file on disk. Show in folder opened `saved/panels/Vectorscope/` in the desktop's file manager.
- **Save Panel settings...** turned its row into a field holding "Vectorscope"; typing " look" and Enter wrote `Vectorscope look.scopecreep` with the notice "Saved Vectorscope settings as 'Vectorscope look'". Saving as "client" asked "Replace 'Client'?" (the file's own name, whatever the case typed) with Cancel first; Enter took Cancel and the file was unchanged.
- A first build drew Delete's confirm as two heading lines, which put a group's quiet line between them; it is one line now.

## Not checked here

- Browse... adding a file to the list in the real window: the portal's file chooser cannot be driven reliably by synthetic keys (finding 351). The saved list seam covers the adding (`app/tests/saved_list.rs`), and Browse... itself was checked in #351.
- Windows and macOS: Show in folder hands the folder to the system's opener (`rundll32` on Windows, `open` on macOS), not tried there.
- A list longer than the Window cannot reach its last rows: #388.

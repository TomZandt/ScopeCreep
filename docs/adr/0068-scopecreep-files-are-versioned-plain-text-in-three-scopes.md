# ScopeCreep files are versioned plain text, one format for three scopes

Date: 2026-12-06 (spec #350, built from #351). Decided with the product owner in the grilling on #344.

Think of a recipe card rather than a photo of the dish. The card says what went in, anyone can read it and copy it out, and a cook with an older kitchen can still follow the steps they have the tools for. A ScopeCreep file is that card for how the scopes are set up.

## Context

A colourist who tunes a Panel, arranges a page or builds a whole set of pages has no way to keep that work apart from the app's own state, keep several versions, or give it to a colleague. Once files like this are shared they live in other people's folders and messages, so their format is hard to change: a later build must still read them, and an older build should not choke on a newer one.

## Decision

- **One kind of file for all three scopes**, extension `.scopecreep`: a Panel's settings, a page, or all pages. "Preset" is only the informal word for one.
- **Plain text.** Line 1 is the format and a `major.minor` version (`ScopeCreep file 1.0`); line 2 is the kind (`Panel<TAB>Vectorscope` for a Panel's settings); then the panel-settings text the app already writes (`panel<TAB>key<TAB>value`), reused as it is. A Panel file writes its lines under the display's name, not the instance's ("Vectorscope", never "Vectorscope 2").
- **Versioning.** A newer major version is refused ("made by a newer ScopeCreep"). A newer minor version, an unknown key or a value this build does not offer is skipped and named in the notice, and the rest loads. A display's former name still loads (`modern_key`).
- **What a file never holds:** a path, user name or machine detail; a chart position; the Chart chip and Link (they are per page, #334, so a Panel file neither carries nor overwrites them); zoom and pan (the view, not settings); hotkeys, accent, update preferences or Window size.
- **Loading a Panel file** replaces that Panel's settings with the file's at once, without a confirm (Reset this Panel is the way back; it is not in Ctrl+Z, ADR 0041). A file for another display, a damaged file, a newer major version or a file that is not a ScopeCreep file changes nothing and says why in plain words.
- **Golden files** (`app/tests/golden/`) guard the format: a change that alters them is a version bump, not a test to update.
- **The system's own file dialog** through the `rfd` crate (MIT), with only its `xdg-portal` backend on Linux, so GTK is not linked and the dialog is the desktop's own through the portal; the native dialogs on Windows and macOS. It filters on `.scopecreep`, suggests the Panel's name and opens in the last folder used (`last-folder` in the settings folder, ADR 0057). It runs on its own thread so the Window keeps drawing.

## Alternatives considered

- **Clipboard only** (copy and paste text). Needs no dialog and no files, but nothing is kept: a set-up cannot sit in a folder, be dated or be found next week. Kept as a follow-up on top of the same text.
- **Dialog only, no saved list.** Simplest, but a colourist would browse for a file every time. The saved list (#352) puts the user's files one click away, with the dialog for files from elsewhere.
- **JSON or TOML.** Familiar to developers, but a second format beside the panel-settings text the app already reads and writes, with a parser to add. The existing text is already plain, diffable and pasteable.
- **A binary or zipped format.** Smaller, but it cannot be read in a chat message or compared, which is the point of sharing.

## Consequences

- Line 1 and line 2 are fixed for good. New kinds (a page, all pages) are new words on line 2 under the same format line.
- An older build loads what it understands of a newer minor file and says what it skipped, so sharing across versions works.
- `rfd` is a new dependency: its notice is generated into every Installer (ADR 0062), and on Linux the file dialog needs `xdg-desktop-portal` with a file chooser backend (every mainstream desktop has one).

## Addendum: the saved list is a plain folder, a sub-folder per kind (#352)

The saved list is `saved/` in the settings folder (ADR 0057), with Panel settings in `saved/panels/<display>/` (`saved/panels/Vectorscope/Grade.scopecreep`); pages and all pages get their own sub-folders under `saved/` in #353 and #354. A file's name in the list is its file name without `.scopecreep`, so there is no index file to keep in step: copying a file into the folder adds it, deleting it removes it, and the list is read again each time a Load list opens.

- **The kind is read from the file, not trusted from the folder.** A list shows only files whose line 2 names its display (by its current name, so a former name still counts); a Waveform file or a stray text file dropped into the Vectorscope's folder is not listed.
- **Names are file names on every system.** A typed name keeps no `/ \ : * ? " < > |` or control character, no leading or trailing space or full stop, at most 24 characters (a page name's length). Two names that differ only in case are the same name (they are the same file on Windows and macOS): saving asks Replace? and Replace keeps the file's own name.
- **Adding from elsewhere** (Browse...) compares text, line ends aside: a file already in the list under any name is not added again; a different file whose name is taken becomes "Name (2)", "Name (3)".
- **No trash.** Delete removes the file after a confirm row; Show in folder is the way to reach the files by hand.

Considered: an index file listing names and paths (more to keep in step, and a file copied in would not appear); a folder per display under the display's instance name (a list per instance would split one Panel kind's files).

## Addendum: a page file and the saved pages (#353)

- **A page file** is line 1, then line 2 `Page<TAB><name>`, then the pages text the app saves holding that one page (`pages 1`, `current 1`, `page <name>`, its layout), then each of its Panels' lines in the panel-settings text: its chosen settings, the Chart chip among them, and its remembered Link (`state:link`). Zoom, pan, a Loupe's place and a chart's position are never in it. The pages text never holds a tab (a page name keeps no control character), so a line with a tab is a setting. Panels are named per page, not by the Window's instance ("Waveform", then "Waveform 2" for the page's second), and renumbered on load (ADR 0041 addendum for #353). Guarded by `app/tests/golden/page-exposure.scopecreep`.
- **Loading** a display this version lacks drops that Panel and names it; a setting it lacks is skipped and named; the rest loads. A Panel file given to Load page, or a page file given to a Panel, is refused naming what it holds, nothing changed.
- **The saved pages** are `saved/pages/` in the settings folder, read from the files as the Panel lists are: only files whose line 2 says `Page` are listed. They are a section of the New page list (the **+** and Layout > New page from) after the user's own pages, A to Z, then Browse...; Save page... in a tab's right-click menu asks the name in the menu's place (the page's name suggested; a name in use asks Replace? with Cancel first).

## Addendum: the all-pages kind (#354)

- **Line 2 is `All pages`**, then the pages text as the app keeps it (`pages 1`, the shown page, the tab order, each page's name and layout), then the panel-settings text of every Panel. A page line never holds a tab (a page name drops control characters) and a settings line always does, so the two parts need no marker: the first line with a tab starts the settings, and a page line after it is damage.
- **What it holds of the settings:** every Panel's chosen settings, each page's Chart chip and each page's Link (remembered state kept with its picture Panels' keys, #334). No other remembered state: a Loupe's spot is the view, like zoom and pan.
- **Instances** are written as the pages name them ("Channel Viewer 2"). Loading removes every further instance first and makes the file's afresh, so the numbers match the settings in the same file and no loaded page takes a Panel of the set it replaced (ADR 0041 addendum, #354).
- **A display this version lacks** is dropped from its page and named in the notice; a page left with none is dropped. A Panel file, a page file or any other kind given to Load all pages is refused, naming what it holds when this build knows.
- **Saved list:** `saved/all-pages/`, listing only files whose line 2 says all pages; each row shows how many pages it holds, and the confirm row names the first three.
- A golden file (`app/tests/golden/all-pages.scopecreep`) guards the kind.

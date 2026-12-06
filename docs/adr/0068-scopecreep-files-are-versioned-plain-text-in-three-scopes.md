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

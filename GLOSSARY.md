# ScopeCreep

An external monitoring app for DaVinci Resolve: it receives the picture Resolve is playing and shows it alongside professional-grade scopes and picture views on any screen.

## Language

**Feed**:
The single stream of frames ScopeCreep receives from Resolve, equivalent to what Resolve's Video Clean Feed shows. Every Scope and Picture View is derived from the one Feed; nothing takes its own copy from Resolve.
_Avoid_: Input, stream, signal

**Feed loop**:
The app's one step per poll of the Feed: take a new frame, convert it once, hand it to every display, measure the frame on screen again when a setting or the Colour Setup changed, and remake the labels. The app's Feed thread and the display tests run the same code.
_Avoid_: Feed thread (that is only where it runs)

**Feed protocol**:
The layout of the shared memory the Sender and the app share, specified in `feed/PROTOCOL.md`, with a version of its own (major.minor, 1.2 now, separate from the product version). A reader refuses a Feed of another major version; a minor version only adds. The About popover, `--version` and Diagnostics show it ("Feed protocol 1.2").
_Avoid_: Wire format, IPC, Feed version (on its own)

**Locator**:
On Windows and macOS, what the Feed's name (`Local\scopecreep-feed`, or `/scopecreep-feed` on a Mac) holds: one page with the number of the Feed now published, each Feed being its own mapping beside it (`Local\scopecreep-feed.N`, `/scopecreep-feed.N`). Publishing a Feed is storing its number there. A Windows mapping's name can't be moved to a new Feed while anyone holds the old one, and macOS cannot rename shared memory, so the name points instead. Every process using a Feed keeps the locator open (ADR 0049, ADR 0052, `feed/PROTOCOL.md` "Locator"). Linux has none: the Feed file is renamed into place.
_Avoid_: Index, pointer page, directory

**Feed Source**:
Where the Feed comes from. Today that is always the Sender; a Capture is the other kind, decided but parked and not built.
_Avoid_: Input, source type, tap

**Sender**:
The OFX plugin placed in a Resolve project that hands each frame Resolve renders to scopecreep. In Resolve it is called **ScopeCreep** (Effects > OpenFX > ScopeCreep), the name of the app; its OFX identifier is `com.scopecreep.sender`. When several Senders in one Resolve render the same frames in step, the one created first in that Resolve (the lowest instance number) drives the Feed and the app flags the others (`app/src/senders.rs`, `feed/PROTOCOL.md` "More than one Sender"). ADR 0024 decided that the last Sender in the frame (in practice the last timeline node) should drive instead, with a warning whenever more than one is active; that rule is not built yet (#38). Former label, in past findings and changelog entries: "ScopeCreep Sender" (group "ScopeCreep"); a development build once also listed a second entry standing in for the Stage 0 probe, now gone.
_Avoid_: Connector, link, OFX node, tap

**Viewer Frame**:
A frame Resolve renders because it is the frame on screen, as opposed to thumbnail renders, background cache renders and repeat renders of the same frame. Only Viewer Frames reach the Scopes. Resolve flags thumbnails (the Sender never feeds them) but not cache renders, so the app tells cache renders apart by the pacing of renders: a cache fill runs faster than real time, in numbered order, often two frames at once.
_Avoid_: Current frame, live frame, real frame

**Viewer gate**:
The part of the app that decides from the pacing of renders alone which Feed frames are Viewer Frames: steady playback, a scrub or step, or a cache fill (`app/src/viewer_gate.rs`, ADR 0031).
_Avoid_: Frame filter, cache detector

**Capture**:
A Feed Source that would read Resolve's video output from Blackmagic capture hardware. Decided but parked: nothing in the app reads a capture card yet.
_Avoid_: Ingest, input card, hardware feed

## Colour management

**Timeline Colour Space**:
The colour space a Resolve project grades in, such as DaVinci Wide Gamut / DaVinci Intermediate or ACEScct. Pixel values here are not what the viewer sees.
_Avoid_: Working space, project colour space, log space

**Output Colour Space**:
The colour space Resolve delivers to the monitor and the render, such as Rec.709 Gamma 2.4 or Rec.2100 PQ. This is what the client sees.
_Avoid_: Display space, ODT (except when talking specifically about ACES), delivery space

**Colour Setup**:
Everything about a Resolve project's colour pipeline that the Scopes depend on: colour science mode, Timeline Colour Space, Output Colour Space, tone and gamut mapping, ACES version and output transform, and Levels. A Colour Setup always says where it came from: the project (read by script) or set manually (on the Sender node). Set manually wins.
_Avoid_: Project settings, colour config, colour pipeline

**Measured Space**:
The colour space the Scopes measure, by its primaries and white point (Rec.709, P3-D65, P3-DCI, Rec.2020, Rec.2100 PQ or HLG): it follows the Output Colour Space. There is no switch to measure in the Timeline Colour Space; only False Colour - Stops reads the Timeline Colour Space frame (ADR 0009).
_Avoid_: Scope space, analysis space

**Output Conversion**:
Turning a Sender's Timeline Colour Space frames into Output Colour Space. Every Output Conversion is labelled either exact (matches Resolve bit for bit) or approximated (and says why).
_Avoid_: CST, transform, ODT

**Levels**:
Whether code values use the full range (data levels) or the legal range (video levels), as set in Resolve (Project Settings, Video Monitoring, Data levels). On the Scopes' 10-bit scale, video levels put black at code 64 and white at 940; data levels put them at 0 and 1023. Inside Resolve, and in the Feed, values are the same whichever Levels the project uses: Levels only say which codes they are delivered as.
_Avoid_: Range, data range, legal/full (on its own)

## Setup

**Setup Checklist**:
The short list of exact fixes that appears only while something ScopeCreep needs is missing, and disappears once everything works.
_Avoid_: Onboarding, wizard, warnings panel, status page

**Installer**:
The one download per platform that puts the app in place and the Sender in Resolve's OFX plugins folder: a `.pkg` on macOS (Apple Silicon), a setup `.exe` on Windows, and a `.tar.gz` with an install script on Linux.
_Avoid_: Package, bundle (the Sender's own folder is the OFX bundle), build

**Release**:
A numbered version (vX.Y.Z) published for download, carrying an Installer for each platform whose UHD 50 performance check has passed on that build (macOS is the one exception, in on a 1080p 50 check, ADR 0059). While the version is 0.y.z every Release is a pre-release.
_Avoid_: Drop, ship, publish (as a noun)

**Test build**:
Installers built on request from any commit, downloadable for a short time to try a change before it becomes a Release. Never published and never numbered as a version.
_Avoid_: Nightly, beta, preview, snapshot

**Update check**:
The app's one look, at start-up, for a newer Release that has an Installer for its platform. It can be turned off, and it says nothing when offline. When it finds one, a dialog offers Update, Skip this version or Later. Update installs that Installer where the app can, and otherwise opens the Release's page.
_Avoid_: Auto-update (nothing installs without the user), phone home

**Diagnostics**:
The facts and recent log lines Report a problem can attach: app version, Feed protocol, operating system, CPU, GPU and driver, whether Resolve and the Sender are connected (and the Sender's version), non-identifying settings and the Resolve and OFX host versions the Sender recorded, the last lines of the app's log and of the Sender's own log (a small capped file the Sender writes into the same folder), with the home folder and user name redacted. Never project or clip names, file paths or picture data. It fills in the public GitHub issue, so the user reads all of it before submitting.
_Avoid_: Telemetry, analytics, phone home

**Crash report**:
The Diagnostics the app writes to disk when it closes unexpectedly, offered for reporting at the next launch with one quiet line, never a modal. The app sends nothing itself.
_Avoid_: Crash dump (a native minidump is a different, later thing), telemetry

## Displays

The displays, by their name now. Each Panel is one of these (a page can hold the same display more than once: its Panel title then adds the instance number, "Waveform 2", only when the page holds two or more of it). Choosing lists (Add panel, a Panel's edge **+**, Replace with…) list them A to Z. Former names are still read from every saved file (settings, layouts, pages, copies like "Clean picture 2"), and new names are written from the next save on (the rename of the displays, #196).

| Display | Kind | What it is for | Former name |
|---|---|---|---|
| Channel Viewer | Picture View | The Output picture untouched, with Y R G B channel chips and the Loupe: the hero | Clean picture |
| False Colour - Arri | Picture View | The Output picture in ARRI-style luma bands, with a legend | ARRI False Colour |
| False Colour - Stops | Picture View | The Timeline frame in stops from middle grey (Zones, or Grey +1), with a legend | Stops False Colour |
| Saturation | Picture View | Luma in grey with saturation laid over it, cool to hot, with a legend | Saturation heatmap |
| Skin Tone | Picture View | Pixels near the skin-tone line painted solid yellow, green or magenta | Skin tone, Skin Tone Panel |
| Gamut Warning | Picture View | The Output picture with channels outside the Levels' range painted blue (below) or red (above); not in the default layout, added with Add panel | Gamut/legal warning |
| Neutrals | Picture View | Pixels whose R, G and B are within a tolerance of each other painted green over Luma grey, or, in Cast mode, tinted towards the colour they are off by; not in the default layout, added with Add panel | Highlight Neutrals, Highlight neutrals |
| Chromaticity | Scope | Every pixel placed on the CIE 1931 xy diagram with the gamut triangles of the Output and Timeline Colour Spaces; not in the default layout, added with Add panel | CIE plot, CIE chromaticity |
| Vectorscope | Scope | Cb across, Cr up: hue is the angle, saturation the distance; 100 % and 200 % side by side | (unchanged) |
| Vectorscope - White Balance | Scope | A magnified Vectorscope plane for a cast, drawn as small soft points, with a Tolerance slider (the circle, 1.0 ΔE by default, accent while the cloud's average is inside and red when outside), a Range slider that zooms against it (the edge is N times the tolerance, 2 by default, or Full) and a readout in delta E 2000 for the picker's own lightness: a cloud of the pixels in the picker's box on a Channel Viewer, or with its Chart chip the six greys of the drawn chart, one cloud each, against fixed neutral targets and tolerance boxes; not in the default layout, added with Add panel (ADR 0066) | (new, #335) |
| Waveform | Scope | Luma (and Y R G B, Colorise) per column of the picture | Luma waveform |

Built and tested but kept out of the Window (parked, #121; Gamut Warning, Neutrals and Chromaticity came back in #222), by the flag `IN_WINDOW` in `app/src/display.rs`:

| Display | Kind | Why it is parked |
|---|---|---|
| Black and white | Picture View | Parked (#121): the Channel Viewer's Y chip does its job |
| Colour Waveform | Scope | Parked (#121): the Waveform's Colorise chip does its job |
| Channel view | Picture View | Parked (#121): the Channel Viewer's chips and Loupe do its job |

**Window**:
The whole ScopeCreep app on screen: every Panel, the labels and the status line.
_Avoid_: App (for the screen area), screen, workspace

**Chrome**:
Everything the Window draws that is not a measurement: the menu, labels, scale numbers, status line, borders and gaps. It is neutral grey and draws only through the style tokens.
_Avoid_: UI, theme

**Colour Setup line**:
The one line at the right end of the menu bar row that says the Colour Setup (it is cut with an ellipsis to the room beside the menus, and its full text is the hover): Timeline → Output, Levels, where it came from, and whether Output Conversion is exact or approximated. The Panels do not repeat it (ADR 0042). Former name: the top bar, when it was a row of its own under the menu bar.
_Avoid_: Top bar, header, toolbar

**Accent colour**:
The one colour in the Window's chrome (default #d2ff00, the user's choice in Settings > Appearance > App accent colour). It marks state only, as thin lines and text, small and away from the picture, and is never on measurement data, except the Waveform's Chart-mode target boxes and their labels (ADR 0065). Hover is never the accent (ADR 0044).
_Avoid_: Theme colour, highlight colour

**Interface font**:
DM Mono, bundled with the app: every piece of Window text (labels, values, menus, tags, tooltips, Panel names, chips) is set in it, Regular, with Medium for emphasis (the focused Panel's name, headings). Every digit is as wide as every letter. No system font is used for chrome text (ADR 0045).
_Avoid_: Number font, system font, UI font

**Wordmark font**:
Anton, bundled with the app: used only for the wordmark and display headings (the About popover's title, the Stylesheet), never small chrome (ADR 0045).
_Avoid_: Logo font, heading font

**Icon font**:
Lucide, bundled as a font subset to only the glyphs the Window draws (plus, chevrons, reset, ellipsis, close). Each icon is one `Icon` in the app, drawn as a text glyph tinted by the text colour (ADR 0046).
_Avoid_: Icon set (for the font), glyph (for an icon)

**Title bar**:
The strip across the top of a Panel: its name (or its tabs) and tags, its own chips (a "+N" chip for those that gave way), a rule, the view block on a picture Panel, and the settings button, with an accent line along its top while the Panel has the focus. When narrow the chips give way first, then the tag, then extra tabs, then the name is cut.

**Settings button**:
The ellipsis icon at the right end of every Panel's title bar, always in the same place: it opens the Panel's Popover.
_Avoid_: Menu button, kebab, gear

**Popover**:
The small menu a Panel's settings button (or a right-click on the Panel) opens: the Panel settings that are not on its toolbar, with a Slider row for each amount, then the Panel section (Replace with…, Duplicate right, Duplicate below, Close) with the Panel reset icon in its corner, and under the reset Save Panel settings..., Load Panel settings... and Save a copy of Panel settings to... (#351, #352). It is drawn by the app over the Panels and closes on a click elsewhere or Escape. The About popover is the same component.
_Avoid_: Context menu, dropdown, dialog

**Title bar tag**:
A short word in a Panel's title bar for state that changes how to read that Panel ("approximated", "unconverted", "Rec.709 assumed", a zoom, a non-default setting). Defaults are not tagged. The Panel's full label is its hover.
_Avoid_: badge, subtitle

**Status line**:
The line along the bottom of the Window with playback and performance only: the rate, dropped frames and why, and the timeline feeding the Window. What it leaves out (Sender instance, process, versions) is its hover.
_Avoid_: footer

**Notice**:
One quiet line above the status line, in the same size, never over the picture: a layout change that was refused or done differently (no room, joined as a tab), an update downloading, or what the Feed says needs attention (a Sender error, more than one Sender, short of GPU memory).
_Avoid_: Toast, alert, popup, banner

**Style token**:
A named colour or size by role (`TEXT_SECONDARY`, `SPACE_MARGIN`), kept in one module; chrome never uses a raw value.
_Avoid_: Theme colour, constant

**Stylesheet**:
The one page that shows every component of the UI (chips, segmented controls, sliders with a value box, the settings button, the popover and tooltip, title bars with the focus line, the "+N" chip and the view block, tab strips, the edge +, the dock overlay, the Appearance panel, the menu bar, the Colour Setup line (captioned "Top bar" there) and the status bar, the legend strip) in every state, accent states included, at 1x and 2x: how every element looks and feels, and the reference a UI change is checked against. `cargo run -p scopecreep --example style_showcase` draws it to PNG images; the style tokens it draws from are the stylesheet's values. Earlier records call it the style showcase (#115).
_Avoid_: Style showcase, theme page

**Measurement colour**:
A colour that is data, not style: a false colour band, the heatmap palette, a skin tint, a trace colour. It lives with its display and is exempt from the style check.
_Avoid_: Theme colour

**Component**:
A part of the chrome every surface shares: chip, segmented control, slider with a number, popover, tooltip, Panel frame and title bar, Colour Setup line, status bar, legend strip. Each is a pure size and hit-area description with a drawing in every state (Normal, Hover, Pressed, Disabled).
_Avoid_: Widget, control (for the whole set)

**Chip**:
A small toggle on a title bar: a letter or short word, grey when off, the accent (or its channel's colour for R, G, B, Y) when on. A row of chips behaves in one of four ways: single (one always on), multiple (any combination, at least one on), toggle (free to be off) or one or none (at most one on; clicking the lit one turns it off).

**Toolbar**:
The settings a display marks to show as chips on its Panel's title bar (the Channel view's Y R G B, one at a time (out of the Window); the Waveform's Y R G B, any combination with at least one on; the Channel Viewer's Y R G B, one or none, none being colour, the default, with the channel named as a tag when lit). The chips of one setting are a group, with a wider gap between groups than within one (the Vectorscope: plots, mono, tonal range). The popover holds the settings that are not on the toolbar. On a title bar too narrow for every chip, whole settings leave the bar from the right (only the chips give way, ADR 0040) and the popover offers them first; the settings button stays fixed at the right edge and nothing runs past the bar.

**Legend strip**:
The colour scale of a display, always horizontal: under the picture, full width, read left to right.
_Avoid_: Vertical legend

**Scale bar**:
The legend strip of False Colour - Arri and the Saturation: a bar proportional to a range (0 to 100 % of Output Luma, or 0 to the heatmap's scale), tick numbers along its top and marks under it at the meaningful points. Ticks thin out and marks drop out on a small Panel; text never overlaps.

**Panel**:
One area of the Window that shows one Scope or Picture View: one instance of a display, so a display can have more than one Panel (Panel instance). A Panel is closed with Close in its popover or the Layout menu, and Add panel brings one back (7 Panels by default, eleven displays to choose from; Black and white, Colour Waveform and Channel view are out of the Window but their code and saved settings are kept). The Panels sit in the current Page's Layout tree, in tab groups whose dividers the user can drag and which Panels can be docked into (ADR 0038).
_Avoid_: Pane, view, tile, window (for one display)

**Display**:
The shape every Scope and Picture View shares in the code: created for the target format, measures or takes the Viewer Frame already on the GPU, draws into its Panel, takes its settings and the Colour Setup, reports its label, and (Scopes) can be read back for tests. A new Scope or Picture View is one module with this shape, registered once.
_Avoid_: Widget, plugin, module (for a display)

**Picture stage**:
The one part of the code every Picture View draws through. It places the frame in its Panel (fit, centre, whole device pixels), flips it, keeps the GPU binding and the legend strip; a Picture View supplies only its colour rule, its values and optionally a legend. The Loupe is a shared piece on top of it, built from the Panel's own colour rule (`loupe.rs`).
_Avoid_: Renderer, canvas

**Zoom**:
How much of a picture Panel's frame is shown, in percent of source pixels: 100 % is one picture pixel to one device pixel. It runs from Fit to 800 %, free below 100 % and in whole steps (200, 300 ... 800 %) above, so every picture pixel is an exact square. The scroll wheel zooms toward the pointer; the Panel's view block says it, and Fit there takes the Panel (every picture Panel while Link is on) back to Fit. It is not a setting: it is not saved and every session starts at Fit (ADR 0035). On every picture Panel in the Window, each on its own, or all together while Link is on.
_Avoid_: Magnify (that is the Loupe), scale

**Pan**:
Moving a zoomed picture inside its Panel by dragging with the middle mouse button, as in Resolve's Viewer. The picture moves exactly as far as the pointer; its edge stops at the Panel's edge, so the Panel is never left empty, and an axis on which the picture is smaller than the Panel stays centred. Nothing to pan at Fit. Not saved.

**Fit**:
The zoom that shows the whole frame in the Panel, as a picture Panel always did. The view block's readout says how much that scales the frame: "23 %". A frame already larger than 100 % at Fit (a small frame in a big Panel) starts at Fit and zooms on in whole steps. Z (a Hotkey) toggles the picture Panel under the pointer between Fit and the zoom and spot it last left, like Resolve's Shift+Z.

**Link**:
One switch per page (#334), in every Panel's view block (lit while on): turning it off on the Chart page leaves the other pages linked. It is on for a page with nothing saved. With Link on, every picture Panel of the page shares one zoom and one centre point in picture coordinates, so Panels of different sizes look at the same pixels and each fits its own Panel at Fit; scroll, middle-drag and Fit on any of them move all of them. Turning it on brings every Panel to the zoom and spot of the Panel whose Link was clicked; turning it off leaves each where it is. Link is remembered between sessions with the page's picture Panels (a copy of a page copies it, and a file saved when Link was one switch for the Window gives that value to every page once); zoom and pan are not (ADR 0035, 0041, 0015).

**Matte**:
A black bar around the picture: whole rows at the top and bottom, or whole columns at the sides, in which every pixel is exactly black. The Picture stage finds them once per frame and draws them black on every Picture View. A black pixel inside the picture is not a matte.
_Avoid_: Letterbox (that is one kind of matte), border

**Panel grid**:
The columns and rows the Panels sit in, each Panel at a cell with a span of columns and rows, every cell used. Only an old saved grid is one now: it is read and converted to a Layout tree (the old default was the Channel Viewer 3 × 2 at the top left with the Waveform and the Vectorscope beside it). Column and row sizes are weights, so border positions the user dragged stay valid at any window size. Each Panel has a thin border and a title bar with its label at its top.
_Avoid_: Layout for the grid (a Layout is a saved arrangement of it), dock

Since spec #196 (ADR 0038) the grid is replaced by the **Layout tree** below, built in #204; this entry is kept for the old saved layouts, which convert when they are a sequence of cuts.

**Layout** (named):
An arrangement of the Panel grid saved in one of nine slots (Ctrl+Shift+1 to 9 by default), shown again from the Layout menu on the Menu bar, which also saves, renames layouts and restores the default layout. A layout names its Panels, so one still opens after Panels are added or removed.
_Avoid_: Preset, workspace, profile

Since spec #196 (ADR 0041, built in #212) named layouts are **Pages**: the nine slots and their hotkeys are gone, and a saved layout is read once on the first run to make a page. The Layout menu entry above is superseded.

**Layout tree**:
The arrangement of one Page: a binary tree whose leaves are Tab groups and whose inner nodes are splits, each side by side or stacked with the share of its space (net of the gap) that its first child takes. It always fills the Panel area, so no cell is empty, and a Panel can never be smaller than the minimum Panel size (ADR 0038). Decided in spec #196 and built in #204, with tab groups of more than one Panel since #211: the Window draws from it, and a saved layout reads "layout 2" (an old grid converts when it is a sequence of cuts, otherwise the default layout is used). The **default layout** is the tree of the shipped Default page (`app/shipped/pages`, #348), the same whatever the footage: the Channel Viewer big at the left (about 58 % of the top row's width, 64 % of the height), at its right the Vectorscope beside the Saturation Panel with the Waveform under them, and along the bottom False Colour - Stops, False Colour - Arri and Skin Tone. It is what the Default layout Command and menu entry put on the shown page, what a missing or unreadable saved layout falls back to, and what the smallest Window size is worked out from.
_Avoid_: Grid (for the new model), dock, split view

**Tab group**:
A leaf of the Layout tree: one or more Panels sharing one area, one shown (its title bar holds a tab for each when there is more than one). Only the shown Panel measures and draws. A tab group with one Panel looks as a Panel does today. Built in #211: the middle of a Panel is where a dragged title joins as a tab ("Tab here"), a click on a tab shows that Panel, a tab dragged out docks elsewhere with the others staying, and a hidden Panel is handed no frame; when the tabs do not all fit the shown tab stays and a "+N" chip counts the rest.
_Avoid_: Pane, stack, container

**Panel instance**:
A Panel is one instance of a display with a stable id, so a display can be on the Window more than once. The first instance keeps the display's name as its settings key; further ones are "Name 2", "Name 3", numbered when created and never by position (ADR 0039). **Duplicate right** and **Duplicate below** (the Panel section of a popover) make a new instance that takes half of the Panel's cell and starts with a copy of its settings and remembered state; **Replace with** keeps a Panel's place and size and gives it another display on that display's defaults (a display's closed first instance comes back, else a further instance is made). Closing a Panel forgets its settings, and a closed further instance is removed so its number is free again. Zoom and Link reach every picture instance (built in #208).
_Avoid_: Copy (for the id), clone

**Duplicate** (right, below):
An entry in a Panel's popover that puts a new instance of the same display beside (right) or under (below) the Panel, at half its space, with a copy of its settings and remembered state; one undo step, refused with a notice when there is no room (ADR 0039).
_Avoid_: Clone, copy panel

**Replace with**:
An entry in a Panel's popover that lists the displays A to Z and puts the one picked in the Panel's place and size, on that display's defaults; one undo step (ADR 0039).
_Avoid_: Swap (that is Shift on a dock), change display

**Panel reset**:
The reset icon at the corner of a Panel popover's Panel section: puts every setting of that one Panel instance back to its display's defaults (#225). What the display remembers for itself (a zoom) and where the Panel sits stay.
_Avoid_: Clear settings

**Reset all Panels**:
A Command (id `panels-reset-all`, Settings menu, reassignable in the Hotkeys panel, no default hotkey) that does the Panel reset for every Panel instance on every page. Undo never touches display settings (ADR 0041), so it asks first, in a confirm row in the Settings menu's place (Cancel, which Enter takes, and Reset). The arrangement, zoom, Link, tabs, pages and the accent and app preferences are not touched (#228).
_Avoid_: Factory reset

**Reset all**:
A Command (id `layout-reset-all`, Layout menu only, not a tab's right-click menu; reassignable in the Hotkeys panel, no default hotkey) that puts the seven shipped pages and their Panel settings back in place of the user's, as a fresh install has them, page 1 shown and nothing to undo on any page. It asks first, in a confirm row in the Layout menu's place (Cancel, which Enter takes, and Reset), and keeps the user's pages and Panel settings as `pages.before-reset` and `panel-settings.before-reset` in the settings folder, restored by copying them back by hand; the copy is kept by the one "keep a copy first" function Load all pages also keeps its `previous-pages.scopecreep` with (#354). Hotkeys, accent, update preferences and the Window size are not touched (ADR 0041 addendum, #349). Not Reset all Panels, which keeps the pages.
_Avoid_: Factory reset, restore defaults

**Add panel**:
A Command (Layout menu, reassignable in the Hotkeys panel, no default hotkey) that opens the list of displays; picking one splits the focused tab group along its longer side (wider than tall: the new Panel on the right; otherwise below) at 50/50 and focuses it. The focused Panel is the one last clicked or added, and has a quiet outline. A page with no Panels shows one large Add panel button. Built in #206: an add with no room is refused with a notice that names the minimum Panel size. Every display in the list is always enabled: one already on the page is added as a further instance (#208). The **edge +** (built in #209): a **+** on each edge of a Panel, shown only while the pointer is over it, lists the same displays and puts the one picked on that side at 50/50 (the same operation as Add panel with a chosen side, with the same no-room notice, one undo step). Built in #211: a new Panel that has no room (Add panel, edge add or side dock) joins the focused (or target) tab group as a tab instead, with a notice that says so and names the minimum, as one undo step; only Duplicate still refuses.
_Avoid_: Insert, new window

**Dock**:
Dragging a Panel's title or tab onto another tab group: the outer quarter nearest an edge splits that edge, the middle joins the tab group as a tab, and Shift on drop swaps the two tab groups. The overlay shows the result before release; Escape cancels.
_Avoid_: Snap, drop zone (for the overlay)

**Page**:
A saved layout shown as a tab in the Page bar under the menu bar row (right-click a tab for the Layout menu's entries for that page, and Save page...): its own Layout tree, focused tab group and undo. The pages and the current page are remembered; a fresh install starts on the seven shipped pages, Default, Channel Viewer, Colour Chart, Exposure, White Balance, Skin Tone and Warnings (`app/shipped/`, ADR 0041 addendum, #348), and the first page of a fresh or migrated Window is named Default; only the current page's Panels measure and draw. New pages come from the New page list (the **+**, or Layout > New page from): Empty, All Panels (every display the Window has, whatever their number, the Vectorscope - White Balance Panel included, #334, #335; arranged once with Auto layout for the Feed's aspect, 16:9 with no Feed, and named after it), then each of the user's own pages by name, in tab order, which makes a copy of that page (each Panel's settings copied, Chart mode and Link with them, as Duplicate page does) so a page works as a preset (#341); there are at most 9, one for each of the keys 1 to 9, which go to pages 1 to 9, so every tab shows its number, "[1] Colour". Each page has its own Chart mode and its own Link (ADR 0041, `MAX_PAGES` in `app/src/pages.rs`). The number is the tab's position: drag a tab along the bar (or Ctrl+Shift+Left and Right, Move page left and right) to reorder them, and the numbers follow; the order is saved with the pages (ADR 0041 addendum, #336). A page can be kept as a ScopeCreep file: **Save page...** in its tab's right-click menu saves it into the saved pages (its layout, Chart, Link and each Panel's settings), and the New page list's **Saved pages** section, after the user's own pages, loads one as a new page at the end, never replacing one; its Panels get instances of their own, so it never takes another page's settings (ADR 0041 addendum, #353).
_Avoid_: Workspace (Resolve's word for its page arrangement), slot

**ScopeCreep file**:
A plain-text file (extension `.scopecreep`) that holds one of three things, its **scope**: a Panel's settings (**Save/Load Panel settings**), a page (**Save/Load page**) or every page (**Save/Load all pages**) (spec #350, ADR 0068). Line 1 is the format and its version, line 2 the kind, then the existing panel-settings or pages text. It holds no path, user name or machine detail, no chart position, no Chart chip or Link in a Panel's settings (they belong to the page), and no zoom or pan, so it can be sent in a message, kept in a folder and compared. Loading never touches hotkeys, the accent colour, update preferences or the Window size. **Save a copy to...** writes one where the system's file dialog says, and **Load > Browse...** reads one from there; Panel settings came first (#351), from a Panel's popover, under its Panel reset; **Save...** writes one into the **saved list** (#352). All pages (#354) is in the Layout menu: **Save all pages...**, **Load all pages...** (which replaces the set after a confirm row and first keeps the set it replaces as `previous-pages.scopecreep` in the settings folder, so restoring is the ordinary Load all pages on that file) and **Save a copy of all pages to...**. "Preset" is the informal word for a ScopeCreep file, not a separate thing.
_Avoid_: Setup (that is Colour Setup and the Setup Checklist), profile, config

**Saved list**:
The user's own ScopeCreep files, kept by the app in a folder in the settings folder, one sub-list per kind (Panel settings per display: `saved/panels/Vectorscope/`, ADR 0068 addendum, #352; pages: `saved/pages/`, shown in the New page list, #353; whole sets of pages: `saved/all-pages/`, in Layout > Load all pages, #354). Each Load list shows its kind's files A to Z, with what a file holds on hover, then Browse...; Save... writes into it under a typed name (Replace? asks first), a file loaded with Browse... is added to it ("(2)" on a name clash, not twice when identical), and a right-click on a file gives Rename, Delete (no trash) and Show in folder. Any `.scopecreep` file of the right kind copied into the folder is in it.
_Avoid_: Library, presets folder, favourites

**Page bar**:
The row between the menu bar row and the Panels: a tab for each Page ("[1] Colour"), a **+** after the last for a new page, and the Auto layout, Auto resize and Add panel buttons at its right end. A click on a tab shows that page, a double-click renames it, and a right-click opens the Layout menu's entries for that page (less Reset all), then Save page... and Save a copy of page to... (#353). With more tabs than room, the current tab always shows (ADR 0041).
_Avoid_: Tab bar (a tab group's tabs are in its title bar), page strip

**Auto layout**:
A button on the Page bar that re-arranges every Panel on the current Page, for the Feed's aspect and the Window: it keeps the Panels in reading order and picks the cutting of them into splits that gives the most useful area; a repeat press shows the next-best arrangement (the best 8, then back to the best), and any other change to the Page starts again at the best (weights: Channel Viewer 3, Waveform 1.6, Vectorscope 1.2, anything else 1; a tab group counts as its shown Panel), with no change and a notice when no cutting keeps every Panel at its least size. Above 9 Panels it halves the list instead of searching. Each press is one undo step, so Undo steps back through the variations, and it never runs by itself (ADR 0041).
_Avoid_: Auto-arrange, tidy, auto mode (it is not a mode)

**Auto resize**:
A button beside Auto layout that only resizes splits on the current Page so picture cells match the Feed's aspect; no Panel changes place and the nesting is unchanged (ADR 0041).
_Avoid_: Fit layout, auto fit

**Undo layout change**:
Ctrl+Z (a Command, also in the Layout menu, greyed when there is nothing to undo): steps back through the last 20 changes to the layout, one change at a time (a divider drag is one change). It holds the arrangement only, so it never touches a Panel's settings or state, and it is session only. Each layout tree keeps its own history, so each Page has its own (ADR 0041).
_Avoid_: Revert, history (for the control)

**View block**:
Fit, the Panel's zoom readout and Link, at the top right of every picture Panel's title bar (never a scope's), after a rule from the Panel's own chips and before the settings button, so it is always in the same place on a picture. The readout is a percentage ("62 %"); "Fit" is only the button; Link is the one Window-wide switch (ADR 0042).
_Avoid_: View toolbar, zoom bar

**View strip** (former term):
The row of Fit, a shared zoom readout and Link at the right end of the menu bar that ADR 0040 introduced in spec #196 (#205). Replaced by the view block on every Panel's title bar (#224, ADR 0042); it appears only in older changelog lines and ADR 0040.

**Command**:
Something the app does that a menu entry offers and a Hotkey can trigger, such as going to a page or adding a Panel. Every command is one entry in one table, with a label and a default Hotkey, and works from its menu with no Hotkey (ADR 0036).
_Avoid_: Action, shortcut

**Hotkey**:
A key, by its position on the keyboard, with Ctrl, Shift or Alt held, that triggers a Command while the app's window has focus. Ctrl is Cmd on a Mac: a hotkey is stored as Ctrl everywhere, so Ctrl+Z on Linux and Windows is Cmd+Z on a Mac, and menus show it so (#254). Each Command has at most one and no two share one; the defaults are the keys 1 to 9 (go to page 1 to 9; they never fire while a name, value or hotkey is being typed), Ctrl+Shift+Left and Right (move the page), Z (the Fit toggle), Ctrl+F (fill the Window) and Ctrl+Z (Undo layout change); every other Command has none (`app/src/commands.rs`). Assigned, cleared and reset in the Hotkeys panel by pressing the combination. Changes are kept in the settings folder. Escape, and plain Enter, Backspace and Delete are reserved. The save-into-slot hotkeys (Ctrl+Shift+1 to 9) went with the slots (ADR 0041).
_Avoid_: Shortcut, keybinding, accelerator

**Hotkeys panel**:
Settings, then Hotkeys…: every Command with its Hotkey, in the Settings menu's place. Click a Command and press the combination; Escape cancels, Backspace or Delete clears, a combination another Command holds is named with Replace or Cancel, and one Command or all of them can be reset to the defaults (ADR 0036).
_Avoid_: Keyboard settings, shortcut editor

**Appearance panel**:
Settings, then Appearance…: the App accent colour, as six swatches, a hex box, Reset and a notice when the accent reads poorly as text on a chip (ADR 0044).
_Avoid_: Theme settings, preferences

**Menu bar**:
The thin bar across the very top of the Window, with the Colour Setup line at its right end, drawn by the app in the style system's quiet chrome. It holds the app's own Commands in menus (Layout, View, Settings, Help), each entry with its Hotkey beside it. A menu opens on a click on its title and closes on a second click, a click elsewhere or Escape. Panel settings stay in each Panel's popover.
_Avoid_: Toolbar (that is a Panel's title bar chips), main menu

**View menu**:
The menu on the Menu bar between Layout and Settings for display choices that cover the whole Window. Its first entry, "Show legends", shows or hides the legend strip of every Panel that has one, by setting each Panel's own Legend setting (so a Panel can still differ afterwards); it is marked while every legend is on. It runs a Command with no default Hotkey.
_Avoid_: Display menu, Window menu

**Help menu**:
The last menu on the Menu bar, after Settings, and the only place in the everyday chrome where ScopeCreep speaks about itself: About ScopeCreep…, Licence…, Changelog…, Website, Report a problem…, Check for updates and Buy Me a Coffee…. Report a problem… opens a preview of the Diagnostics with a box for what happened, and its Open on GitHub button fills in a public GitHub issue (ADR 0054); About opens the About popover; Check for updates offers the Update dialog when a newer Release is already known, and otherwise checks first and opens the Releases page when nothing is newer; every other entry opens a page in the browser; the app goes online only for the start-up Update check (ADR 0048, a setting) and never asks for a donation unprompted.
_Avoid_: About menu, ScopeCreep menu

**About popover**:
The small popover Help, then About ScopeCreep… opens: the wordmark (there is no logo yet, #229), which is the name, the version and Feed protocol, who made it, the one-line licence summary, and links to the website, the licence and Buy Me a Coffee.
_Avoid_: About window, splash screen

**Filling the Window**:
Ctrl+F (a Hotkey) makes the Panel under the pointer take the whole Panel area, with the menu bar, Colour Setup line and status line still there; Ctrl+F again or Escape brings the page's layout back, and so does any change to it: going to, making or deleting a page, Default layout, Undo layout change, or adding, closing, duplicating or replacing a Panel. Display state, never saved; while a Panel fills the Window, borders and title bars can't be dragged.
_Avoid_: Fullscreen (the window itself never changes), maximise, solo

**Panel settings**:
What a display offers in its Panel's right-click menu (and chips on its title bar). Each is either a short list of choices or an Amount set with a Slider, so a display can't be set up to mislead. Kept per Panel between sessions. A setting that changes what is measured is named in the Panel's label.
_Avoid_: Preferences, options, properties

**Amount**:
A Panel setting that is a number rather than a list: a range, a step, a default, a unit and how many digits to show (trace brightness, soft spread, graticule brightness, a tolerance, a threshold, the heatmap scale). Trace brightness runs 20 to 300 % on the waveforms and 20 to 400 % on the Vectorscope and CIE plot, whose gain scale is wider. It is set with a Slider, kept as a plain number, always read back inside its range, and an older list value maps to the number it produced.
_Avoid_: Free number, value

**Slider**:
The row in a Panel's menu for a setting that is an amount (trace brightness, soft spread, graticule brightness, a tolerance, a threshold, the heatmap scale): a track with a handle, dragged with the mouse while the menu stays open; a value box with the number in the slider's unit, which a click types into (Enter accepts, Escape cancels) and whose arrows, or Up and Down, step it (Shift for big steps); and a circular reset icon that puts it back to its default (#225). The slider and the box stay in step. Its range is limited to sensible values and the value is kept per Panel.
_Avoid_: Dial, knob, spinner

**Scope**:
A display that measures the Feed's pixel values, such as a waveform, RGB parade or vectorscope.
_Avoid_: Monitor, meter, graph

**Vectorscope**:
A Scope that plots each pixel's colour as Cb across and Cr up, so hue is the angle and saturation the distance from the middle. One Panel shows it twice, joined as one scope: at 100 % (left) the whole picture, at 200 % (right) the same data at twice the radius. The two equal square plots touch with no gap, share one background with a faint divider at the join (graticule tone), and are sized and centred together as one 2:1 pair, so spare room in the Panel is outside the pair; a single plot (100 % only or 200 % only) fills the Panel. One label, one right-click menu and one set of settings serve both. Cb/Cr use the Measured Space's luma weights.
_Avoid_: Chroma scope, colour wheel

**Picker**:
The small box on a Channel Viewer that a Vectorscope - White Balance Panel reads: its pixels, one dot each, are plotted on that Panel. It is on a Channel Viewer only while a Panel with Chart off is linked to it, starts at the picture's centre, stays inside the picture, follows zoom and pan, and is never saved. Its side is a slider in the Panel's popover, 8 to 128 source pixels (32 by default), with the readout "Box 32 px, 1.7 % of the width". Not the removed White Balance readout (#315), which had bars and numbers (ADR 0066).
_Avoid_: White Balance box, eyedropper

**Tonal range**:
A chip on the Vectorscope's title bar (All by default, remembered per Panel, tagged when not All) that plots only the pixels whose Luma is in one third of the signal: Shadows below 30 %, Mids from 30 % to below 70 %, Highlights 70 % and above (Resolve's own Low and High boundaries, of Y with the Measured Space's weights; the Levels do not move them). It changes what is measured: the plot and the ring-clipping counts only include the plotted pixels. Resolve and Tektronix call it a luma-qualified vectorscope.
_Avoid_: Luma key, qualifier

**Saturation**:
A Picture View that draws the Output picture as its Luma in grey with saturation laid over it in a colour that strengthens with saturation, cool to hot: neutral areas show the grey picture, saturated areas a strong colour. Saturation is the distance from neutral on the vectorscope's scale (100 % is the vectorscope's outer ring).
_Avoid_: Chroma map, saturation false colour

**Skin-tone line**:
A line on a vectorscope from the middle at a fixed angle, where skin tones sit. Its angle is held in one shared constant (123° in BT.709 Cb/Cr, the angle Resolve 21.2's own vectorscope draws its line at, #60).
_Avoid_: I-line (that is the composite-video name), flesh line

**Skin Tone**:
Formerly the Skin Tone Panel. A Picture View of the Output picture in its own colours in which pixels whose hue is near the Skin-tone line are painted solid flat yellow (on the line), green or magenta (either side, out to the outer band); other and near-neutral pixels keep their own colour. Only hue matters, not brightness.
_Avoid_: Skin Tone indicator (Resolve's and others' name for their own tools)

**Hue vectors**:
A choice of graticule on the Vectorscope, next to Standard (the default). It adds a quiet neutral spoke from the middle to each of the six Colour targets, at the angle of the target's boxes, so a colour that has drifted off its hue line is easy to see. A drawing aid only: it follows the graticule brightness and never changes the trace, the clipping marks or the Skin-tone line.
_Avoid_: Hue lines, vector lines (Resolve's name for the setting is Scale Style)

**Colour targets**:
The six boxes on a vectorscope where red, yellow, green, cyan, magenta and blue colour bars land, for 75 % bars, 100 % bars or both at once (the user's choice; both is the default, with a hue's 75 % box inside its 100 % box in the same colour).
_Avoid_: Graticule (that is all the scale marks), boxes

**Luma**:
The single brightness value a Scope plots per pixel: a weighted sum of the encoded red, green and blue values, with weights set by the Measured Space's primaries and white point. A **Match Resolve** mode instead uses the weights Resolve's own waveform uses (Rec.709 weights for Rec.709 and P3 outputs, Rec.2020 weights for Rec.2020 and Rec.2100).
_Avoid_: Luminance (that is linear light, not this), brightness, Y (on its own)

**Trace density**:
How many pixels land in one spot of a waveform, measured against what that Panel and frame size lead us to expect (an even spread over all codes). The trace's brightness follows it like a phosphor scope, so the same frame looks the same brightness in a large and a small Panel.
_Avoid_: Intensity, heat

**Scope shader library**:
The one piece of shader code the waveforms and the vectorscope share: the phosphor response, the soft spread step and the plot, grid and trace greys. The trace brightness and soft spread settings change every scope through it.
_Avoid_: Common shader, shader utils

**Graticule brightness**:
The slider on every trace display (the waveforms, the vectorscope, the CIE plot) for how bright the grid, rings, targets and scale lines are, 20 % to 300 %, default 100 %. Drawing only, never in a tag, and the trace, clipping marks and measured shapes are never touched.

**Soft spread**:
A blur of the trace on the waveforms and the Vectorscope, a Slider in the Panel's settings from 0 to 3 device pixels (default 1; 0 is off). Drawing only: it never changes what is measured.
_Avoid_: Glow, blur, smoothing

**Picture View**:
A display that shows the Feed as an image, either untouched (the Channel Viewer) or remapped for inspection (false colour, black and white).
_Avoid_: Scope (for false colour), filter, LUT view

**Highlight Neutrals** (shown as Neutrals):
A Picture View that shows the Output picture in Luma grey and pixels whose red, green and blue are nearly equal (within a tolerance, a share of the full signal range, 3 % by default) in green, for checking that whites and greys are balanced.
_Avoid_: White balance check, neutral finder

**Cast mode** (Neutrals' **Cast** chip, off by default, remembered per Panel):
A second way for Neutrals to colour the near-neutral pixels (those within the tolerance): not green but tinted towards the colour each is off by, so a yellow-cast white tints yellow, a blue-ish grey blue, and likewise red, green, cyan and magenta, while a truly neutral pixel stays grey and pixels outside the tolerance stay Luma grey. The tint's hue is the pixel's Cb/Cr angle on the Vectorscope in the same Measured Space; its strength is the pixel's distance from neutral times the **Cast amplification** (a popover slider, 1 to 100 times, 30 by default), held to a maximum. Both the choice of pixels and the tint come from a small average of the picture around each pixel (a 9 pixel square that leaves out neighbours of a different brightness or colour), so grain does not speckle it; the grey under the tint is the pixel's own Luma. It shows how the darks, mids and highlights lean differently across the picture. A measurement only: no Kelvin or tint figure, nothing written to Resolve.
_Avoid_: White balance mode, tint mode
**Black and white**:
The Picture View that shows the Output picture as greys equal to Luma, with the same weights as the waveform (including its luma weights setting), so a grey on screen lines up with its trace. Not in the Window: the Channel Viewer's Y chip does its job (code and tests kept).
_Avoid_: Greyscale, desaturated view, monochrome

**Colour Waveform**:
A waveform whose trace is tinted by the colour of the pixels plotted at each point, so a green scene gives a green trace. Out of the Window since #145 (the Waveform's Colorise chip does its job); its code, tests and saved settings are kept.
Its spots are at the Waveform's positions; each one's tint is the average colour of the pixels counted there, brought to the neutral trace's strength so grey draws as the luma trace does.
_Avoid_: Colourised waveform, RGB waveform, parade (that shows channels side by side)

**Colorise**:
A chip on the Waveform's title bar (default off, remembered per Panel, never a tag) that works on whichever of Y, R, G and B are showing: Y takes the average colour of the pixels counted at each spot (the Colour Waveform's rule), R, G and B their channel colours; off, every trace is neutral. A drawing choice: counts and edge rows are the same either way. Resolve's own switch is spelt Colorize.
_Avoid_: Colourise (as a tag or setting that changes the measurement)

**Scale units**:
What the luma and Colour Waveforms' scale is written in: 10-bit codes (default), percent of the Levels' range (black 0 %, white 100 %), or nits (only for a PQ or HLG Output Colour Space; HLG means a 1000 nit display). A tag names the unit when it is not 10-bit codes. It renames positions only: the counts, the edge rows and where a trace lands never change.
_Avoid_: Scale mode, IRE (a unit of analogue video)

**Reference level lines**:
Two dashed lines across the luma and Colour Waveforms' plot, Low and High, that mark a floor and a peak (a delivery's minimum black and maximum light). Two sliders in the Panel's settings, in the Panel's scale unit, off by default (Low at the bottom of its range, High at the top), Low never above High, drawn with the graticule brightness. One pair per Panel, kept as a signal level and shown in the Panel's scale unit, so a 1000 nit line stays on 1000 nits whichever unit reads it. Drawing only: they never change a count. Resolve's own waveform calls them Show Reference Levels.
_Avoid_: Limits, peak lines (a peak is one of the two), safe levels

**False Colour**:
A Picture View that paints each pixel by the band its value falls in, leaving the rest of the picture in grey.
_Avoid_: Heatmap (for exposure), exposure overlay

**False Colour - Arri**:
False Colour with the Rec.709 percentage bands third parties publish as ARRI's (green near middle grey, pink near one stop over), measured on the Output picture. Modelled on ARRI's scheme; not ARRI's own specification.
_Avoid_: ARRI spec, LogC false colour

**Band**:
One colour of False Colour - Arri: a range of Output Luma in percent of the full-range signal. A band includes its lower edge and excludes its upper edge; the lowest is open below and the highest open above (ADR 0016).
_Avoid_: Zone (ARRI's and EL Zone's word for their own schemes)

**False Colour - Stops**:
False Colour by stops above and below middle grey, in scene light decoded from the Timeline Colour Space. When that space is not known or cannot be decoded it measures the Output picture through its display curve instead, labelled approximated (and assumed). Its legend is a horizontal bar of swatches under the picture, with the stop numbers under them and captions over them.
_Avoid_: EL Zone (a trademark ScopeCreep does not use), zone system

**Full zones**:
False Colour - Stops's default mode: 17 zones, each in its own colour: black beyond 6 1/2 stops under middle grey, then 15 zones centred on the marks -6 to +6 (whole stops, with -1/2, 18 % and +1/2 beside middle grey), and white beyond 6 1/2 stops over. A zone covers the stops up to the midpoint with its neighbour.

**Grey and +1 stop**:
False Colour - Stops's chart mode: a black and white picture where pixels within a sixth of a stop of middle grey are green and within a sixth of a stop of one stop over are pink. The ColorChecker routine (neutral 5 green, neutral 6.5 pink).

**Timeline Colour Space frame**:
The Feed's frame as Resolve sends it, before Output Conversion. False Colour - Stops measures this one; every other display sees the Output picture.

**Loupe**:
A movable square on a Picture View that shows the picture under it magnified, so single pixels (and noise) can be seen. Its zoom is of source pixels, in device pixels of the screen: at 200 % each picture pixel is 2 × 2 device pixels, whatever the Panel's size. It is one shared piece any Picture View can use; it is built from the Panel's colour rule, so it shows what the Panel shows. It is on the Channel Viewer (and on the Channel view, which is out of the Window) as a toolbar chip (off by default): the Channel Viewer's Loupe magnifies whatever its chips show (colour or one channel), is dragged anywhere in the Panel, zooms 100 to 800 % with the scroll wheel, takes its size (small, medium, large) from the popover, and is remembered per Panel. While it is on, "Loupe N %" is a tag; while it is off the Channel Viewer takes no pointer events and the wheel zooms the picture (Zoom).

**Channel view**:
The Panel showing one channel of the Output picture (blue by default, or red, green or Luma) as grey, with the Loupe on top, for inspecting noise. Out of the Window since #162 (the Channel Viewer's Y R G B chips and Loupe do its job, ADR 0034); its code, tests and saved settings are kept.
_Avoid_: PiP, magnifier, zoom window

**ColorChecker frame**:
A test picture of a ColorChecker Classic chart (six patches across, four down), built in code in a named Timeline Colour Space and fed through the synthetic Feed writer. Every Patch carries the values it should read, so every display can be checked against it. Never stored as an image file.
_Avoid_: Test image, chart file, colour-nuke EXR

**ColorChecker edition**:
Which of X-Rite's two published reference datasets a ColorChecker Classic chart is compared with: Classic (charts made after November 2014) or Legacy (made before). The edition is the user's choice; the production date is printed on the back of the chart.
_Avoid_: Version, chart type

**Chart mode**:
The mode (the Chart chip) for balancing to a ColorChecker, one switch per page shared by the Vectorscope, the Waveform and the Channel Viewer of that page: the chip on any of them turns it on or off in all of that page's, and never in another page's (#334; each page also keeps its own chart in memory, never saved). On the Vectorscope it plots only the colours inside the chart's sample windows, replaces the bar targets with 24 target boxes at the reference positions in the project's Colour Setup. The boxes are fixed (they depend only on the chart edition and the Colour Setup, never on the picture); the dots move with exposure and colour, so the colourist adjusts until they land in the boxes. Lightness and colour are read separately and shown on the chart in the Channel Viewer: a split swatch of the reference over the measured colour in each sample window and, in the margin of the patch's cell just under it, every patch's colour delta E 2000 ("1.3 ΔE"; its luminance scaled to the target's first, and in an ACES 2.0 project the chart's exposure undone in scene space first, so exposure never inflates it) and, for the six greys, the signed exposure error ("-0.4 stops", the unit always written, "st" only when the word cannot fit the label; flagged beyond 0.3 stop, the colour delta E smaller beneath it). One overall line on the chart gives the median stops of the greys, the median colour delta E of the colours and the median grey cast, each with its unit ("Exposure -0.4 stops  ·  Colour 1.2 ΔE  ·  Grey cast 0.5 ΔE"). On the Waveform it plots only the six grey patches (19 to 24), each against a fixed target box (the 0.3 stop tolerance band around its reference luma; red when that grey is out of tolerance) and says in plain words how far the median grey exposure is off ("Exposure about 0.6 stops under") beyond 0.3 stop, so the colourist re-exposes until the traces of the white and black patches sit in their boxes. The chart is drawn on a Channel Viewer, which says how while none is drawn. The chart is glued to the picture: it follows zoom, pan and Link, its four corner handles are one comfortable size on screen at any zoom (12 px, grabbed from 16 px), a diagonal drag draws it zoomed or not, and four handle drags fit a chart held at a tilt with perspective. The labels are laid out in screen pixels, so zoomed in on a small chart (patches from about 110 px) every grey shows both numbers and each colour its one; the overall line carries the numbers at Fit, shortened from the end in a narrow Panel. Measurement and display only: nothing is written to Resolve.
_Avoid_: Chart view, white balance readout

**Scene stops**:
A grey's exposure error as the change in scene exposure that the Output Conversion turns into the measured luminance: what a camera's exposure or Resolve's Offset changes, and the default meaning of Chart mode's stops. Through a tone curve (ACES 2.0) it differs from the Display stops, which can be smaller or larger than it depending on the patch. The Vectorscope's "Stops" setting chooses between the two.
_Avoid_: EV, exposure value

**Display stops**:
A grey's exposure error as the stops of light on the screen after the Output Conversion's tone curve: `log2(measured luminance / reference luminance)`. Equal to the Scene stops for an Output with no tone curve.

**Median readout**:
The overall number Chart mode shows for exposure, colour or cast: the median over the patches that read, so one glared or damaged patch cannot move it.

**Target box**:
The square drawn on the Vectorscope in Chart mode at where a perfect Patch lands (at true reflectance in the project's Colour Setup, and fixed: it does not move when the picture does), sized to a tolerance of about 2 delta E 2000 and never tighter than the two ColorChecker editions differ for that patch. A patch's cluster in its box is a patch in tolerance.
_Avoid_: Target square, bar target (those are the 75 % and 100 % bars)

**Target bar**:
The short line drawn on the Waveform in Chart mode at the fixed reference luma of one of the six grey Patches (19 to 24), over the columns where that patch sits in the picture, in the Waveform's own scale. Like the Target box it never moves with the picture; a grey's trace on its bar is a grey at its reference exposure.
_Avoid_: Target line, graticule

**Sample window**:
The middle part of a Patch (50 % of its width and height by default) that Chart mode averages and plots.
_Avoid_: Sample box, ROI

**Patch**:
One of the 24 coloured squares of a ColorChecker frame, numbered 1 to 24 left to right and top to bottom. The six greys are 19 to 24; neutral 5 (22) is 19.06 % Y, not 18 %.
_Avoid_: Swatch, chip, tile

**Gamut/legal warning** (shown as Gamut Warning):
A Picture View showing the Output picture's Luma in black and white, with problem pixels coloured: red from the upper threshold up to legal white (solid above it), blue from the lower threshold down to legal black (solid below it). Every channel is checked as well as Luma, so a colour outside the Output Colour Space's gamut is caught. Percentages are of the Levels' range.
_Avoid_: Zebras, clipping indicator, safe colour

**EBU R103 tolerance**:
An option on the gamut/legal warning that widens the limits from 0 % and 100 % to -5 % and 105 %, the excursion the EBU's R103 recommendation allows.
_Avoid_: Broadcast safe

**CIE plot** (shown as Chromaticity):
A Panel placing each pixel's chromaticity on the CIE 1931 xy diagram, with the spectral locus and the gamut triangles of the Output and Timeline Colour Spaces.
_Avoid_: Gamut scope, horseshoe, chromaticity scope

**Gamut triangle**:
The triangle of a colour space's red, green and blue primaries on the CIE plot. A pixel outside the Output Colour Space's triangle is outside what the deliverable can show.
_Avoid_: Gamut box, colour space outline

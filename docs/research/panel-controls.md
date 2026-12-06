# Panel controls: what colourists change, what they set once, what is noise

Research for spec #113 (style system and Panel toolbar), with #94 and #83 as context. It covers the displays ScopeCreep ships today, with no new displays.

**Placement key**
- **Toolbar**: a chip or toggle on the Panel's title bar, for things changed mid-session.
- **Popover**: the settings popover (from the gear button or a right-click), for things set once per room, job or taste.
- **Drop**: don't offer it.

**How sure the placements are.** No source says outright "colourists change X mid-session". The placements below are inferred from two kinds of evidence:
1. Where the vendors put each control. Tektronix states its three levels of control explicitly. Resolve keeps every per-scope option in one popover. Leader puts each option behind its own soft key.
2. What the option is for. A diagnostic you use per shot is different from a preference you set for the room.

Each row says which of the two it rests on.

**Tektronix's three levels, an existing toolbar/popover/settings split.** The WFM5200 manual (p. 13) splits controls into three levels:
- **Frequently changed settings** sit on the front-panel buttons and knobs.
- **Tile-specific settings** are in a pop-up menu, held down for about a second, "for less frequently changed parameters such as the waveform display mode".
- **Instrument-wide settings** are in the CONFIG menu, "changed only occasionally, such as changing waveform colour".

ScopeCreep's toolbar, popover and (future) app-wide settings map onto these one to one. Think of it as a car: the steering wheel and indicators (toolbar), the seat and mirror adjustments (popover), and the settings you set once at the dealer (global).

## Sources

| Id | Source |
|---|---|
| R20 | Blackmagic, *DaVinci Resolve 20 Reference Manual*, ch. 127 "Viewers, Monitoring, and Video Scopes", pp. 2985–2986 (Viewer options) and pp. 3007–3022 (Video Scopes). https://documents.blackmagicdesign.com/UserManuals/DaVinci_Resolve_20_Reference_Manual.pdf |
| R21 | Blackmagic, *DaVinci Resolve 21 New Features Guide*, p. 94 "Customizable HDR and Nit Scopes Ranges". https://documents.blackmagicdesign.com/SupportNotes/DaVinci_Resolve_21_New_Features_Guide.pdf (the 20.1 and 20.2 guides have no scope changes) |
| TEK | Tektronix, *WFM5200 Waveform Monitor User Manual* (077-0531-03): "Three Levels of Control" p. 13; Waveform display p. 37; Vector display pp. 38–40. https://www.avbroadcast.fr/media/productfile/t/e/tektronix-wfm5200-manuel.pdf |
| LV | Leader, *LV5600/LV7600 Waveform Monitor Instruction Manual*: §10.3.5–10.3.11 (waveform intensity, colour, scale intensity, scale unit, 75 % scale, scale display), §10.4 (gain, filter), §11.2–11.11 (vector), §13.2.1 (picture mono/colour), §13.8.1 (picture FIT/REAL/X2). https://www.leader.co.jp/uploads/2021/06/lv5600_lv7600_e_11_57.pdf |
| SB-W / SB-V | Hedge, *ScopeBox* docs, Waveform and Vectorscope palettes. https://docs.hedge.video/scopebox/palette-types/waveform and …/vectorscope |
| SHD-W / SHD-V / SHD-FC | SmallHD User Guide: Waveform https://guide.smallhd.com/a/808524-waveform, Vectorscope https://guide.smallhd.com/a/814239-vectorscope, Exposure Assist (False Color) https://guide.smallhd.com/a/808517-exposure-assist-false-color |
| ARRI | ARRI, *LogC False Color: Exposure Zones and Key*, specification, 2025-02-04, §2.2 and Table 1. https://www.arri.com/resource/blob/390448/2d469ae1e98110562fe347cea50a284b/arri-logc-false-color-specification-data.pdf |
| MN | MonoNodes, Utility DCTL product page. https://mononodes.com/utility-dctl/ |
| POM | Pomfort, "How to use Livegrade's False Color mode". https://pomfort.com/article/how-to-use-livegrades-false-color-mode/ |
| OMNI | Toolfarm product page for Nobe OmniScope (vendor text: 13 preset false colour schemes, editable ranges). https://toolfarm.com/buy/timeinpixels_nobe_omniscope |
| MON | Hardware monitor manuals, seen as search snippets only, not read in full (weak): the JVC DT-G17E and ProHD manuals cycle an "R/G/B/Mono" function key; Sony describes "Blue Only" as showing the blue signal as monochrome; the FSI AM250 manual describes a positionable, resizable "Pixel Zoom" rectangle (manualshive.com). RED's Tools page says its false colour shows "most of the tonal range … in monochrome" (docs.red.com). |
| FORUM | Supporting evidence only. Blackmagic Forum "Vectorscope Brightness" (brightness is relative to the whole image, so small areas read faint) https://forum.blackmagicdesign.com/viewtopic.php?f=21&t=189551 ; Blackmagic Forum "Waveform Monitor Scales" (graders split between 10 % and 12.5 % divisions) https://forum.blackmagicdesign.com/viewtopic.php?f=33&t=162413 ; Lift Gamma Gain "Ability to view color gamut violation in vectorscope" (the vectorscope is the wrong tool for gamut; use the parade) https://www.liftgammagain.com/forum/index.php?threads/ability-to-view-color-gamut-violation-in-vectoscrope.9647/ ; Mixing Light "HDR Essentials: Reading the Scopes in DaVinci Resolve" (nit scale) https://mixinglight.com/color-grading-tutorials/hdr-essentials-reading-the-scopes-in-davinci-resolve/ |
| REPO | ScopeCreep `GLOSSARY.md`, issues #113, #94, #83, `app/src/*.rs` settings (current defaults). |

I couldn't get these: Omniscope's own docs (timeinpixels.com returned 404), a full Telestream PRISM manual (behind Telestream's resources page), and Phabrix manuals. PRISM shows up only through Telestream marketing text: Luma Qualified CIE, a Stop display in nits or stops, and HDR false colour above 203 nits.

---

> The displays were renamed after this note was written: Clean picture is Channel Viewer, Luma waveform is Waveform, ARRI False Colour is False Colour - Arri, Stops False Colour is False Colour - Stops, Skin tone is Skin Tone and Saturation heatmap is Saturation. The Displays table in GLOSSARY.md has the current names.
>
> **Kept current (2026-11-29).** New UI is checked against this note (ADR 0027), so its tables describe the UI as built. A row or section that changed after the research says so in **Since:** with the ADR or issue that changed it; the sources and reasoning stay as they were.

## 1. Channel Viewer (was Clean picture)

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Y R G B channel chips**, one or none (Y is the picture as Luma grey, R, G or B one channel as grey) | **Toolbar** | None lit (colour) | Judging contrast without colour, or one channel for noise, is a per-shot check. Leader puts MONO/COLOR on the picture display's own menu, beside brightness and contrast, and Resolve's main Viewer offers "Show Viewer Channels: RGB, R, G, B". **Since:** the B/W toggle (#118) became the Y chip, and the Channel view's single channels moved here (ADR 0034, #160); a saved B/W "on" reads as Y. The Black and white Panel left the Window (#118). | LV §13.2.1; R20 p. 2986; REPO #113, ADR 0034 |
| Loupe | **Toolbar** chip | Off | **Since:** moved here from the Channel view (ADR 0034, #161). Zoom 100 to 800 % in 100 % steps with the wheel over the Loupe, starting at 200 %, remembered as display state (ADR 0015); size small / medium / large in the **popover** (default medium). | MON (FSI); REPO `app/src/loupe.rs` |
| Picture zoom (Fit up to 800 %) | **Toolbar** zoom chip (first; a click goes to Fit), and the scroll wheel over the picture; a **Link** chip beside it (on by default; **per page since #334**: switching it on one page leaves the others as they were) zooms every picture Panel of the page together (since #224, ADR 0042, Fit, the zoom readout and Link are a view block at the right of every Panel's title bar, after a divider from the Panel's own chips; ADR 0040's menu bar strip is gone) | Fit | Leader offers FIT/REAL/X2 on the picture display and Resolve's Viewer zooms with the wheel, so a colourist expects it on every picture Panel. Reversed from "Drop for now" by spec #163: zoom is of source pixels, and it is display state, never saved (ADR 0035). | LV §13.8.1; REPO #163, ADR 0035 |
| Safe-area / aspect markers | Drop | – | Every hardware scope offers them (Leader §13.4, TEK p. 83), but they are framing tools, not grading tools, and Resolve's Viewer draws them. A colourist won't miss them on a second monitor. | LV; TEK |
| Brightness / contrast of the picture | Drop | – | Leader has them (§13.2.3–4), but on a grading monitor they would mislead. ADR 0013 says a display can't be set up to mislead. | LV; REPO ADR 0013 |

## 2. Waveform (was Luma waveform)

What real scopes offer:
- **Resolve's Waveform:** Y / CbCr / RGB modes; in RGB, R, G and B buttons "individually toggled on and off to see any combination of graphs"; Colorize; Extents; a Waveform (trace) brightness slider; a Graticule brightness slider; Show Reference Levels with Low and High sliders (R20 pp. 3019–3020).
- **Resolve, global:** Low Pass Filter; Quality (Auto/High/Medium/Low); Waveform Scale Style (10-bit default, 12-bit, Percentage, mV, HDR ST.2084/HLG); Video Level Scopes (R20 pp. 3009–3012). Resolve 21 adds a Scale Display Range to zoom the HDR scale (R21 p. 94).
- **Leader:** waveform intensity −128…127 (default 0); waveform colour; scale intensity −8…7 (default 4); scale colour; scale unit (V, %, CV DEC 64–940, CV HEX); scale on/off; variable gain and ×1/×5/×10; filter FLAT/LOWPASS (LV §10.3–10.4).
- **ScopeBox:** Weighted / Mono / Colorize; Zoom Blacks; Luma/Chroma; instantaneous and peak envelopes; Scale IRE / 8-bit / 10-bit / mV / ST2084 (SB-W).

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Y R G B channel chips** (any combination, at least one on) | **Toolbar** | Y only | This is Resolve's own model: in RGB mode each of R, G and B toggles on and off independently. Checking channel balance and per-channel clipping is a per-shot task. It also covers the parade's main use without a side-by-side layout. | R20 p. 3020; REPO #113 |
| Colour trace (Colorise) | **Toolbar** chip | Off (neutral traces) | Resolve's Colorize on Y "draws areas with colour taken from the image". The research first dropped it here because the Colour Waveform Panel carried it. **Since:** the two were merged as this row foresaw: a Colorise chip on this Panel tints Y with the image's colour and R, G, B with their channel colours, never tagged, and the Colour Waveform left the Window (ADR 0032, #143, #144; `colorise-on-the-waveform.md`). | R20 p. 3020; REPO ADR 0032 |
| Trace brightness | **Popover** slider (#83) | Today's "Normal" | Set to suit the room and the screen. Resolve keeps it in the per-scope options popover, Leader behind a menu with a reset-to-default, and Tektronix keeps display intensity under the Display button, not on the main controls. | R20 p. 3020; LV §10.3.5; TEK p. 13 |
| Graticule (scale) brightness | **Popover** slider | 100 % (the normal look), 20 to 300 % | Every vendor has it as its own control. Resolve says it makes the scale "more or less visible (or distracting) relative to the graph". It is set for the room, not per shot. **Since:** built on every trace display, the same name, range and default (#127; `app/src/scope_shader.rs`, GLOSSARY "Graticule brightness"). | R20 p. 3020; LV §10.3.7; REPO #127 |
| Scale units | **Popover** choice: **10-bit codes / %**, plus **nits** when the Output is PQ or HLG | 10-bit (what Resolve and ScopeCreep show today) | Resolve made 10-bit the default and moved the unit to a simple submenu. Graders do differ (Leader offers CV, % and V; forum posters disagree on 10 % or 12.5 % divisions), so it is a once-per-person choice. Nits is the HDR standard. Drop 12-bit, mV, hex and IRE: these are composite or broadcast legacy units, and IRE is just % under another name. The unit changes what the numbers mean, so it shows as a tag. | R20 p. 3009; LV §10.3.9; SB-W; FORUM (scales, Mixing Light) |
| Soft spread | **Popover** slider (#83) | 1 px | Drawing only. It is ScopeCreep's answer to the readability that the low-pass filter buys elsewhere. | REPO #83 |
| Low-pass filter | **Drop** | – | Resolve warns that it "can make the highlight and shadow excursions … seem a bit shy of where they actually are". That is a misleading reading, which ADR 0013 rules out. Soft spread already gives the smoother look without moving the peaks. | R20 p. 3012; LV §10.4.3; TEK p. 37 |
| Extents (outline of the true max and min) | **Popover** toggle, maybe later | Off | Offered by Resolve and ScopeBox. ScopeCreep's edge rows already show out-of-range pixels, so extents add little unless low-pass is ever added. | R20 p. 3012; SB-W |
| Reference levels (adjustable low and high lines) | **Popover** Low and High sliders, in the scale unit | Off (each slider's end is off) | Resolve offers them for HDR peak limits ("working within a specific peak luminance threshold"). They are set once per delivery spec. **Since:** built as dashed lines, Low never above High, no count changed (#128; `app/src/reference_levels.rs`). | R20 p. 3019; REPO #128 |
| Luma weights (primaries / match Resolve) | **Popover** (as today) | From primaries | Set once. It changes the measurement, so it shows as a tag. | REPO ADR 0004 |
| Gain / zoom blacks / variable gain | Drop for now | – | Leader ×5/×10 and ScopeBox Zoom Blacks are real, but are used for engineering QC and noise-floor checks. A colourist can resize the Panel instead. A candidate for later, not v1. | LV §10.4.1; SB-W |
| Quality / trace colour choice (white, green, …) / CbCr mode / video-level scaling | Drop | – | Quality exists because of Resolve's GPU budget, and ScopeCreep has one fixed quality (ADR 0003). Trace colour is an instrument-wide preference (Tektronix CONFIG) that a tool with one style system doesn't need. CbCr is an engineering mode. Levels come from the Colour Setup, not a scope toggle. | R20 pp. 3010–3011; TEK p. 13 |

## 3. Colour Waveform

**Since:** out of the Window; the Waveform's Colorise chip does its job (ADR 0032, #145; `IN_WINDOW` in `app/src/display.rs`). Its module, tests and settings are kept, so this table holds if it ever returns.

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| Trace brightness | **Popover** slider | Today's Normal | Same as the luma waveform. | R20 p. 3020 |
| Soft spread | **Popover** slider | 1 px | Same as the luma waveform. | REPO #83 |
| Graticule brightness | **Popover** (shared value, see conventions) | as luma | Same as the luma waveform. | R20 |
| Scale units | Follows the luma waveform's choice | 10-bit | The two waveforms side by side must read on the same scale. | inference |
| Toolbar | **None** | – | The Panel *is* the colour trace. An empty toolbar is fine and keeps the title bar quiet. | REPO #113 story 20 |

## 4. Vectorscope (one Panel, 100 % and 200 % plots)

What real scopes offer:
- **Resolve:** ALL / Low / Mid / High tonal range, with adjustable Low (0.30) and High (0.70) boundaries; Colorize ("with colorize turned off, graphs only appear white"); Extents and Combine; a Vectorscope (trace) brightness slider; a Graticule slider; Show 2X Zoom; Show Skin Tone Indicator; Show Graticule. Globally, a Vectorscope Scale Style (Off / Standard / Simplified / Hue Vectors), targets at 75 %, 100 % or both, and hue labels on or off (R20 pp. 3010, 3020–3021).
- **Leader:** vector intensity −128…127; vector colour; scale intensity and colour; scale BT.601/709/DCI/2020/Auto; gain ×1/×5/IQ-MAG plus variable; a 75 %/100 % bar scale; a measuring marker giving d % and degrees; I/Q axis (LV §11).
- **Tektronix:** gain 1X/2X/5X/10X/variable; 75 %/100 % targets in the tile's pop-up; I/Q axis or compass rose in CONFIG; Luma Qualified Vector with luma high and low (TEK pp. 38–40).
- **ScopeBox:** Weighted / Mono / Colorize; envelopes; Flesh Line; Standard or Hue Vectors graticule; targets (SB-V).
- **SmallHD:** Show Skintone (SHD-V).

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Colour / mono trace** | **Toolbar** toggle | Colour (today's tinted trace) | Resolve calls Colorize a way to see "which part of the scope graph corresponds to which part of the image". That is a per-shot diagnostic: which spike is the wall, which is the jacket. Mono (white) is the classic phosphor look and is easier to read for density and for neutrals around the centre. Unlike the waveforms, there is no second vectorscope Panel to carry the other look, so the toggle has to live here. | R20 p. 3020; SB-V |
| **Plots shown: 100 % · 200 % · both** | **Toolbar** segmented chip | Both | Every vendor treats zoom as a front-panel-level control (Tektronix GAIN and MAG buttons, Leader GAIN MAG, Resolve Show 2X Zoom). The 2× plot matters for low-saturation and neutral work, the 1× plot for the whole picture. On a small Panel, one plot at double the size beats two cramped ones. The choice is shown as a tag ("200 %"). | TEK p. 39; LV §11.6.2; R20 p. 3021 |
| Tonal range: All / Shadows / Mids / Highlights (luma-qualified) | **Toolbar** chips, one at a time | All | This is the one option colourists would miss. Resolve (Low/Mid/High plus Combine) and Tektronix (LQV) both offer it, and it is the usual way to check whether a cast is in the shadows or the highlights. It changes what is measured, so it shows as a tag. **Since:** built with fixed boundaries at Luma 0.30 and 0.70 (#124). | R20 p. 3020; TEK p. 40; REPO #124 |
| **Chart mode** (plot only the ColorChecker's 24 windows, with 24 fixed target boxes; each patch's number and reference-over-measured block are drawn inside its window on the Channel Viewer: colour delta E with lightness removed, and for the six greys also exposure in stops; every number carries its unit, "1.3 ΔE" and "-0.4 stops", since a bare number would not say which it is, and "st" is used only when the word cannot fit the label) | **Toolbar** toggle chip, beside Mono; the same chip on the Waveform (after Col) and on the Channel Viewer (after the Loupe), one shared switch **per page** (#334: the Chart page has it on, the others do not; each page keeps its own chart) | Off | A different job from watching the picture: balancing to a chart, the way Resolve's own chart tool does, so it is a mode you step into and out of while grading, like Mono. It drops the bar targets while on (they are for bars, not a chart). The boxes never move while grading, and the numbers live on the chart, not under the plots, so the Vectorscope stays a plot; the Channel Viewer says "Drag across the chart, corner to corner, to place it" until a chart is drawn. **Since:** built (#329, spec #322, ADR 0065), and changed after the user tried it (fixed targets, numbers on the chart, lightness and colour read separately: stops for the greys, colour-only delta E for all). **Since #331:** the chip is one switch shared by the Vectorscope, the Waveform and the Channel Viewer (a choice on any of them is made on all, so whichever Panel the colourist is looking at while exposing carries it). On the Waveform it plots only the six greys (patches 19 to 24) against six fixed target boxes (the 0.3 stop tolerance band around each reference luma, in the accent colour and red when that grey is out, with middle grey labelled with its target level), and shows one plain line, "Exposure about 0.6 stops under", while the median of the six greys is beyond 0.3 stop; no extra control, and it never moves a target. **Since #333:** it works on a small, hand-held, tilted chart zoomed in (patches about 115 px): no new control, the existing zoom, pan and Link carry the chart, the corner handles are 12 px with a 16 px grab radius at any zoom, and the labels fit by size (both numbers on a grey from patches about 110 px across, the overall line at Fit, shortened from the end in a narrow Panel). The Waveform's one label, on the middle grey box (#334, the white and black points carry none), sits beside its box, clear of the trace, and wears the box's colour (the accent is on measurement data only here, ADR 0065). **Since #334:** the switch is per page, not for the Window: the three chips of a page move together and another page's do not, with no new control, because the Chart page wants Chart mode on and the grading pages do not. **Since #335:** the colour numbers no longer move with exposure in an ACES 2.0 project either (the chart's scene exposure, read from the greys, is undone before the colour is compared): no new control. | REPO #329, ADR 0065 |
| Chart (Classic or Legacy), Stops (Scene or Display) and sample window size | **Popover**, offered only while Chart mode is on | Calibrite ColorChecker Classic; Scene stops; middle 50 % | Set once per chart in the colourist's hand; named as Resolve's Color Match list names them. Stops is set once per job: Scene is the exposure you would dial in Resolve's Offset (works through any tone curve), Display is the light on the screen; one shared choice for every Panel that shows stops (#331, [chart-exposure-colour-and-medians](chart-exposure-colour-and-medians.md)). The window size is a slider because the user asked for it despite wanting few controls. Neither is shown when Chart mode is off. | REPO #329, ADR 0065 |
| Skin-tone line | **Popover** toggle | On | Set once. Resolve, ScopeBox, SmallHD and Leader/Tektronix (as the I/Q axis) all put it in settings or CONFIG, not on the front panel. | R20 p. 3021; SB-V; SHD-V; TEK p. 40 |
| Colour targets 75 % / 100 % | **Popover** choice | 75 % and 100 % | Set once per job or bars standard. Resolve's default graticule shows 75 % targets. Tektronix keeps it in the tile's pop-up. Resolve offers "both" and ScopeCreep now defaults to it (#175): the colourist sees both standards without choosing, and 75 % only or 100 % only stays in the popover. | R20 p. 3015; TEK p. 39; LV §11.11.2 |
| Graticule style (standard / hue vectors) | **Popover** choice | Standard | Resolve and ScopeBox offer the Van Hurkman hue-vector graticule. It is a matter of taste and set once. **Since:** built as Standard or Hue vectors, a neutral spoke to each colour target on both plots (#130); there is no Off. | R20 p. 3010; SB-V; REPO #130 |
| Trace brightness | **Popover** slider | Today's Normal | Same reasoning as the waveform. The Blackmagic forum shows users hunting for it when small areas read faint. | R20 p. 3021; FORUM |
| Graticule brightness | **Popover** slider | 100 % | Same as the waveform. **Since:** built (#127). | R20 p. 3021; LV §11.3.1; REPO #127 |
| Soft spread | **Popover** slider | 1 px | #83. | REPO |
| Hue labels on targets | Drop or popover | Off | Resolve offers it. ScopeCreep's hue-wheel ring already says which hue is where. | R20 p. 3010 |
| Extents / peak envelopes | Drop for now | – | They show a frame's maximum chroma. ScopeCreep's ring-clip mark already flags colours off the chart. | R20; SB-V |
| Variable gain, IQ-MAG, measuring marker, scale standard (601/2020/DCI) | Drop | – | Engineering QC. Which standard applies comes from the Measured Space automatically (Leader's own default is AUTO). | LV §11.3.5, §11.6.2, §11.9 |

### 4b. Vectorscope - White Balance (#335, ADR 0066)

A separate Panel, not a mode of the Vectorscope, because it answers a different question (how far off neutral is this patch) and is wanted beside the Vectorscope, not instead of it. It brings back the part of the removed White Balance readout (#315) the user kept asking for, the plain cloud of the picker's pixels, and nothing else: no bars, no cast numbers, no "Neutral" (since #345 the label gives only the scale: the circle, the edge and the box).

| Control | Where | Default | Reasoning | Source |
|---|---|---|---|---|
| **Chart** (plot the chart's six greys, patches 19 to 24, one cloud each, against fixed targets and tolerance boxes, instead of the picker's box; the picker is then off for this Panel) | **Toolbar** toggle chip | Off (the picker) | A mode stepped into while balancing to a chart, as Mono and Chart are on the Vectorscope. Its own switch, not Chart mode's shared one, so one Panel can plot the picker while another plots the patches. | REPO #335, ADR 0066 |
| Channel Viewer (which one the Panel reads: the picker's box is on it, or it carries the chart) | **Popover** choice, offering only the Channel Viewers on the page | First Channel Viewer on the page | Set once per layout. Falls back to the first when the named viewer is not on the page. No toolbar chip: it is not changed mid-grade. | REPO #335, ADR 0066 |
| Tolerance (the circle: a delta E 2000 slider, 0.2 to 5) | **Popover** slider, "Circle = 1.0 ΔE" in the Panel's label | 1.0 ΔE | **Since #345.** The aim is to get the cloud inside the circle: accent while its average is inside, red when outside, as the chart boxes. Always drawn on the picker's plot (not with Chart on, where the greys have their boxes). A setting of this Panel until #339 folds it into the shared tolerance. | REPO #345 |
| Range (a zoom: the plot's edge is N times the tolerance, N from 1.25 to 20; a **Full plane** switch beside it for the Vectorscope's 0.66) | **Popover** slider, number box "2.00 ×", and "Edge = 2.0 ΔE · Cb/Cr ±0.0060" in the label | N = 2 (the circle half way out) | **Since #345** (was Close 0.025 / Wide 0.1 / Full): three presets cannot fit every footage, and 0.025 is not a unit a colourist thinks in. The edge is given in delta E 2000 for the picker box's own lightness (approximate away from it). Map analogy: Full the country, a middle zoom a street map, a close one your own garden. Changing the tolerance rescales the plot so the circle stays about the same size. A pixel past the range is drawn on the plot's edge. Measured in `docs/research/white-balance-vectorscope.md` section 6. | REPO #321, #335, #345 |
| Picker size (the box's side in source pixels, a slider, 8 to 128) | **Popover** slider, only while the picker is what the Panel plots, with "Box 32 px, 1.7 % of the width" in the label | 32 px | **Since #345** (was small / medium / large, 16, 32, 64). Set once for the card or wall. | REPO #335, #345 |

Not offered, on purpose: any number, bar or average; the chart edition, sample window and Stops (they are the Vectorscope's popover choices, shared, ADR 0065); a chip on the Channel Viewer (the box is there while a Panel plots it); a Kelvin or Temp and Tint readout (#313).

## 5. Channel view with Loupe

**Since:** out of the Window; the Channel Viewer's Y R G B chips and Loupe chip do its job (ADR 0034, #162; `IN_WINDOW` in `app/src/display.rs`). The Loupe's zoom now runs 100 to 800 % (#55, `app/src/loupe.rs`), and the picture's own zoom is separate (ADR 0035). The module and its settings are kept, so this table holds if it ever returns.

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Y R G B channel chips**, one at a time | **Toolbar** | B (today's default; blue is the noisiest channel) | Resolve: "Show Viewer Channels … RGB, R, G, or B … useful when evaluating a single channel for noise or other artifacts". Monitors put R/G/B/Mono and Blue Only on a function key, so it is a one-press, mid-session action. | R20 p. 2986; MON; REPO #113 |
| Loupe zoom (100 to 800 % in 100 % steps; **since** #55) | **On the Loupe itself** (scroll wheel or a small badge); the picture's own zoom is the zoom chip (ADR 0035), a separate control | 200 % | Zoom is direct manipulation of the Loupe. FSI's Pixel Zoom is a positionable, resizable rectangle on a function key, and Leader's picture X2 is its own soft key. It is remembered as display state (ADR 0015). | MON (FSI); LV §13.8.1 |
| Loupe size (small / medium / large) | **Popover** | Medium | Set once for the Panel size. | REPO channel_view.rs |
| Loupe on/off | **Toolbar** toggle, optional | On | Lets the colourist see the whole channel unobstructed. Cheap to add. | inference |

## 6. Black and white

**Since:** retired from the Window, as this table proposed: the B/W toggle did its job (#118), and that toggle is now the Channel Viewer's Y chip (ADR 0034). Its module is kept (`IN_WINDOW` in `app/src/display.rs`).

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| Luma weights | Follows the luma waveform (no own control) | – | The glossary says its greys equal the waveform's Luma. | REPO GLOSSARY |
| Whole Panel | **Candidate to retire** | – | Hardware treats B/W as a MONO/COLOR toggle on the picture display, not as a separate display (Leader §13.2.1). With the B/W toggle on the clean picture (#113), this Panel duplicates it. | LV §13.2.1; REPO #113 open question |

## 7. ARRI-style False Colour

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Picture under the bands: B/W / colour** | **Toolbar** toggle | **B/W** | ARRI's spec defines the output outside every zone as the achromatic signal (A′, A′, A′), so grey is the canonical look. RED's false colour also shows most of the range in monochrome. Colour underneath is a ScopeCreep convenience: useful for locating things, but not the reference look. | ARRI §2.2; MON (RED); REPO #113 |
| Legend | **Popover** toggle | On | Every implementation offers a key and treats it as set-once: SmallHD "Show IRE Guide" with a guide location, ScopeCreep today. | SHD-FC; REPO |
| Band scheme editing / presets | Drop | – | ARRI's colours are "hard-coded" and "purely categorical". Editable schemes (OmniScope, SmallHD MAP, Pomfort's generator) are a different product, and ADR 0010 already decides naming and licensing. | ARRI Table 1; OMNI; SHD-FC; REPO ADR 0010 |
| Overlay intensity / opacity | Drop | – | SmallHD has "Intensity". A half-strength band gets mistaken for another band, which misleads. | SHD-FC |

## 8. False Colour - Stops (was Stops False Colour)

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Mode: Full zones / Grey and +1 stop** | **Toolbar** segmented chip | Full zones | The chart mode is switched on when a ColorChecker shot comes up and off again: per shot, not per job. It changes what is shown, so it is tagged. | REPO GLOSSARY |
| Picture under: B/W / colour | **Toolbar** toggle, **only in Grey and +1 stop mode** | B/W | In Full zones every pixel gets a zone colour, so the toggle would do nothing and should be hidden or disabled. In chart mode, B/W is the defined look (glossary). | REPO GLOSSARY |
| Legend (horizontal scale, #93) | **Popover** toggle | On | Set once. | REPO #94/#93 |
| Zone count / custom stops / EI | Drop | – | Stops come from the decoded Timeline Colour Space (ADR 0019), so there is no EI to set. ARRI's EI-dependent zones are a camera concern. | ARRI §3.2; REPO ADR 0019 |

## 9. Skin Tone

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| **Picture under: colour / B/W** | **Toolbar** toggle | Colour (per #94's 2026-11-18 update, modelled on MonoNodes) | MonoNodes' own pack offers both looks (its feature list includes "Gray Out Non-Skin Areas" in the product description). Switching to B/W makes skin pop when the scene is busy, which is a per-shot need. | MN; REPO #94 |
| Tolerance (± degrees) | **Popover** slider (#83) | ±5° | Set once to taste. MonoNodes exposes no tolerance at all, which is a sign it isn't adjusted often. | MN; REPO #83 |
| Line angle | Drop | 123° (shared constant, ADR 0018) | An adjustable angle would turn it into a different tool for each user. | REPO ADR 0018 |

## 10. Saturation (was Saturation heatmap)

| Control | Place | Default | Why | Source |
|---|---|---|---|---|
| Scale (warm end, % of the vectorscope ring) | **Popover** slider (#83) | 75 % (**since** #100 and ADR 0023; the research had 100 %) | Set once per look or job. It changes the reading, so it is tagged. | REPO #83, ADR 0023 |
| Legend | **Popover** toggle | On | Set once. | REPO |
| Picture under: B/W / colour | **Drop** (always B/W) | B/W | #94 already defines the heatmap as "Luma in grey with saturation overlaid". A colour picture under a saturation map lets the picture's own saturation read as heat, which misleads. MonoNodes' saturation heatmap exposes no such option. This contradicts #113's proposal to put a B/W toggle on every overlay Panel, so the product owner should confirm. | REPO #94; MN |

## Gamut Warning, Neutrals and Chromaticity (brief; were hidden)

**Since:** these three were out of the Window when this note was written (#95). They are back since #222, offered by Add panel but not in the default layout (GLOSSARY, Displays).

- **Gamut Warning (was Gamut/legal warning):** blue and red thresholds as popover sliders (#83, #89), plus the EBU R103 tolerance. It has no toolbar controls.
- **Neutrals (was Highlight Neutrals):** tolerance as a popover slider (#88). **Since** #325 it has a **Cast** toolbar toggle (off by default: the green rule; on: near-neutral pixels tinted towards the colour they are off by, the Vectorscope's angle) and a **Cast amplification** popover slider (1 to 100 times, 30 by default). The mode is a toolbar chip because the colourist switches it per shot to read which way the darks and highlights lean; the amplification is set once per picture, and a small cast is only a few codes, so it is the one control that makes the tint readable. No range, hue or numeric options: the picture says the rest (spec #323). Neutrals and Gamut Warning also have the view block (zoom, Fit, Link; #324) like every picture Panel. A B/W-under toggle, as with Skin Tone, is the candidate if one is wanted (MonoNodes shows neutrals as green over the picture).
- **Chromaticity (was CIE plot):** the popover has trace brightness, graticule brightness and the Timeline triangle shown or hidden (`app/src/cie.rs`). Resolve also offers 1931 xy / 1976 u′v′ and 2× zoom (R20 p. 3022); ScopeCreep draws 1931 xy only. A toolbar chip for the triangle only if it is switched per shot. Prism adds luma-qualified CIE.

---

## Cross-cutting conventions

1. **Three tiers, as Tektronix defines them.** The toolbar holds what is changed per shot. The popover holds what is set per room, job or taste. App-wide CONFIG holds only what is truly global. Nothing goes on the toolbar just because it exists. (TEK p. 13)
2. **Every trace display has the same popover trio:** trace brightness, graticule brightness and soft spread, as sliders with the same names, ranges and defaults. Resolve gives every scope exactly a "[scope] slider" plus a "Graticule slider". **Since:** graticule brightness, the research's gap, is built on every trace display, one value per Panel (#127). (R20 pp. 3019–3022; LV)
3. **Colour or mono trace is a toolbar choice on every scope.** The vectorscope has a colour / mono toggle; the Waveform has a Colorise chip, default off. **Since:** the research kept Colorize off the luma waveform because the Colour Waveform Panel carried it; ADR 0032 merged them into the chip and took the Colour Waveform out of the Window. (R20 p. 3020; REPO ADR 0032)
4. **One "picture under" toggle with one meaning,** labelled "B/W" with the same icon everywhere. It appears only where it changes something: ARRI False Colour, Stops False Colour in Grey and +1 stop mode, and Skin Tone. It is absent on the heatmap, where the picture is always grey, and in Stops Full zones, where every pixel is coloured. Defaults follow each display's reference look: ARRI and Stops grey, Skin Tone in colour. **Since:** the clean picture's B/W toggle became its Y chip in the one-or-none Y R G B chips, default colour, with the Loupe beside it (ADR 0034). (ARRI §2.2; LV §13.2.1)
5. **Channel chips look the same everywhere.** Y R G B, coloured when on and grey when off. One or none on the Channel Viewer (since ADR 0034; it was single choice on the Channel view), any combination with at least one on for the waveform. This matches Resolve's own two uses. (R20 pp. 2986, 3020)
6. **Anything that changes the measurement is tagged:** plots shown, tonal range, scale unit, channels, Stops mode, tolerances, the heatmap scale. Drawing-only settings (brightness, spread, graticule, legend, B/W under) are never tagged. (REPO ADR 0007, #83)
7. **No control that can make a reading look better than it is:** no low-pass, no overlay intensity, no picture brightness or contrast, no adjustable skin angle. (R20 p. 3012; REPO ADR 0013)
8. **Units:** 10-bit codes by default, % as the alternative, nits only for PQ/HLG outputs. The legacy units (mV, IRE, hex, 12-bit) are left out. (R20 p. 3009)
9. **Legends are popover toggles, on by default,** on every false colour and heatmap Panel.
10. **Gaps the research found outside #113, all settled since:**
    - a vectorscope tonal range (luma-qualified) chip: built (#124);
    - waveform reference-level lines for HDR: built (#128);
    - a 75 % + 100 % "both" targets option: built and the default (#175);
    - the hue-vectors graticule: built (#130);
    - whether to retire the Black and white Panel: retired from the Window (#118, ADR 0034).

## Amounts in the popover: one row, a value box, a reset (#225)

Resolve's own Pitch and Yaw rows are the model (owner screenshot, 2026-11-20): label, slider, value box, then a small circular reset arrow, one row each. Resolve also puts one reset icon in a section's corner that resets the whole section. ScopeCreep follows that, minus the keyframe diamond (it has no keyframes):

- **An amount is one row:** label, slider, a value box you can type into (with increase and decrease arrows; Up and Down, Shift for ten steps, Enter accepts, Escape cancels; clamped to the slider's range, in the slider's unit), and a circular reset icon that goes back to the default. The icon's tooltip names the default ("Reset to 100 %") and it is dim when the amount is already there. The old "Reset to default (100 %)" text line under each slider is gone.
- **A Panel reset** sits in the corner of the popover's Panel section ("Reset this Panel's settings"): every setting of that Panel instance goes back to its defaults, as one action; its position, size, zoom and tab are not settings and stay. It is dim when everything is already at default.
- **Groups are apart:** a choice setting keeps its heading; each group after the first has room above its heading and a quiet line, and the Panel section has more room than the rest.

## The Page bar: reordering is a gesture, not a setting (#336)

A page tab is dragged along the bar to reorder it; no chip, slider or popover row was added. The tab takes a press as a click and becomes a drag only past the same small threshold the Panels use, a thin marker in the accent shows the drop, and **Move page left** and **Move page right** (Layout menu, Hotkeys panel, Ctrl+Shift+Left and Right) do the same by keyboard and reach tabs the bar has scrolled out of sight. The number keys 1 to 9 go to pages 1 to 9; text and value fields take every key first, so a digit typed in one never changes the page.

## The New page list: pages are the presets (#341)

No chip, slider or popover row was added. The **+** on the Page bar and Layout > New page from open one list: **Empty**, **All Panels**, then each page the user has made, by name and in tab order; choosing a page makes a copy of it, so the colourist's own arrangements (with each Panel's settings, Chart mode and Link) are the presets, and the built-in Picture views, Scopes and Picture only are gone. It reads the pages when it opens, greys at nine pages and fits the smallest Window (ADR 0041 addendum).

## ScopeCreep files: in the popover, never on the toolbar (#351, spec #350)

No chip or slider was added. Saving and loading a Panel's settings is set-once work, so it sits in the popover's Panel section, right under the heading that carries the Panel reset: **Save a copy of Panel settings to...** (the system's file dialog) and **Load Panel settings...**, which opens a list with **Browse...** and Back (the saved list joined it in #352, below). Each line names its scope, so the three scopes (Panel, page, all pages) never blur. A Panel with no settings shows neither. They have no Command and no hotkey, and the toolbars and menu bar are unchanged (ADR 0068).

## All pages: in the Layout menu, never on a toolbar (#354, spec #350)

The whole set is the Layout menu's, beside Reset all: **Save all pages...**, **Load all pages...**, **Save a copy of all pages to...**. A tab's right-click menu does not show them (it is about one page). Each step takes the Layout menu's place, as Reset all's confirm row does: Save all pages is the name row Save page uses (#353: "Save all pages as", the name with a caret, Save, Cancel; Replace? with Cancel first); Load all pages is the saved sets A to Z with how many pages each holds where a hotkey would show, a separator, Browse..., Back; the Load and Replace confirm rows are heading lines, then Cancel first. The confirm row names at most three pages, so nine long names still fit the smallest Window. No new component or token.

## The saved list: in the popover's Load list (#352, spec #350)

No chip, slider or toolbar entry was added. The Panel section now reads **Save Panel settings...**, **Load Panel settings...**, **Save a copy of Panel settings to...** under the reset. Save... turns its own row into a name field (Enter saves, Escape or a click elsewhere drops it, nothing written); the Load list is the saved files A to Z, a quiet line, Browse..., Back; a file's hover is a tooltip of what it holds. A right-click on a file puts its menu (Rename, Delete..., Show in folder, Cancel) in the popover's place, as Replace with... does, rather than a second floating menu; the confirm rows (Delete, Replace) are one heading line, then Cancel first. Every row is the popover's own row, drawn through its tokens; the name field borrows the value box's focus border.

## A page as a ScopeCreep file: the tab's menu and the New page list (#353, spec #350)

No chip, slider, toolbar entry or Command was added. Saving a page is about the page clicked, so **Save page...** and **Save a copy of page to...** are the last group of a tab's right-click menu, not the menu bar's Layout menu. Save page... puts a name row in the menu's place (heading, the name with a caret, Save, Cancel; Enter saves, Escape drops it), built from the menu's own rows like the Appearance panel's hex box; a name in use turns it into a one-line Replace? heading, then Cancel first. Loading is making a page, so the saved pages are a section of the New page list (the **+** and Layout > New page from) after the user's own pages: a **Saved pages** heading, the files A to Z, then **Browse...**, all greyed at nine pages like every other way to make one. Every row is a menu row drawn through its tokens.

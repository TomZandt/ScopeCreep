# The Vectorscope chart mode uses X-Rite's published ColorChecker Classic and Legacy values

Date: 2026-12-04. Research: [colorchecker-reference-values](../research/colorchecker-reference-values.md). Follows ADR 0007.

The Vectorscope's chart mode lets a colourist box a ColorChecker in the picture and compare the 24 measured patches with reference targets. The targets are a ruler, so the ruler has to be right. Think of checking a tape measure against a certified metre rule: the rule has to be the maker's own, and it has to be the right batch, because X-Rite changed the chart's colorants in November 2014 and a chart's colours moved by up to 1.95 ΔE00 (white), averaging 0.85.

## Decision

- **Two datasets, both X-Rite's own, both L\*a\*b\* under D50 (2°):**
  - **Classic**: `ColorChecker24 - After November 2014` (charts made after the November 2014 change: today's Calibrite ColorChecker Classic).
  - **Legacy**: `ColorChecker24 - Before November 2014` (older charts, the 2005 data).
- **Edition names as shown in the interface match Resolve's Color Match list:** "Calibrite ColorChecker Classic" (the After November 2014 data, the default) and "Calibrite ColorChecker Classic - Legacy" (the Before November 2014 data). X-Rite's own names are "Before November 2014" and "After November 2014" (CGATS `ORIGINATOR` lines "ColorChecker24 - Before November2014 edition" and "ColorChecker24 - November2014 edition and newer"); both are the ColorChecker Classic product. The wording was checked against a screenshot of Resolve's chart list on 2026-12-04. The tooltip carries the X-Rite date wording.
- **Source:** X-Rite's CGATS files as mirrored on Zenodo ([record 3245895](https://zenodo.org/records/3245895)); the `colour` library's datasets of the same names were checked against them and agree exactly. Values are compiled into the app, not read from a file or the network.
- **Patches** are numbered 1 to 24, left to right and top to bottom, as in the glossary; 19 to 24 are the six neutrals. X-Rite's CGATS names (`A1` to `F4`) are column-major (letter = column, digit = row) and are reordered once, in the data, never in the drawing code.
- **Colour management rule (decided 2026-12-04):** a reference is a scene-referred patch, not a display colour. It is D50 L\*a\*b\* to XYZ, **Bradford** D50 to the working space's white, to the working space, with **no clipping** (cyan is outside Rec.709 and stays negative until the end), at one **fixed nominal exposure** (true reflectance, 0 stops: neutral 5, patch 22, at its own reference luma; changed 2026-12-04, see below), then through the **same Output Conversion the picture goes through** (ACES 2.0, DaVinci Wide Gamut with or without tone mapping, Rec.709, any Colour Setup the app supports). So targets are right whatever the project's colour management, and they depend on the chart edition and the Colour Setup and on nothing that was measured. Where the Colour Setup is only approximated, chart mode says so, as every display does (ADR 0007).
- **Mapping four corners to the patches** needs no published patch size. The corner clicks are the centres of patches 1, 6, 19 and 24 (exact for any gap), or the outer corners of the grid with the patch centres at the equal fractions (c + 0.5)/6 and (r + 0.5)/4 (at most 1.9 % of the width off). A homography, not a bilinear blend, if the chart is seen at an angle.

## Decided with the user (2026-12-04)

- **Exposure:** ~~anchored on neutral 5 (patch 22), the fitted exposure shared by all 24 targets~~ replaced after the user tried it, see "Changed after the user tried it" below. Still no per-channel gain, since it would hide the cast being judged.
- **Error:** each patch shows a delta E 2000 number and its dot is drawn against its target square on the Vectorscope; the target box size follows a stated tolerance (about 2 delta E, never smaller than the doubt between editions).
- **Tone-mapped Outputs:** references are run through the same Output Conversion, so chart mode works with tone mapping on, no warning-and-off.
- **Sample window:** the middle 50 % of each patch by default (60 % until #331), adjustable from 20 to 100 % in the Vectorscope's popover (the user asked for it despite wanting few controls).
- **Edition names:** as Resolve shows them, above.

## Changed after the user tried it (2026-12-04): fixed targets

The first build fitted an exposure so that neutral 5 rendered to the luma measured for it, which meant the 24 target boxes moved whenever the colourist changed exposure or colour in Resolve. The user tried it on a real ColorChecker in an ACES 2.0 project and expected the boxes to stay put: the job is to adjust until the dots land in the boxes, and a box that runs away from the dot is a ruler that stretches. Think of a dartboard that slides to wherever the dart landed: it can never be missed.

- **The targets are rendered once at a fixed nominal exposure** (true reflectance, 0 stops, neutral 5 at its own reference luma) and depend only on the chart edition and the Colour Setup (Output Conversion). Nothing measured goes into them, so they cannot move while grading; the dots move with exposure and colour, as on any vectorscope.
- **Each measured patch is compared with that same fixed reference**, so an exposure error shows (a chart a stop under is a stop off on every grey); the Vectorscope shows which way to move. How lightness and colour are read apart is "Lightness and colour read separately" below.
- **Consequence:** a chart that is deliberately under- or over-exposed (a lit scene, a creative grade) will not sit in the boxes, and the colourist reads the dots' direction, not a pass or fail. The exposure fitting, its error ("neutral 5 clipped") and the exposure readout in the label are gone; patch 22 is no longer special.
- **The numbers moved to the chart.** The strip of 24 reference-over-measured blocks and delta E numbers under the Vectorscope's plots was moved onto the chart overlay in the Channel Viewer: inside each sample window, the reference colour over the measured colour and the patch's delta E, flagged patches in the warning colour, dropped (number kept before the block) when the window is too small to read. The Vectorscope keeps only the dots, the boxes and its messages. The Channel Viewer shows a calm prompt, "Drag across the chart, corner to corner, to place it", while Chart mode is on and no chart is drawn.

## Lightness and colour read separately (2026-12-05)

With the targets fixed, a delta E that mixes lightness and colour would let an exposure error inflate every colour number. Think of a tailor's two tapes: one for length, one for width, so a garment that is too long never reads as too wide. So each patch is read in two ways, and the user chose the split:

- **Colour (all 24 patches): delta E 2000 with lightness removed.** The measured patch's display light is scaled by one gain on all three channels until its luminance equals its target's (what an exposure change does to light), then delta E 2000 is taken against the target. Setting only L to the target's L would not do: Lab chroma changes with exposure, so a stop of exposure would still move the number by 2 to 4. Scaling the light makes an exposure change leave the number unchanged, exactly for any Output that scales light (Rec.709, DaVinci Wide Gamut without tone mapping, PQ); a tone-mapped or ACES Output is not a scaling of the light, so its colour moves a little with exposure by design.
- **Exposure (the six greys, 19 to 24): signed stops**, `log2(measured luminance / target luminance)` on the Output's display light, one decimal, always written with its unit (`-0.4 stops` is 0.4 stop under; a colour difference is `1.3 ΔE`, and the three overall numbers carry theirs too, since a bare number does not say which it is). The label's width is the cell's; where the word "stops" cannot fit it is written `st`, and where neither fits the number is left out. It is the larger number in a grey's window; the grey's colour delta E is the smaller number beside it, the white-balance cast check. On a tone-mapped Output the stops are on the Output's light, so they are not the exposure change (smaller on some patches, larger on others: [findings #331](../findings/331-waveform-chart-mode.md)).
- **Flagging follows the same split.** The worst three patches by colour delta E beyond their tolerance (about 2, never smaller than the doubt between editions) are flagged, and any grey whose exposure is beyond **0.3 stop** is flagged too (its colour delta E counts as for any patch).
- **Small windows** drop the smaller number (a grey's colour delta E) first, then the swatch, then the number; a colour patch has one number.
- The exposure warning readout and the Waveform's part were built afterwards, see "The Waveform and Chart mode as one switch" below.

## The Waveform and Chart mode as one switch (2026-12-05, #331)

The user decided that the Vectorscope, the Waveform and the Channel Viewer all use Chart mode. Think of one master switch for the lights in three rooms of a studio, with a wall switch in each room: flipping any of them lights or darkens all three, and no room can be left behind.

- **One shared switch.** Each of the three Panels carries the same Chart chip (the Vectorscope's beside Mono, the Waveform's after Col, the Channel Viewer's after the Loupe). Choosing it on any Panel sets it on every Panel that has one (`DisplaySet::choose`), and a Panel added or duplicated while it is on, or settings saved with the chips apart, are brought in line (`DisplaySet::sync_chart`). The chart edition and the sample window stay the Vectorscope's popover choices; with no Vectorscope open the Waveform uses Classic and the default window.
- **The Waveform plots only the six greys.** In Chart mode its measuring pass counts only the pixels inside the sample windows of patches 19 to 24, the chart's bottom row (the other 18 patches are noise for exposure and contrast); the greys keep their place across the picture, so each is a short trace at its own columns. Mode off is the Waveform as it was, bit for bit. With no chart drawn it plots nothing and says, as the Vectorscope does, "Drag across the chart in the Channel Viewer, corner to corner, to place it".
- **Six target bars, fixed.** A bar for each grey at the reference luma of its patch, in the Waveform's own scale (Levels, units, luma weights), over the columns of the patch's sample window. They come from the same fixed, colour-managed targets as the Vectorscope's boxes (chart edition, Output Conversion, any Colour Setup) and depend on nothing measured, so they never move with the picture. The user sets exposure and contrast by putting the white and black patches (and the four greys between) on their bars. They are drawn at the luma code, which for a neutral patch is also its red, green and blue. They are hidden while no chart is drawn.
- **An exposure note.** While the overall exposure (the median of the six greys' stops, below) is more than 0.3 stop from the references the Waveform says, in the warning colour, "Exposure about 0.6 stops under" (or "over"); within the tolerance it says nothing. It is a readout: no control, and it never moves a target.
- **Sample window 50 %.** The default is now the middle 50 % of each patch (it was 60 %): a smaller window keeps clear of the patch edges and of the chart's blur and flare on a hand-placed quad, at the cost of fewer pixels. Still 20 to 100 % in the popover.
- The Channel Viewer's chart overlay changed too, as the next two sections say.

## Numbers outside the swatch, and overall readouts (2026-12-05, #331)

- **Numbers move out of the sample window.** The user found the numbers clipped and overlapping inside the windows ("+0.51.1"). The swatch (reference over measured) now fills the window and each patch's number is written in the margin of its cell just under the window, on a dark label no wider than the cell, so a label can never reach a neighbour's. A grey's label has two lines when the margin has room (the stops, then its colour delta E smaller beneath); with room for one line only the stops stay (the smaller number goes first), with none the number goes and the swatch stays. The sample window being 50 % leaves a quarter of the cell's height below it for the label.
- **Overall readouts, as medians.** One line on the chart overlay says "Exposure -0.4 stops  ·  Colour 1.2  ·  Grey cast 0.5": the median of the six greys' stops, the median colour-only delta E of the 18 colours and the median colour delta E of the greys. It is a **median, not a mean**, so one glared, shadowed or damaged patch cannot move it (a 50 % breakdown point); a patch that read nothing is left out. The exposure median is also the Waveform's warning. Reasoning and sources: [chart-exposure-colour-and-medians](../research/chart-exposure-colour-and-medians.md), sections 3 and 4.

## Scene and display stops (2026-12-05, #331)

Until now a grey's stops were `log2` of the screen's luminance over the reference's. That is the light on the display, and a tone-mapped Output (ACES 2.0) bends it: a stop of exposure shows as less than a stop on some patches and more on others. The user wants a number that works in any colour space and means what a camera's exposure or Resolve's Offset means.

- **Stops has two meanings, chosen in the Vectorscope's settings (shared by every Panel that shows them).** *Scene* (the default) is the change in scene exposure that the Output Conversion turns into the measured luminance. *Display* is the light on the screen after the tone curve, as before. For Rec.709 as sent (no tone curve) the two agree.
- **How Scene is found.** Not by an analytic inverse of each Output Conversion (none published for ACES 2.0 was found) but by tabulating the app's own forward conversion, once per chart edition and Colour Setup, over scene gains from -14 to +10 stops in 1/16 stop steps, and reading the measurement off that table. Where the measurement is off the table or above the Output's peak, the display value is given and the readout adds "(screen)". The maths, its limits, what was checked by independent calculation and what only a person in Resolve can check are in [the research note](../research/chart-exposure-colour-and-medians.md), section 1.
- **The same meaning everywhere:** the Channel Viewer's numbers, the overall readout, the flags and the Waveform's exposure line all use the chosen one.
- **Colour delta E, the 0.3 stop tolerance and the sample window** are justified in the research note (sections 2, 4 and 5); the tolerance is a design choice and no source for it was found.

## Alternatives not taken

- **Only the current edition:** simpler, but a colourist holding a pre-2014 chart (many are still in use; a chart is replaced every two to four years, but not always) would see white off by ΔE00 1.95 and cyan by 1.57 and blame their grade.
- **colour-nuke's rendered charts or a third-party average** (BabelColor's 30-chart average): BabelColor's average is not the vendor's published reference (it is within ΔE00 0.49 of the "Before" data on average, 1.1 at most, and is a cross-check only), and colour-nuke's charts are half-float pictures in other colour spaces, not the data.
- **Older datasets (McCamy 1976, `colour`'s `ColorChecker 1976`, or the 2005 list under another name):** not what X-Rite's current instructions point a user to; the 2005 data is already the Legacy set.
- **The user typing in their own chart's measured Lab:** possible later; it is more accurate for one chart and a worse default.
- **Targets that follow the picture's neutral 5 (the first build):** hides the exposure error and moves the boxes while grading; the user rejected it on trying it (above).

## Consequences

- The data is two 24-row tables and the test checks the interface against the conversion tables in the research note (linear Rec.709, sRGB-encoded, Cb/Cr).
- A third edition (X-Rite or Calibrite change the colorants again) is another table and a UI name; the "Classic" label would then need a date.
- The patch size and gap are not published and are not needed; they were not verified from a primary source (X-Rite's pages refused automated fetching), so the research note records them as unverified.
- Neither CGATS file names an illuminant or observer: D50 2° comes from the `colour` library and the ICC convention. X-Rite's file states M0 on an i1Pro 2 for the "After" data only; nothing found states a measurement condition for the "Before" data.
- Nothing here was measured in Resolve or ScopeCreep.

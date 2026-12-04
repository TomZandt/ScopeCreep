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
- **Colour management rule (decided 2026-12-04):** a reference is a scene-referred patch, not a display colour. It is D50 L\*a\*b\* to XYZ, **Bradford** D50 to the working space's white, to the working space, with **no clipping** (cyan is outside Rec.709 and stays negative until the end), at an exposure fitted so that **neutral 5 (patch 22)** renders to the luminance measured for it, then through the **same Output Conversion the picture goes through** (ACES 2.0, DaVinci Wide Gamut with or without tone mapping, Rec.709, any Colour Setup the app supports). So targets are right whatever the project's colour management, and an exposure error never reads as a colour error. Where the Colour Setup is only approximated, chart mode says so, as every display does (ADR 0007).
- **Mapping four corners to the patches** needs no published patch size. The corner clicks are the centres of patches 1, 6, 19 and 24 (exact for any gap), or the outer corners of the grid with the patch centres at the equal fractions (c + 0.5)/6 and (r + 0.5)/4 (at most 1.9 % of the width off). A homography, not a bilinear blend, if the chart is seen at an angle.

## Decided with the user (2026-12-04)

- **Exposure:** anchored on neutral 5 (patch 22); the fitted exposure is shared by all 24 targets. No per-channel gain, since it would hide the cast being judged.
- **Error:** each patch shows a delta E 2000 number and its dot is drawn against its target square on the Vectorscope; the target box size follows a stated tolerance (about 2 delta E, never smaller than the doubt between editions).
- **Tone-mapped Outputs:** references are run through the same Output Conversion, so chart mode works with tone mapping on, no warning-and-off.
- **Sample window:** the middle 60 % of each patch by default, adjustable from the Vectorscope's popover (the user asked for it despite wanting few controls).
- **Edition names:** as Resolve shows them, above.

## Alternatives not taken

- **Only the current edition:** simpler, but a colourist holding a pre-2014 chart (many are still in use; a chart is replaced every two to four years, but not always) would see white off by ΔE00 1.95 and cyan by 1.57 and blame their grade.
- **colour-nuke's rendered charts or a third-party average** (BabelColor's 30-chart average): BabelColor's average is not the vendor's published reference (it is within ΔE00 0.49 of the "Before" data on average, 1.1 at most, and is a cross-check only), and colour-nuke's charts are half-float pictures in other colour spaces, not the data.
- **Older datasets (McCamy 1976, `colour`'s `ColorChecker 1976`, or the 2005 list under another name):** not what X-Rite's current instructions point a user to; the 2005 data is already the Legacy set.
- **The user typing in their own chart's measured Lab:** possible later; it is more accurate for one chart and a worse default.

## Consequences

- The data is two 24-row tables and the test checks the interface against the conversion tables in the research note (linear Rec.709, sRGB-encoded, Cb/Cr).
- A third edition (X-Rite or Calibrite change the colorants again) is another table and a UI name; the "Classic" label would then need a date.
- The patch size and gap are not published and are not needed; they were not verified from a primary source (X-Rite's pages refused automated fetching), so the research note records them as unverified.
- Neither CGATS file names an illuminant or observer: D50 2° comes from the `colour` library and the ICC convention. X-Rite's file states M0 on an i1Pro 2 for the "After" data only; nothing found states a measurement condition for the "Before" data.
- Nothing here was measured in Resolve or ScopeCreep.

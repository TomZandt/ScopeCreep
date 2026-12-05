# ColorChecker Classic reference values

Desk research for the milestone 2 tests, done on 2026-11-16. The values below were computed from published data, not measured with ScopeCreep or Resolve. Claims marked *inferred* were not stated by a source.

## Which data is authoritative

- **Use X-Rite's "ColorChecker24 – After November 2014" values.** They are L\*a\*b\* under D50 (2°), measured 2015-04-28 on an i1Pro 2 (M0).
  - X-Rite's CGATS file is mirrored on Zenodo: <https://zenodo.org/records/3245895>.
  - The same values ship in the `colour` library as `ColorChecker24 - After November 2014`; the two agree to within 7e-14.
  - *Inferred:* today's Calibrite ColorChecker Classic uses these values. The production date is printed on the back of each chart.
- **colour-nuke's rendered charts** (<https://github.com/colour-science/colour-nuke/tree/master/colour_nuke/resources/images>, BSD-3-Clause):
  - Half-float EXRs in about 54 colour spaces, made by `colour_rendition_chart.nk` with CAT02 adaptation.
  - The linear ColorChecker2014 files match the values below to half-float precision.
  - Their **ACEScct, ACEScc and ACESproxy files are linear ACEScg, not log-encoded**: the script applies matrices only.
  - **No DaVinci Wide Gamut or DaVinci Intermediate files exist.**
  - The ColorChecker2005 set is for the older chart edition.
- **AMPAS's aces-dev and related repos** hold no ColorChecker reference frames.

## How the values were computed

- **Adaptation:** Bradford, the ICC convention for D50 L\*a\*b\* data. D50 to D65 for Rec.709 and DaVinci Wide Gamut; D50 to the ACES white for AP0 and AP1. Using CAT02 instead moves Rec.709 luma by at most 0.33 % and changes no band.
- **ACEScct** (S-2016-001, <https://docs.acescentral.com/encodings/acescct/>): x ≤ 0.0078125 gives 10.5402377416545 x + 0.0729055341958355; otherwise (log2 x + 9.72) / 17.52. 18 % grey encodes to 0.4136.
- **DaVinci Intermediate** (Blackmagic, *DaVinci Resolve 17 Wide Gamut Intermediate*): x ≤ 0.00262409 gives 10.44426855 x; otherwise 0.07329248 (log2(x + 0.0075) + 7.0). 18 % grey encodes to 0.3360.
- **Rec.709 luma:** 0.2126 R′ + 0.7152 G′ + 0.0722 B′, full range, on values encoded with the BT.709 OETF. 18 % grey gives 40.90 %. A pure 2.4 inverse EOTF gives 48.94 % instead.
- **Hue:** atan2(Cr, Cb) in BT.709 Cb/Cr, with 0° at +Cb, measured counter-clockwise.
  - Rec.709 primaries and secondaries: R 102.9°, Yl 174.8°, G 229.7°, Cy 282.9°, B 354.8°, Mg 49.7°.
  - The traditional skin-tone I-line is 123° in the composite U/V plane, which rescales to 134.5° in BT.709 Cb/Cr. That is the theoretical angle: Resolve 21.2's vectorscope was measured drawing its line at 123.3° on screen, so the app uses 123° ([finding 60](../findings/60-skin-tone-line.md), ADR 0018's 2026-11-17 update, `app/src/skin_tone.rs`).
- **Out of gamut:** only cyan (18) goes negative in Rec.709 (linear R −0.044). No patch is negative in DaVinci Wide Gamut, Rec.2020, ACEScg or ACES2065-1.

## The 24 patches at true reflectance

| # | Patch | Y | Stops from 18 % | ACEScct (R G B) | DaVinci Intermediate (R G B) | Rec.709 luma, BT.709 OETF | ARRI-style band | Hue in Rec.709 Cb/Cr |
|---|---|---|---|---|---|---|---|---|
| 1 | dark skin | 0.0971 | -0.89 | 0.3904 0.3519 0.3206 | 0.3027 0.2575 0.2365 | 27.89 % | none | 120.7° |
| 2 | light skin | 0.3327 | +0.89 | 0.4886 0.4546 0.4321 | 0.4253 0.3841 0.3680 | 56.17 % | none | 117.8° |
| 3 | blue sky | 0.1810 | +0.01 | 0.3950 0.4158 0.4581 | 0.3223 0.3500 0.3840 | 40.49 % | green | 322.3° |
| 4 | foliage | 0.1340 | -0.43 | 0.3791 0.3965 0.3270 | 0.2902 0.3032 0.2474 | 34.22 % | none | 197.6° |
| 5 | blue flower | 0.2310 | +0.36 | 0.4344 0.4287 0.4791 | 0.3676 0.3698 0.4107 | 46.65 % | none | 359.6° |
| 6 | bluish green | 0.4171 | +1.21 | 0.4446 0.4941 0.4825 | 0.3797 0.4327 0.4208 | 62.18 % | none | 272.5° |
| 7 | orange | 0.3053 | +0.76 | 0.5021 0.4366 0.3278 | 0.4389 0.3540 0.2859 | 50.49 % | none | 131.7° |
| 8 | purplish blue | 0.1128 | -0.67 | 0.3554 0.3669 0.4682 | 0.2865 0.3158 0.3922 | 29.84 % | none | 341.6° |
| 9 | moderate red | 0.1847 | +0.04 | 0.4743 0.3762 0.3802 | 0.4055 0.2980 0.3083 | 36.33 % | none | 96.0° |
| 10 | purple | 0.0632 | -1.51 | 0.3544 0.3047 0.3849 | 0.2677 0.2338 0.2934 | 20.85 % | none | 38.9° |
| 11 | yellow green | 0.4295 | +1.25 | 0.4740 0.4943 0.3639 | 0.4052 0.4197 0.3167 | 63.66 % | none | 189.4° |
| 12 | orange yellow | 0.4214 | +1.23 | 0.5121 0.4756 0.3391 | 0.4517 0.3987 0.3061 | 61.76 % | none | 149.7° |
| 13 | blue | 0.0590 | -1.61 | 0.2946 0.3062 0.4415 | 0.2272 0.2628 0.3573 | 18.66 % | none | 342.1° |
| 14 | green | 0.2231 | +0.31 | 0.3870 0.4475 0.3532 | 0.3012 0.3624 0.2818 | 43.38 % | none | 234.1° |
| 15 | red | 0.1238 | -0.54 | 0.4522 0.3299 0.3055 | 0.3765 0.2412 0.2370 | 25.91 % | none | 101.6° |
| 16 | yellow | 0.5901 | +1.71 | 0.5267 0.5107 0.3511 | 0.4703 0.4406 0.3291 | 73.83 % | none | 163.6° |
| 17 | magenta | 0.1876 | +0.06 | 0.4708 0.3744 0.4473 | 0.4049 0.3168 0.3751 | 36.99 % | none | 68.9° |
| 18 | cyan | 0.1850 | +0.04 | 0.3362 0.4286 0.4690 | 0.2709 0.3641 0.3958 | 34.56 % | none | 293.5° |
| 19 | white 9.5 (.05 D) | 0.8802 | +2.29 | 0.5442 0.5446 0.5405 | 0.5000 0.4999 0.4964 | 93.86 % | none | 180.6° |
| 20 | neutral 8 (.23 D) | 0.5900 | +1.71 | 0.5109 0.5116 0.5107 | 0.4581 0.4586 0.4579 | 76.77 % | none | 228.9° |
| 21 | neutral 6.5 (.44 D) | 0.3649 | +1.02 | 0.4710 0.4721 0.4719 | 0.4077 0.4089 0.4087 | 59.92 % | none | 272.1° |
| 22 | neutral 5 (.70 D) | 0.1906 | +0.08 | 0.4182 0.4184 0.4180 | 0.3417 0.3419 0.3415 | 42.23 % | none | 215.4° |
| 23 | neutral 3.5 (1.05 D) | 0.0882 | -1.03 | 0.3538 0.3552 0.3561 | 0.2639 0.2655 0.2662 | 26.95 % | none | 300.5° |
| 24 | black 2 (1.5 D) | 0.0315 | -2.51 | 0.2699 0.2700 0.2719 | 0.1700 0.1703 0.1716 | 13.29 % | none | 346.2° |

## What this means for the chart routine

- **The bands are narrower than the patches are apart.** At true exposure through the plain BT.709 OETF, neutral 5 lands at 42.23 %, just above the ARRI-style green band (38–42 %). Neutral 6.5 lands at 59.92 %, above pink (52–56 %).
  - The two bands are about 0.8 stop apart; the two patches are 0.94 stop apart.
  - Both land only when the picture is pulled down by 0.19–0.27 stop (BT.709 OETF), or 0.61–0.81 stop (pure 2.4), or through a tone-mapped output that rolls off the highlights.
- **Neutral 5 is 19.06 %, not 18 %.** It sits at +0.08 stops and neutral 6.5 at +1.02 stops, whatever the Timeline Colour Space or output curve. That is why ScopeCreep's chart check uses stops.
- **The skin patches** are 1 (dark skin) and 2 (light skin), at 120.7° and 117.8°. At true exposure they sit at 27.9 % and 56.2 % luma.
- **Blackmagic's cameras** describe pink as good exposure for lighter skin and green for darker skin, but publish no levels, and the levels change with camera model and ISO (see [false-colour-and-skin-tools](false-colour-and-skin-tools.md)).


---

# Both editions, the chart's layout, and comparing a measured patch with its reference

Added 2026-12-04 for the Vectorscope chart mode ([ADR 0065](../adr/0065-the-vectorscope-chart-mode-uses-x-rites-published-colorchecker-classic-and-legacy-values.md)). Same rules as above: values computed from published data, not measured with ScopeCreep or Resolve; *inferred* marks what no source states.

## The two editions and what X-Rite calls them

X-Rite changed the colorants of the ColorChecker Classic (and SG) for "regulatory and compliance reasons" and published new reference data for charts made after the change ([Zenodo record 3245895](https://zenodo.org/records/3245895), which copies X-Rite's "New Color Specifications for ColorChecker SG and Classic Charts", 2016). Its words: owners of charts produced prior to November 2014 "should continue referring to the reference data 'Before November 2014'", owners of newer charts "should refer to the new reference data 'After November 2014'". The production date is printed on the back of the chart; newer charts print a "Month Year Edition" bottom right (X-Rite support page, read through a search result because X-Rite's site refused automated fetches).

| Name | Where it comes from |
|---|---|
| **ColorChecker24 - Before November 2014** (CGATS `ORIGINATOR "ColorChecker24 - Before November2014 edition"`) | X-Rite's file `ColorChecker24_Before_Nov2014.txt`; the `colour` library names it `ColorChecker24 - Before November 2014` and says it matches GretagMacbeth's 2005 data |
| **ColorChecker24 - After November 2014** (CGATS `ORIGINATOR "ColorChecker24 - November2014 edition and newer"`) | X-Rite's file `ColorChecker24_After_Nov2014.txt`; `colour` name `ColorChecker24 - After November 2014` |
| **ColorChecker Classic** | The product's name, for both editions (Calibrite, which now sells it: "The standard 24-patch target", "Replaces the X-Rite ColorChecker Classic (MSCCC)") |
| **Legacy** | **Not an X-Rite or Calibrite name.** It is how DaVinci Resolve's Color Match lists the older data, per a Blackmagic forum post seen through a search result (the page itself refused automated fetching), so not confirmed against Resolve's own manual. Using it in ScopeCreep's interface is our choice, and would match Resolve's wording if that report is right |

BabelColor notes that the November 2014 charts themselves are ambiguous: its page says the "After" file covers charts made "AFTER November 2014 (including November 2014 according to a comment in the file!)" ([BabelColor, The ColorChecker Pages](https://babelcolor.com/colorchecker-2.htm)). A chart without a printed date is likely older (X-Rite support page, via search result).

## Measurement conditions

| | Before November 2014 | After November 2014 |
|---|---|---|
| Colour space | CIE L\*a\*b\* | CIE L\*a\*b\* |
| Illuminant and observer | **Not in the file.** The `colour` library records them as ICC D50 (X 0.9642, Y 1, Z 0.8249), 2° observer | **Not in the file**, same `colour` record |
| Instrument | Not stated in X-Rite's file. BabelColor says X-Rite's "before" data are the 2005 data and that its own 30-chart average (24 i1Pro, 3 DTP20, 2 Spectrolino/Spectroscan, 1 DTP22) differs from it by ΔE00 0.49 on average, 1.1 at most | `i1Pro 2 ; Serial number 1001785`, measured 2015-04-28 14:33 |
| Condition | Not stated (the file's header date, 3/27/2000, looks like a template leftover; *inferred*) | `MeasurementCondition=M0 Filter=no` |
| Geometry | BabelColor: "45 deg./0 deg. for all data sets" | same |

*Inferred:* both sets are D50 2° data, since both are given in D50 by every consumer found (`colour`, ICC convention) and the "After" values match the existing note's use. The files do not say so themselves. M0 is X-Rite's stated condition for the "After" file only; nothing found states one for the "Before" file.

## Layout and numbering

- **Grid:** four rows of six patches. Calibrite: "a 4×6 grid of 24 color patches, arranged in four rows of six" ([Know Your Chart](https://calibrite.com/us/know-your-chart-a-color-perfectionists-guide-to-the-24-patch-colorchecker-classic/)). Row 1 natural colours (skin, sky, foliage), row 2 in-between colours, row 3 primaries and secondaries, row 4 the grey scale "from white to black" (same page).
- **Numbering:** 1 to 24, left to right then top to bottom (the repo's GLOSSARY: Patch). Row 1 is 1 to 6, row 2 is 7 to 12, row 3 is 13 to 18, **row 4 is 19 to 24: the six neutrals**, white 9.5 (19) to black 2 (24).
- **X-Rite's CGATS names are column-major.** `A1 A2 A3 A4 B1 ...`: the letter A to F is the chart column and the digit 1 to 4 the chart row, so patch number = (digit − 1) × 6 + column index + 1. A1 is dark skin (1), B1 light skin (2), A2 orange (7), A4 white (19), F4 black (24). *Inferred from the values* (A1 is 37.5 L\*, dark skin; A4 is 95 to 96.5 L\*, the white), and the `colour` library, which lists the same values row-major, agrees to the last digit (checked: zero difference for both editions).
- **Orientation:** the white-to-black row is at the bottom when the chart is upright (Calibrite lists the grey scale last). The names of patches 19 to 24 in the tables below (`white 9.5 (.05 D)` to `black 2 (1.5 D)`) are the long-standing Macbeth names; *inferred:* the bracketed number is the patch's optical density, and the Munsell-style number before it is its value.

## Physical proportions

Primary sources are thin; X-Rite's own pages refused automated fetching, so most numbers below come from search results quoting them.

| Quantity | Value | Source and status |
|---|---|---|
| Target (card) size | 203 × 292 mm | Calibrite's product page ([ColorChecker Classic](https://calibrite.com/us/product/colorchecker-classic/)): "an ideal size of 203 x 292mm". Stated, primary |
| Other card sizes in circulation | 8.25 × 11 in (216 × 279 mm); 8.1 × 11.375 in (206 × 289 mm) | Retailers ([Abelcine](https://www.abelcine.com/buy/lenses-accessories/optical-evaluation-tools/x-rite-colorchecker-classic-target)) and search results quoting X-Rite's older pages. They disagree: the card is not a reliable size |
| Colour chip area | 7 × 10.75 in (178 × 273 mm) | Several retailers' spec lines (JZS Camera, FRENEL, Multilab) per a search result, which also quotes "17.8 x 273 cm" with a unit typo. Not seen on a primary page. Unverified |
| Patch size and gap | **Not published** in anything found | Neither Calibrite's page, X-Rite's brochure (not fetchable) nor retailers give them |

*Inferred, so treat as unverified:* the chip area has aspect 1.536, close to 6 : 4 = 1.5 plus gaps. With uniform square patches p and gaps g, 6p + 5g = 10.75 in and 4p + 3g = 7 in has the single solution p = 1.375 in, g = 0.5 in, but the two equations are nearly dependent, so rounding in the chip area moves it a long way: p = 1.5 in, g = 0.35 in fits just as well (6 × 1.5 + 5 × 0.35 = 10.75; 4 × 1.5 + 3 × 0.35 = 7.05). The patch size cannot be derived.

**What the mapping needs.** Mapping four corner points to 24 patch centres does not need the patch size, only the gap-to-patch ratio, and the ratio hardly matters:

- If the colourist marks the **centres of the four corner patches** (1, 6, 19, 24), the centre of patch (row r, column c), r 0 to 3, c 0 to 5, is the bilinear blend with fractions c/5 and r/3. Exact, whatever the gap.
- If they mark the **outer corners of the whole patch grid**, the centre of column c is at (c(p + g) + p/2) / (6p + 5g) of the width. For the two candidate solutions above column 0 is at 6.4 % and 6.98 % of the width and column 5 at 93.6 % and 93.0 %: they differ by at most 0.6 % of the width, against a patch half-width of about 7 %. Using equal fractions (c + 0.5)/6 is off by at most 1.9 % of the width (column 0: 8.3 % against 6.4 to 7.0 %). Either is fine for a sample taken from the middle of each patch. A bilinear blend of the four corners is exact for a chart seen square-on or as a parallelogram; a chart photographed at an angle (perspective) needs a homography of the four corners instead.
- A sampling window of about the middle 40 to 60 % of each patch (inferred, not published) stays inside any of the candidate patch sizes, with the colour variation of a printed patch averaged out.

## Same values, both editions

Lab values are from X-Rite's CGATS files (Zenodo record 3245895, downloaded 2026-12-04 and read with the patch order above) and equal the `colour` library's `ColorChecker24 - After November 2014` / `... - Before November 2014` datasets exactly (maximum difference 0.0, both editions). The "After" values are the 2-decimal figures in the file; the "Before" values have three decimals.

Δ columns are After minus Before. ΔE00 is CIEDE2000 (Sharma, Wu, Dalal 2005, kL = kC = kH = 1), ΔE76 the plain Lab distance, Δh° the change in Lab hue angle (meaningless for the neutrals, whose chroma is below 1.3).

| # | Patch | After L* a* b* | Before L* a* b* | ΔE00 | ΔE76 | ΔL* | ΔC*ab | Δh° |
|---|---|---|---|---|---|---|---|---|
| 1 | dark skin | 37.54 14.37 14.92 | 37.986 13.555 14.059 | 0.77 | 1.27 | -0.45 | +1.19 | +0.0 |
| 2 | light skin | 64.66 19.27 17.50 | 65.711 18.130 17.810 | 1.24 | 1.58 | -1.05 | +0.62 | -2.2 |
| 3 | blue sky | 49.32 -3.82 -22.54 | 49.927 -4.880 -21.905 | 1.13 | 1.38 | -0.61 | +0.42 | +2.9 |
| 4 | foliage | 43.46 -12.74 22.72 | 43.139 -13.095 21.905 | 0.65 | 0.95 | +0.32 | +0.53 | -1.6 |
| 5 | blue flower | 54.94 9.61 -24.79 | 55.112 8.844 -25.399 | 0.96 | 0.99 | -0.17 | -0.31 | +2.0 |
| 6 | bluish green | 70.48 -32.26 -0.37 | 70.719 -33.397 -0.199 | 0.51 | 1.17 | -0.24 | -1.14 | +0.3 |
| 7 | orange | 62.73 35.83 56.50 | 62.661 36.067 57.096 | 0.18 | 0.65 | +0.07 | -0.63 | -0.1 |
| 8 | purplish blue | 39.43 10.75 -45.17 | 40.020 10.410 -45.964 | 0.79 | 1.05 | -0.59 | -0.70 | +0.6 |
| 9 | moderate red | 50.57 48.64 16.67 | 51.124 48.239 16.248 | 0.59 | 0.80 | -0.55 | +0.52 | +0.3 |
| 10 | purple | 30.10 22.54 -20.87 | 30.325 22.976 -21.587 | 0.42 | 0.87 | -0.22 | -0.81 | +0.4 |
| 11 | yellow green | 71.77 -24.13 58.19 | 72.532 -23.709 57.255 | 0.63 | 1.28 | -0.76 | +1.02 | +0.0 |
| 12 | orange yellow | 71.51 18.24 67.37 | 71.941 19.363 67.857 | 0.70 | 1.30 | -0.43 | -0.77 | +0.8 |
| 13 | blue | 28.37 15.42 -49.80 | 28.778 14.179 -50.297 | 1.10 | 1.40 | -0.41 | -0.12 | +1.5 |
| 14 | green | 54.38 -39.72 32.27 | 55.261 -38.342 31.370 | 0.98 | 1.87 | -0.88 | +1.64 | +0.2 |
| 15 | red | 42.43 51.05 28.62 | 42.101 53.378 28.190 | 1.04 | 2.39 | +0.33 | -1.84 | +1.4 |
| 16 | yellow | 81.80 2.67 80.41 | 81.733 4.039 79.819 | 0.82 | 1.49 | +0.07 | +0.53 | +1.0 |
| 17 | magenta | 50.63 51.28 -14.12 | 51.935 49.986 -14.574 | 1.39 | 1.89 | -1.30 | +1.12 | +0.9 |
| 18 | cyan | 49.57 -29.71 -28.32 | 51.038 -28.631 -28.638 | 1.57 | 1.85 | -1.47 | +0.55 | -1.4 |
| 19 | white 9.5 (.05 D) | 95.19 -1.03 2.93 | 96.539 -0.425 1.186 | 1.95 | 2.29 | -1.35 | +1.85 | -0.3 |
| 20 | neutral 8 (.23 D) | 81.29 -0.57 0.44 | 81.257 -0.638 -0.335 | 0.77 | 0.78 | +0.03 | -0.00 | -65.4 |
| 21 | neutral 6.5 (.44 D) | 66.89 -0.75 -0.06 | 66.766 -0.734 -0.504 | 0.45 | 0.46 | +0.12 | -0.14 | -29.9 |
| 22 | neutral 5 (.70 D) | 50.76 -0.13 0.14 | 50.867 -0.153 -0.270 | 0.42 | 0.42 | -0.11 | -0.12 | -107.6 |
| 23 | neutral 3.5 (1.05 D) | 35.63 -0.46 -0.48 | 35.656 -0.421 -1.231 | 0.73 | 0.75 | -0.03 | -0.64 | -24.9 |
| 24 | black 2 (1.5 D) | 20.64 0.07 -0.46 | 20.461 -0.079 -0.973 | 0.56 | 0.56 | +0.18 | -0.51 | +13.3 |

**How big the differences are.** ΔE00 averages 0.85 and peaks at 1.95, which matches BabelColor's "average 0.85, maximum 1.95, 7 patches larger than 1.0" exactly ([BabelColor](https://babelcolor.com/colorchecker-2.htm)); this note counts seven patches at or above 1.0: white 19 (1.95), cyan 18 (1.57), magenta 17 (1.39), light skin 2 (1.24), blue sky 3 (1.13), blue 13 (1.10), red 15 (1.04). The largest plain Lab distances are red (ΔE76 2.39, chroma −1.84), white (2.29), magenta (1.89) and green (1.87). The white patch changes most: L\* 96.54 to 95.19 and b\* 1.19 to 2.93, so the current white is a little darker and yellower. The skin patches differ by ΔE00 0.77 and 1.24.

## Conversions for the app's tests

Computed as in "How the values were computed" above, and checked against the existing table (the hues and Rec.709 luma of the "After" set agree to 0.1° and 0.01 %):

- L\*a\*b\* to XYZ with the ICC D50 white (0.9642, 1, 0.8249) and CIE ε = 216/24389, κ = 24389/27;
- Bradford adaptation D50 to D65 (x 0.3127, y 0.3290);
- XYZ to linear Rec.709 with the inverse of the RGB-to-XYZ matrix built from the BT.709 primaries and that D65 white (whose first row is 0.41239 0.35758 0.18048);
- **no clipping**: the cyan patch (18) is negative in linear R, so its sRGB-encoded and Cb/Cr values use the sign-symmetric curve (−f(−x));
- **sRGB-encoded** with IEC 61966-2-1 (12.92 x below 0.0031308, else 1.055 x^(1/2.4) − 0.055);
- **Cb/Cr** full range, BT.709 (Y′ = 0.2126 R′ + 0.7152 G′ + 0.0722 B′, Cb = (B′ − Y′)/1.8556, Cr = (R′ − Y′)/1.5748), from the sRGB-encoded values and, in the last-but-two column, from the BT.709 OETF (4.5 x below 0.018, else 1.099 x^0.45 − 0.099) as the existing hue column uses. Hue = atan2(Cr, Cb) from the OETF pair, 0° at +Cb, counter-clockwise; chroma = √(Cb² + Cr²) from the OETF pair. Which encoding a Vectorscope uses is the app's decision, so both are given.

### ColorChecker24 - After November 2014

| # | Patch | Linear Rec.709 R G B | sRGB-encoded R G B | Cb Cr (from sRGB) | Cb Cr (from BT.709 OETF) | Hue° | Chroma |
|---|---|---|---|---|---|---|---|
| 1 | dark skin | 0.1737 0.0788 0.0528 | 0.4538 0.3109 0.2549 | -0.0444 +0.0740 | -0.0459 +0.0775 | 120.7 | 0.0901 |
| 2 | light skin | 0.5599 0.2774 0.2109 | 0.7735 0.5633 0.4966 | -0.0575 +0.1081 | -0.0621 +0.1180 | 117.8 | 0.1333 |
| 3 | blue sky | 0.1042 0.1889 0.3289 | 0.3562 0.4719 0.6088 | +0.0817 -0.0641 | +0.0875 -0.0677 | 322.3 | 0.1107 |
| 4 | foliage | 0.1058 0.1507 0.0508 | 0.3587 0.4246 0.2499 | -0.0798 -0.0249 | -0.0828 -0.0263 | 197.6 | 0.0869 |
| 5 | blue flower | 0.2275 0.2124 0.4264 | 0.5143 0.4982 0.6846 | +0.0914 -0.0005 | +0.0988 -0.0007 | 359.6 | 0.0988 |
| 6 | bluish green | 0.1153 0.5074 0.4111 | 0.3739 0.7402 0.6734 | +0.0086 -0.1801 | +0.0086 -0.1937 | 272.5 | 0.1939 |
| 7 | orange | 0.7460 0.2021 0.0298 | 0.8787 0.4868 0.1892 | -0.1937 +0.2096 | -0.2035 +0.2282 | 131.7 | 0.3057 |
| 8 | purplish blue | 0.0588 0.1012 0.3877 | 0.2689 0.3512 0.6559 | +0.1618 -0.0551 | +0.1725 -0.0574 | 341.6 | 0.1818 |
| 9 | moderate red | 0.5602 0.0801 0.1146 | 0.7737 0.3135 0.3728 | -0.0231 +0.2274 | -0.0257 +0.2441 | 96.0 | 0.2455 |
| 10 | purple | 0.1092 0.0420 0.1381 | 0.3643 0.2266 0.4074 | +0.0747 +0.0606 | +0.0773 +0.0623 | 38.9 | 0.0993 |
| 11 | yellow green | 0.3328 0.4974 0.0426 | 0.6120 0.7336 0.2282 | -0.2388 -0.0376 | -0.2533 -0.0418 | 189.4 | 0.2567 |
| 12 | orange yellow | 0.7711 0.3578 0.0204 | 0.8917 0.6325 0.1535 | -0.2692 +0.1516 | -0.2834 +0.1658 | 149.7 | 0.3283 |
| 13 | blue | 0.0210 0.0475 0.2841 | 0.1558 0.2415 0.5695 | +0.1738 -0.0579 | +0.1823 -0.0588 | 342.1 | 0.1915 |
| 14 | green | 0.0461 0.2920 0.0615 | 0.2376 0.5767 0.2750 | -0.1120 -0.1557 | -0.1183 -0.1636 | 234.1 | 0.2019 |
| 15 | red | 0.4462 0.0364 0.0405 | 0.6988 0.2102 0.2225 | -0.0498 +0.2437 | -0.0530 +0.2579 | 101.6 | 0.2633 |
| 16 | yellow | 0.8418 0.5743 0.0046 | 0.9269 0.7823 0.0574 | -0.3790 +0.1055 | -0.3866 +0.1141 | 163.6 | 0.4031 |
| 17 | magenta | 0.5224 0.0778 0.2893 | 0.7499 0.3090 0.5742 | +0.0821 +0.2083 | +0.0862 +0.2233 | 68.9 | 0.2394 |
| 18 | cyan | -0.0439 0.2337 0.3772 | -0.2318 0.5207 0.6478 | +0.1498 -0.3821 | +0.1423 -0.3276 | 293.5 | 0.3571 |
| 19 | white 9.5 (.05 D) | 0.8797 0.8849 0.8342 | 0.9451 0.9476 0.9232 | -0.0119 -0.0001 | -0.0133 -0.0001 | 180.6 | 0.0133 |
| 20 | neutral 8 (.23 D) | 0.5846 0.5921 0.5844 | 0.7885 0.7930 0.7884 | -0.0018 -0.0020 | -0.0020 -0.0023 | 228.9 | 0.0030 |
| 21 | neutral 6.5 (.44 D) | 0.3577 0.3670 0.3652 | 0.6325 0.6398 0.6384 | +0.0001 -0.0036 | +0.0001 -0.0039 | 272.1 | 0.0039 |
| 22 | neutral 5 (.70 D) | 0.1901 0.1908 0.1898 | 0.4733 0.4741 0.4729 | -0.0005 -0.0004 | -0.0005 -0.0004 | 215.4 | 0.0007 |
| 23 | neutral 3.5 (1.05 D) | 0.0859 0.0887 0.0898 | 0.3245 0.3295 0.3315 | +0.0015 -0.0026 | +0.0016 -0.0027 | 300.5 | 0.0032 |
| 24 | black 2 (1.5 D) | 0.0314 0.0315 0.0323 | 0.1943 0.1948 0.1975 | +0.0014 -0.0003 | +0.0014 -0.0003 | 346.2 | 0.0015 |

### ColorChecker24 - Before November 2014

| # | Patch | Linear Rec.709 R G B | sRGB-encoded R G B | Cb Cr (from sRGB) | Cb Cr (from BT.709 OETF) | Hue° | Chroma |
|---|---|---|---|---|---|---|---|
| 1 | dark skin | 0.1730 0.0821 0.0567 | 0.4529 0.3173 0.2642 | -0.0421 +0.0702 | -0.0436 +0.0736 | 120.7 | 0.0856 |
| 2 | light skin | 0.5683 0.2927 0.2184 | 0.7787 0.5773 0.5046 | -0.0594 +0.1040 | -0.0643 +0.1136 | 119.5 | 0.1305 |
| 3 | blue sky | 0.1037 0.1959 0.3312 | 0.3554 0.4799 0.6108 | +0.0797 -0.0682 | +0.0854 -0.0721 | 319.8 | 0.1118 |
| 4 | foliage | 0.1016 0.1489 0.0519 | 0.3518 0.4221 0.2525 | -0.0768 -0.0274 | -0.0797 -0.0288 | 199.9 | 0.0847 |
| 5 | blue flower | 0.2216 0.2158 0.4346 | 0.5081 0.5019 0.6905 | +0.0936 -0.0056 | +0.1013 -0.0061 | 356.6 | 0.1015 |
| 6 | bluish green | 0.1080 0.5144 0.4126 | 0.3624 0.7447 0.6746 | +0.0087 -0.1879 | +0.0086 -0.2020 | 272.4 | 0.2022 |
| 7 | orange | 0.7474 0.2006 0.0281 | 0.8795 0.4852 0.1831 | -0.1962 +0.2110 | -0.2060 +0.2297 | 131.9 | 0.3085 |
| 8 | purplish blue | 0.0576 0.1052 0.4030 | 0.2662 0.3578 0.6674 | +0.1653 -0.0600 | +0.1764 -0.0625 | 340.5 | 0.1872 |
| 9 | moderate red | 0.5668 0.0843 0.1197 | 0.7777 0.3213 0.3806 | -0.0226 +0.2255 | -0.0253 +0.2423 | 96.0 | 0.2436 |
| 10 | purple | 0.1110 0.0423 0.1429 | 0.3672 0.2274 0.4140 | +0.0773 +0.0613 | +0.0801 +0.0631 | 38.2 | 0.1020 |
| 11 | yellow green | 0.3454 0.5087 0.0494 | 0.6225 0.7411 0.2464 | -0.2338 -0.0366 | -0.2485 -0.0407 | 189.3 | 0.2518 |
| 12 | orange yellow | 0.7946 0.3594 0.0205 | 0.9036 0.6338 0.1540 | -0.2708 +0.1569 | -0.2852 +0.1718 | 148.9 | 0.3329 |
| 13 | blue | 0.0171 0.0502 0.2922 | 0.1388 0.2483 0.5769 | +0.1768 -0.0699 | +0.1855 -0.0708 | 339.1 | 0.1985 |
| 14 | green | 0.0559 0.3002 0.0687 | 0.2623 0.5840 0.2907 | -0.1098 -0.1474 | -0.1162 -0.1554 | 233.2 | 0.1940 |
| 15 | red | 0.4559 0.0303 0.0409 | 0.7055 0.1909 0.2234 | -0.0427 +0.2558 | -0.0460 +0.2704 | 99.6 | 0.2743 |
| 16 | yellow | 0.8573 0.5676 0.0069 | 0.9345 0.7782 0.0773 | -0.3683 +0.1102 | -0.3808 +0.1199 | 162.5 | 0.3993 |
| 17 | magenta | 0.5335 0.0886 0.3075 | 0.7570 0.3293 0.5904 | +0.0816 +0.2019 | +0.0860 +0.2168 | 68.4 | 0.2333 |
| 18 | cyan | -0.0374 0.2470 0.4004 | -0.2133 0.5341 0.6655 | +0.1513 -0.3797 | +0.1443 -0.3256 | 293.9 | 0.3562 |
| 19 | white 9.5 (.05 D) | 0.9126 0.9149 0.8937 | 0.9606 0.9616 0.9517 | -0.0048 -0.0001 | -0.0054 -0.0001 | 181.0 | 0.0054 |
| 20 | neutral 8 (.23 D) | 0.5798 0.5920 0.5933 | 0.7857 0.7930 0.7938 | +0.0012 -0.0037 | +0.0014 -0.0041 | 288.3 | 0.0043 |
| 21 | neutral 6.5 (.44 D) | 0.3549 0.3654 0.3676 | 0.6302 0.6386 0.6402 | +0.0018 -0.0043 | +0.0020 -0.0047 | 292.8 | 0.0050 |
| 22 | neutral 5 (.70 D) | 0.1901 0.1919 0.1931 | 0.4732 0.4753 0.4767 | +0.0009 -0.0011 | +0.0010 -0.0012 | 310.5 | 0.0015 |
| 23 | neutral 3.5 (1.05 D) | 0.0853 0.0889 0.0926 | 0.3233 0.3298 0.3364 | +0.0040 -0.0036 | +0.0042 -0.0037 | 318.5 | 0.0056 |
| 24 | black 2 (1.5 D) | 0.0303 0.0311 0.0327 | 0.1908 0.1936 0.1989 | +0.0030 -0.0016 | +0.0030 -0.0016 | 331.4 | 0.0034 |

## Comparing a measured patch with its reference in a colour-managed Output

This part is reasoning from the sources above and general colour science, not something any chart vendor documents. Where I am not sure, it is flagged.

**What a reference is.** Each value is the colour of a patch lit by D50, as a reflectance-derived tristimulus value, not a picture of a chart. A Vectorscope shows a picture that has been through a pipeline: camera or Timeline Colour Space, a grade, an Output transform, and a display encoding. The comparison is only meaningful where that pipeline is known to be neutral to the question being asked.

### The white-point step

- **Bradford D50 to the Output white** is the one choice with a source behind it: ICC uses it for D50 L\*a\*b\*, the existing note found CAT02 would shift Rec.709 luma by at most 0.33 % and no band. For a Rec.709 or sRGB Output the white is D65; for P3-D65 the same; for Rec.2020 D65; for a DCI-white P3 Output, the DCI white (x 0.314, y 0.351). *Not sure:* whether a colourist's chart is lit by D50 at all, which is irrelevant if the chart is graded to look right under the Output white, and that is what this adaptation assumes (the grey patches should come out neutral in the Output).
- **Trade-off:** adapting makes the patches neutral in the Output without asking the colourist to set white balance, but it means a picture shot under tungsten and not balanced shows as an error on every patch, as it should.

### Display-referred or scene-referred

| Option | What it does | Trade-offs |
|---|---|---|
| **A. Display-referred, no tone mapping** (recommended by the research for plain Rec.709, sRGB and gamma 2.4 Outputs) | Reference Lab to linear Output primaries to the Output's encoding, compare to the Feed's pixels | Simple and exact for what an unmanaged Output should show. Wrong for any Output with a tone-mapping or a view transform |
| **B. Compare through the same transform** | Pass the reference through the Output's own transform | Right in principle. ScopeCreep's Output Conversion already turns Timeline Colour Space frames into the Output Colour Space and is labelled exact only where tone and gamut mapping are known to be off ([ADR 0007](../adr/0007-labels-claim-only-what-is-proven.md)), so an exact Colour Setup could use the same conversion, and an approximated or tone-mapped one cannot be trusted |
| **C. Hue and chroma only, ignoring lightness** | Compare the hue angle and the chroma ratio, not Y | Survives a tone curve that is roughly hue-preserving, which many are not (ACES's RRT shifts hues), so this still needs a tolerance and a warning. *Not sure* how hue-preserving Resolve's tone mapping is |

*Open:* whether to detect a tone-mapped Output and switch the mode off or label it, rather than showing misleading numbers; the research does not decide.

### Luminance and exposure

A vectorscope compares chroma, but a gamma-encoded Cb/Cr changes with exposure: the same colour at +1 stop has a longer Cb/Cr vector. Two honest ways to take exposure out:

| Option | What it does | Trade-offs |
|---|---|---|
| **1. Normalise by neutral 5 (patch 22)** | Scale the linear measured RGB so patch 22's luma equals its reference (Y about 0.19 in either edition, +0.08 stop from 18 %) | One patch, one number, matches the existing "chart check uses stops" rule. Noise on a single patch, and patch 22 is the one the green false-colour band targets already |
| **2. Fit a gain to the six neutrals (19 to 24)** | Least squares in linear light | More robust. Patches 19 and 24 sit at the extremes (clip and noise), so weight or drop them. The white patch is the edition that differs most (ΔE00 1.95) |
| **3. Take the colourist's exposure as it is** | No normalisation | Shows what is in the picture; at true exposure Rec.709 gives neutral 5 42.2 %, as in the table above. Any under- or over-exposure then reads as a chroma error |
| **4. Per-channel gain from the neutrals too (white balance)** | Fit a gain per channel | Hides a colour cast the colourist may want to see (and is the Output white's job); a decision for the user |

**What ScopeCreep did:** the first build used option 1 (the boxes were fitted to the picture's neutral 5); after the user tried it, it uses option 3 for the targets, which are fixed at true reflectance (0 stops) and so never move while grading, and an exposure error shows in delta E and as a dot moving off its box ([ADR 0065](../adr/0065-the-vectorscope-chart-mode-uses-x-rites-published-colorchecker-classic-and-legacy-values.md), "Changed after the user tried it").

Whatever is chosen should act on **linear light**, before the Output encoding, since the gain is a multiplication there and an addition after a log encoding. *Not sure:* where in the app's pipeline the measured patch values are cleanest to take in linear light (before or after the Output Conversion); that is an app design question the research does not answer.

### The measure

- **ΔE00 on Lab** is the standard, and the one the vendor and BabelColor use to compare editions; it needs the measured value taken back to D50 Lab (the inverse of the steps above), so it carries the Output's gamut clip with it. It mixes lightness in, so with a normalised exposure it is dominated by chroma and hue.
- **Δ chroma and Δ hue angle in Cb/Cr** are what a vectorscope can draw directly (the offset from the reference graticule box), need no inverse, and match the scope's own axes. They are not perceptually uniform, so 5° at low chroma is a smaller error than 5° at high chroma; the useful reading is the vector length.
- **ΔC\*ab and Δh\* in Lab** sit between the two.
- *Scale:* the two editions differ by ΔE00 0.4 to 1.95. A target box smaller than that is smaller than the uncertainty over which chart the user holds. A ΔE76 around 1 is conventionally the smallest visible difference, but patches printed on a worn chart drift: Calibrite advises replacing a chart "every two to four years".

*Open:* which measure the Vectorscope draws and what tolerance it uses; the research supports ΔE00 for a number and Cb/Cr offset for a picture, and does not say which a colourist wants.

## Sources

- X-Rite via [Zenodo 3245895](https://zenodo.org/records/3245895): CGATS files `ColorChecker24_After_Nov2014.txt` and `ColorChecker24_Before_Nov2014.txt`, record dated 2019-06-14 and described as copied from X-Rite's support page (<https://xritephoto.com/ph_product_overview.aspx?ID=938&Action=Support&SupportID=5884>). Primary for the values.
- [colour](https://github.com/colour-science/colour) `colour/characterisation/datasets/colour_checkers/chromaticity_coordinates.py` (BSD-3-Clause), read from the `develop` branch on 2026-12-04. Secondary; agrees exactly.
- [BabelColor, The ColorChecker Pages](https://babelcolor.com/colorchecker-2.htm): the edition ΔE00 statistics and the geometry. Secondary.
- [Calibrite ColorChecker Classic](https://calibrite.com/us/product/colorchecker-classic/) and [Know Your Chart](https://calibrite.com/us/know-your-chart-a-color-perfectionists-guide-to-the-24-patch-colorchecker-classic/): size, layout, row contents. Primary for the product.
- Not reached: X-Rite's own support pages and brochure, and Blackmagic's forum, all of which returned HTTP 403 to automated fetching; their content here is from search-result excerpts and is marked as such. The patch size and gap are in none of the sources found.

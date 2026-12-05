# Chart mode: why colour delta E moved with exposure in ACES 2.0, and a metric that does not

Research and numerical comparison for #335 (spec #322), done on 2026-12-05, extending [chart-exposure-colour-and-medians](chart-exposure-colour-and-medians.md) section 2 and [ADR 0065](../adr/0065-the-vectorscope-chart-mode-uses-x-rites-published-colorchecker-classic-and-legacy-values.md). Claims marked *inferred* are not stated by a source; *not found* means no primary source was located and none is asserted. The numbers in section 3 are from the app's own f64 maths on a synthetic chart, not from Resolve.

## 1. The problem, as the user measured it

An ACES 2.0 project, ACEScct timeline, Output Rec.709. Adding exactly +1 stop of scene exposure (a CDL offset of 1/17.52 in ACEScct, the slope of ACEScct's log segment) moved the overall Colour readout (median colour delta E of the 18 colours) from 1.0 to 2.9 while the scene-stops readout correctly moved to +1.0. In Rec.709, DaVinci Wide Gamut without tone mapping and PQ the readout was exactly invariant (existing tests). The earlier design scaled each measured patch's **display light** by one gain on all channels until its luminance equalled the target's, then took delta E 2000.

## 2. Why display-light gain scaling is not exposure-invariant through ACES 2.0

Scaling display light is the right model of an exposure change only when the Output Conversion is a **homogeneous** function of scene light (`F(g·x) = g·F(x)` in display light): a matrix, then a power law or PQ. Then the compensating display gain exactly cancels the exposure, and that is why those Outputs are exact.

ACES 2.0's Output Transform is not homogeneous. From ACES Central's technical documentation of the Output Transform (<https://docs.acescentral.com/system-components/output-transforms/technical-details/>, the pages on tone mapping, chroma compression and gamut compression, read 2026-12-05):

- **Tone mapping:** the tone scale is applied to the lightness `J` only ("Tonescale (J Only)" in the flow chart), a Michaelis-Menten-style curve parameterised from a single peak-luminance value. An S-shaped, saturating curve on lightness is not a scaling.
- **Chroma compression:** hue and `J` stay fixed and only colourfulness `M` changes; it is rescaled to the tone-mapped lightness, normalised to a hue-dependent AP1 cusp, expanded in shadows and midtones and compressed in highlights and midtones, with parameters driven by the ratio of tone-mapped lightness to its maximum and by peak luminance. The page: "Compression increases as J values increase ... shadows are compressed less than highlights, and less saturated colours are compressed more than pure colours." So the same scene colour comes out **less colourful the brighter it is**.
- **Gamut compression:** done in a constant-hue `J`-`M` plane; out-of-gamut colours move along a line towards the lightness axis whose slope depends on `J` (zero at `J` = 0, at peak white and at the focus lightness), then through a roll-off. The page says the compression is analytically invertible (with a second refining iteration above a lightness threshold).

So a stop of exposure changes a colour's `J`, and `J` changes how much chroma compression and gamut compression it gets: its **chroma and hue as displayed change, not only its luminance**. Dividing the display light by a gain afterwards cannot undo that, so the delta E against a fixed target moves. *Inferred, from these descriptions plus the measurement in section 3:* the size of the move (1.0 to 2.9 median for the user's chart) is the compression's dependence on `J`, which is large when the colour is near the Output's gamut boundary or highlight roll-off. *Not found / not read:* the ACES Output Transform specification's equations and the reference implementation (the Blink and CTL code in the Academy's repository) were not read here; the app's `scopecreep-accuracy` crate reimplements them and is proven against Resolve in Stage 0, and this work uses only that forward maths.

Delta E 2000 itself (CIE 142-2001; Sharma, Wu and Dalal 2005) is a difference between two colours in an approximately uniform space; it carries no exposure invariance of its own, and the app's implementation reproduces Sharma's published test pairs (`app/tests/chart_reference.rs`). The invariance has to come from what is compared.

## 3. Candidates, evaluated on the app's own forward maths

Method: a Classic chart with a known cast, built in scene light, exposed at -2, -1, 0, +1, +2 stops, through each Output Conversion's f64 forward maths (`Method::reference`), a different route from the module's inversion. For each candidate, the shift of every colour's delta E from its value at 0 stops. The exposure that is undone is always the same one: the median of the six greys' scene stops (what the Waveform and the overall readout already show).

| Candidate | What it is | Result (ACES 2.0 to Rec.709, cast 10 % red and 5 % less blue) |
|---|---|---|
| **Current**: per-patch display gain | scale display light until luminance equals the target's, delta E | worst patch moves 7.0 dE across -2 to +2 stops; median 3.61, 2.70, 2.02, 2.92, 5.78 |
| **D**: forward target at the measured exposure | compare the measured patch with the *target's scene colour* pushed through the Output at the measured exposure (forward only, no inverse) | patches move up to 3.9 dE; and **even the DaVinci Wide Gamut Output moves** (median 2.10 to 3.35), because the same cast at a different exposure is a different delta E; fails |
| **E**: D plus a residual display gain | D, then luminance matched | the same, up to 3.9 dE; fails |
| **A**: undo exposure in scene space | recover each patch's scene colour (Newton on the forward maths), divide by the one global gain, forward through the same Output Conversion, luminance match, delta E against the fixed target | worst patch moves **0.001 dE** (0.00 where no patch is clipped); median constant |
| Chroma-only delta E in an exposure-normalised space | not built. Setting only `L*` to the target's is already shown not to work (research note section 2: 2 to 4 dE per stop); a normalised chroma would still be a function of the Output's rendering, so it would carry the same dependence | |
| Delta E on scene-referred Lab | not built. It would be exposure-invariant by construction, but it measures a different thing from the target boxes and the picture (both are Output-referred), so a colour reading 2 dE would not match what the colourist sees or the box's tolerance of about 2 dE (ADR 0065) | |

**Why A works, and why D fails.** Let `M = F(g·c·L)` be the measured patch (`F` the Output Conversion, `L` the true scene colour, `c` the cast, `g` the exposure). A recovers `g·c·L` by inverting `F`, divides by `g`, and applies `F` again, getting `F(c·L)`: independent of `g` by construction, and then compared at the *nominal* exposure where the fixed target lives, as it will be once the exposure is right. D compares `F(g·c·L)` with `F(g·L)`: the difference of two renderings at the *measured* exposure, which depends on `g` whenever `F` compresses (and DaVinci Wide Gamut's median moved because delta E of a given cast is not the same at every lightness).

**The rest of the table, per Output Conversion** (median colour delta E of the 18 colours, old to new, small cast of 3 % red and 1.5 % less blue so the baseline is under 1 dE like the user's, and the larger cast above; from `app/tests/chart_targets.rs`'s derivation and a scratch comparison):

| Output Conversion | small cast: -2, -1, 0, +1, +2 stops, old | small cast, new | large cast, old | large cast, new |
|---|---|---|---|---|
| Rec.709 YRGB (as sent) | 0.46 all | 0.46 all | 1.52 all | 1.52 all |
| DWG to Rec.709 (the app runs no tone mapping, see below) | 0.80 all | 0.80 all | 2.66 all | 2.66 all |
| DWG to Rec.2100 PQ | 0.80 all | 0.80 all | 2.66 all | 2.66 all |
| ACES 2.0 to Rec.709 | 2.39, 1.72, 0.64, 2.48, 6.08 | 0.65 all | 3.61, 2.70, 2.02, 2.92, 5.78 | 2.06, 2.06, 2.06, 2.06, 2.20 |
| ACES 2.0 to P3-D65 | 3.55, 2.19, 0.64, 2.55, 5.86 | 0.65 all | 3.95, 3.18, 2.02, 3.03, 5.44 | 2.06 all |
| ACES 2.0 to Rec.2100 PQ 1000 | 3.04, 1.80, 0.68, 1.72, 3.66 | 0.69 all | 3.82, 2.93, 2.15, 2.85, 4.13 | 2.17, 2.16, 2.16, 2.16, 2.16 |

The one new-method value off the line (2.20 at +2 stops, ACES to Rec.709) is orange (patch 7) whose red channel reaches the display's ceiling: see "Where it falls back".

Two Outputs the task listed are not distinct in the app: *DaVinci Wide Gamut with tone mapping* is run by the app as the same maths as without (`Plan` labels it approximated, "tone mapping not applied (unpublished)"; the curve is not implemented), so it is exact by the argument above and the table row is the DWG row. Rec.709 BT.1886 as an ACES Output is the "ACES 2.0 to Rec.709" row. HLG and P3-DCI are not placed by the app (ADR 0065).

## 4. The chosen metric, its limits and its fallbacks

The chosen metric (A) is applied to the 24 patches and so to the overall Colour and Grey cast medians. It runs only for the ACES 2.0 Output Conversions: every other Output the app runs is a scaling of light, where the earlier method is exact and a numerical inversion would add only noise.

- **The recovery is numerical.** Newton's method on the app's forward maths (central finite-difference Jacobian, started from the patch's own reference light at the measured exposure), tolerance 1e-9 in Output code values. The analytic inverse exists in principle (ACES Central describes the gamut compression as invertible), but *no published closed-form inverse of the whole Output Transform was located* and writing one per transform was avoided, as for scene stops.
- **The one gain** is the median of the greys' scene stops, so a glared grey does not shift it, and it is the same number the Waveform's exposure line and the overall Exposure readout show (when Stops is Scene; the colour always uses the scene stops whichever the Stops setting is, since a colour number must not depend on a display preference).
- **Where it falls back to the earlier display-light method** (and the reading is then the older, exposure-dependent number, as before this change): no grey has a scene reading (all clipped, too few pixels, or only display stops exist), the patch is not measured, a channel of the patch's Output code is at the display's ceiling or floor (within 1e-6 of 1 or 0: a clipped picture holds no information to undo an exposure from), Newton does not converge, or the Jacobian is singular. In the tests, only orange (patch 7) at +2 stops reaches the ceiling through ACES to Rec.709. A median over 18 colours barely notices one such patch (0.14 dE here).
- **At the nominal exposure the numbers equal the earlier ones** (the scene gain is about 1; the tests allow 0.15 dE because a cast shifts the greys' read exposure by a few hundredths of a stop).
- **Cost:** per frame, 24 patches times a few Newton steps of seven forward evaluations of the Output Transform. Not measured as a frame time; the test run inverts all 24 patches for ten Colour Setups at four exposures in a few seconds of test time.

## 5. Verified and unverified

*Verified by independent calculation:* a stdlib Python script (own Lab to XYZ, Bradford, DWG and Rec.709 matrices from chromaticities, CIEDE2000 checked on Sharma's published pair 2.0425) gives the 24 colour-only delta E values of a cast chart through DaVinci Wide Gamut to Rec.709 at any exposure, and the app matches them to 0.003. For ACES 2.0 no independent Python implementation of the Output Transform was written (it is thousands of lines); the independent oracle there is the invariant itself: a chart built by the f64 forward maths with the gain applied to scene light before the conversion reads the same numbers at -2, -1, +1, +2 stops as at 0 (per patch under 0.05 dE for unclipped patches, median under 0.3; achieved 0.001 and 0.14), and on the GPU's picture within 0.3 dE. *Only a person in Resolve can verify:* that a real chart in a real ACES 2.0 project shows the Colour readout staying within about 0.3 dE under a +1 stop CDL offset on the node (Resolve's Output Transform and the app's agree per Stage 0, but the readout on real footage was not measured).

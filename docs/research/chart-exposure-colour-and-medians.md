# Chart mode: exposure in stops, colour-only delta E, medians, tolerances and the sample window

Desk research for #331 (spec #322), done on 2026-12-05, supporting [ADR 0065](../adr/0065-the-vectorscope-chart-mode-uses-x-rites-published-colorchecker-classic-and-legacy-values.md). The reference data itself (X-Rite / Calibrite L\*a\*b\*, Bradford adaptation, patch numbering) is in [colorchecker-reference-values](colorchecker-reference-values.md) and is not repeated here. Claims marked *inferred* are not stated by a source; claims marked *not found* are ones where no primary source was located and none is asserted. Nothing here was measured in Resolve.

## 1. What "stops" can mean for a grey patch

A grey patch has a known scene reflectance, so its **reference** is the Output code value the project's Output Conversion gives that reflectance at nominal exposure (0 stops). Its **measurement** is the code value read in the picture. There are two honest questions to ask of the pair.

- **Display stops:** how much more or less light is on the screen than the reference puts there: `log2(Y_measured / Y_reference)`, `Y` the display luminance (CIE 15, `Y` of CIE XYZ) of the code value decoded through the Output's EOTF (ITU-R BT.1886 for Rec.709 as displayed, ITU-R BT.2100 / SMPTE ST 2084 for PQ; the app's own decode is tested against those, see ADR 0020). This is the quantity a display-light scope shows. With a tone curve in the Output Conversion (ACES 2.0) it is **not** the exposure change: the curve is an S-shape, so a stop of exposure moves the screen light by less than a stop where it compresses (the white of the chart through ACES 2.0 to Rec.709 reads -1.75 for -2 applied) and by more where it expands (-2.03 on the next grey, -2.31 on the white through the 1000 nit PQ output). Measured in the seam test, see the findings note; the direction depends on the patch and the Output.
- **Scene stops:** the change in scene exposure that, passed through the same Output Conversion, produces the measured luminance: the `s` for which `Y_out(2^s · L_ref) = Y_measured`, where `L_ref` is the reference patch's scene light and `Y_out` the luminance of the Output Conversion's result. This is what a camera's exposure setting or Resolve's Offset control changes (Offset in log working space, gain on scene light), so it is the number a colourist would dial. It is independent of the tone curve by construction.

For Rec.709 as sent (a pure power-law display encoding, no tone curve) the two are the same number. They differ exactly when the Output Conversion is non-linear in light.

**How the scene value is recovered.** The Output Conversion's forward maths is the app's own (`output_conversion.rs`), proven against Resolve's renders in Stage 0 (docs/stage0-report.md). Rather than write an analytic inverse for each Output Conversion, the app tabulates, once per chart edition and Colour Setup, the forward luminance of each grey at scene gains from −14 to +10 stops in steps of 1/16 stop, keeps the points where the luminance rises, and reads the stops of a measurement off that table by linear interpolation in `log2 Y`. Properties and limits:

- It holds for any Colour Setup the forward maths covers, ACES 2.0 and the DaVinci Wide Gamut paths included, with no per-transform inverse to get wrong.
- ACES 2.0 applies its tone scale to the lightness `J` of a simplified Hellwig 2022 appearance model, with a Michaelis-Menten form, from a single peak-luminance parameter (ACES Central, *Tone mapping*, <https://docs.acescentral.com/system-components/output-transforms/technical-details/tone-mapping/>; it states the equations are in the Specification and Implementer Notes, which were **not** read here). For a neutral patch `J` rises with luminance, so luminance against gain is monotonic and invertible; the table is a numerical inversion of the forward pipeline, not an evaluation of a published inverse. *Not found:* a published closed-form inverse of the ACES 2.0 Output Transform was not located and none is used.
- Interpolation error: with a 1/16 stop step the table's chord error on a smooth curve is far below 0.01 stop; the seam test requires 0.01 stop.
- Where the measured luminance is above the Output's peak, flat at its black, or off the table (more than 14 stops under or 10 over), no scene value exists. The app then gives the display stops and says so on the readout ("(screen)"). It never invents a number.
- Display stops through a tone-mapped Output are on the Output's light: a reader should not read them as scene stops, hence the setting.

The default is Scene, with a Vectorscope setting "Stops" (Scene or Display) shared by every Panel that shows stops (ADR 0065).

*Verified by independent calculation:* the unit tests derive, in plain f64 outside the app, that for a pure power-law Output Scene and Display are equal; and that a scene gain `g` through the same published ACES 2.0 forward maths (`scopecreep-accuracy`, the reference the app is proven against) is recovered as `log2 g` within 0.01 stop while the display stops differ from it by more than 0.1 stop on some grey (in either direction). *Only a person in Resolve can verify:* that the scene stops equal the Offset the colourist dials in a real ACES 2.0 project (Resolve's ACES 2.0 and ScopeCreep's reimplementation agree on the forward maths per Stage 0, but the Offset-to-stops relation was not measured).

## 2. Colour-only delta E 2000 by gain scaling

Delta E 2000 is CIE's `ΔE00`: CIE 142-2001 *Improvement to industrial colour-difference evaluation*, adopted as ISO/CIE 11664-6:2014; the implementation notes, discontinuity observations and supplementary test data are Sharma, Wu and Dalal, *Color Research and Application* 30(1), 21–30, 2005 (<https://hajim.rochester.edu/ece/sites/gsharma/ciede2000/>; the paper's own text was not read in full, only the summaries and the published test data page). The app's `delta_e_2000` reproduces that paper's published test pairs (`app/tests/chart_reference.rs`).

CIELAB is CIE 15 (Colorimetry, 3rd/4th edition), with the Output's white at `Y = 1` as the Lab white and the Output's primaries giving XYZ.

A colour patch's delta E against its reference mixes two things: lightness error (exposure) and colour error (hue and saturation). With fixed references, an exposure error would raise every colour number, so the colourist could not tell a cast from an exposure error. The app therefore scales the measured patch's **display light** by one gain on all three channels until its luminance equals the reference's, then takes ΔE00. This is what an exposure change does to light, so an exposure change leaves the number unchanged **exactly for an Output that scales light** (Rec.709, DaVinci Wide Gamut without tone mapping, PQ). Setting only `L*` to the reference's is not equivalent: Lab chroma depends on `L*`, so a stop of exposure would still move the number by 2 to 4. For a tone-mapped Output (ACES 2.0) the transform is not a scaling of the light and the colour moved with exposure by 2 to 7 dE (the user saw 1.0 move to 2.9 under +1 stop), so there the exposure is first undone in scene space: [colour-delta-e-exposure-invariance](colour-delta-e-exposure-invariance.md) (#335). *Limit:* ΔE00 was fitted to small differences (about 0.5 to 5); on a large cast it is monotonic but not meaningful in absolute terms (CIE 142-2001 states the range it was derived on; the exact range was not re-read here).

*Verified by independent calculation:* the seam test's expected numbers for a cast chart are from a stdlib-Python re-derivation (#326). *Only a person in Resolve can verify:* that a real chart shot and graded in Resolve reads the expected small numbers.

## 3. The overall readouts are medians

The Channel Viewer shows three overall numbers: the median of the six greys' stops, the median colour delta E of the 18 colours, and the median colour delta E of the six greys (the cast). The Waveform's exposure line is the first of these.

A **median** has a breakdown point of 50 %: up to half the patches can be arbitrarily wrong before it moves without bound, where a mean moves with every one (Huber, *Robust Statistics*, Wiley, 1981; Hampel, 1971, the breakdown point). A chart in a real set is shot with a glare spot, a fingerprint, a shadow from a stand, a chip in a patch; one glared or damaged patch must not shift a number the colourist acts on. With six greys the median is the mean of the two middle values (an even count); with 18 colours, of the 9th and 10th. A patch that read nothing (clipped, or too few pixels) is left out of its median, and a median of nothing is not shown. *Not found:* a published standard for how many patches of a ColorChecker a calibration should trust; the choice of median is an engineering one, stated here, not taken from a source.

## 4. The 0.3 stop tolerance

A grey beyond **0.3 stop** is flagged and the Waveform's exposure line appears beyond it. The number is a design choice, not taken from a standard or a vendor. *Not found:* a stops tolerance in Resolve's chart tool or X-Rite's guidance (not searched beyond what the repo's research already holds). A third of a stop is the usual step of a lens aperture and ISO scale (*inferred* from general photographic practice; ISO 2720, *General purpose photographic exposure meters*, was not read). 0.3 stop is meant to be loose enough to ignore the reading noise of a hand-placed chart and tight enough to be a step the colourist would make. It is a constant in one place (`STOPS_TOLERANCE`), and no test pretends it comes from a source.

## 5. The sample window (50 %)

Each patch is read in the middle 50 % of its width and height by default (20 to 100 % adjustable), 60 % until #331. The patch size and gap of a ColorChecker are not published by X-Rite (see colorchecker-reference-values: "unverified"), so the window is a fraction of the cell the user's four corners define, not of the patch. A smaller window keeps clear of patch edges and of the cell gap on a quad placed by hand, and of lens blur and flare at the edges, at the cost of fewer pixels (a quarter of the area at 50 % against more than a third at 60 %: still thousands of pixels on a 1080p chart). *Inferred, not published:* that any window of 40 to 60 % lies inside the patch for any plausible patch size and gap (the same inference as in colorchecker-reference-values). The default is a judgement; the user can change it.

## 6. Output: PQ, BT.1886 and the decode used

The Output's EOTF decoding that gives `Y_measured` is the one the CIE plot and the Stops False Colour already use (ADR 0019, ADR 0020): a power law for Rec.709, Rec.2020 and P3 as displayed (ITU-R BT.1886 *Reference electro-optical transfer function for flat panel displays used in HDTV studio production*, 2011, gives the 2.4 power law as the pure-power approximation of its EOTF for a display with zero black level; the black-level terms are not modelled), ST 2084 for PQ (SMPTE ST 2084:2014; ITU-R BT.2100-2, 2018), 1.0 = 100 nit reference white. HLG and P3-DCI are not placed (the app says so).

## What this note does not settle

- The Resolve-side relation between a colourist's Offset and the scene stops in ACES 2.0 (needs a person in Resolve).
- The ACES 2.0 equations themselves (Specification / Implementer Notes not read here; the app's forward maths is checked against Resolve in Stage 0, not against those pages in this research).
- Any published tolerance for exposure on a chart (none found).

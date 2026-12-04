# #313: a white balance readout with a picker

What the investigation of ticket #313 showed on 2026-12-04, with a Feed-seam test (`app/tests/white_balance_probe.rs`, no GPU) and Resolve 21 on Linux with the Sender (probe `app/examples/white_balance_probe.rs`, project `scopecreep-test-dwg-pq-tmon-clone`: DaVinci Wide Gamut / Intermediate to Rec.2100 ST 2084, the chart clip's grey patches).

## Decision

Build it as a **measurement only**: ScopeCreep never writes to Resolve. A toolbar chip on the Channel Viewer (beside Loupe) puts a draggable box on the picture; the box averages its patch and says how far each channel is from the others. It is not tied to Temp and Tint: a colourist can fix a cast with Temp and Tint, gain, offset or a curve, so the readout says what the picture is, not which control to move.

## What was shown

- Each channel is read as its difference from the patch's own average, in codes of the Scopes' scale (876 at video levels, 1023 at data levels). The three sum to zero, and a neutral patch reads 0, 0, 0 at any brightness (0.05 to 0.95 in the Feed-seam test).
- Clipped pixels (any channel at or below 0 or at or above 1) are left out of the average; a box with fewer than half its pixels usable reads nothing.
- In Resolve, through the real Feed and the app's Output Conversion (Timeline Colour Space to Rec.2100 PQ), the chart's four grey patches (5, 18, 50 and 75 %) all read 0.0 on every channel.
- A red gain of +5 % on the 50 % grey read R +12.9, G -6.4, B -6.4; balancing from the readings (gain per channel from the patch's means) brought the largest offset from 30.9 codes to 0.0 in one step.
- The reading updates on every new Viewer Frame, so changing the grade in Resolve moves it live.

## What other tools do

A web search found little (thin sources, no pages opened). Resolve's own picker sets Temp and Tint; Capture One calls its Kelvin readout "a guide, not an exact Kelvin measuring device"; Lightroom shows Kelvin only for raw files; Leader's CINELITE averages 1 pixel to 9 x 9. No source showed a tool with a neutral-offset readout or a Vectorscope marker for a picked patch. Kelvin outside raw footage is arbitrary, which is why the readout is in RGB.

## Open

- **One-channel casts read as two minuses.** Because the three offsets sum to zero, a red cast reads R +12.9, G -6.4, B -6.4. A temperature-like cast (R up, B down) reads cleanly, but a pure red or green one spreads over all three. The look of the readout (numbers, bars from a centre zero, or both) and whether to show it against the average or against green are for the spec to settle; a throwaway mock compared the looks.
- **Natural footage:** only a few frames of a natural clip were read, with a steady result; how noisy a patch of real, moving footage is has not been measured.
- **Vectorscope marker** for the picked patch is a later spec.
- **Timeline Colour Space reading** (an override) is not built or measured.
- Not checked in the Window: the chip, the box and the readout are not drawn yet.

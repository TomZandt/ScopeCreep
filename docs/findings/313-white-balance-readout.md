# #313: a white balance readout with a picker

What the investigation of ticket #313 showed on 2026-12-04, with a Feed-seam test and Resolve 21 on Linux with the Sender (project `scopecreep-test-dwg-pq-tmon-clone`: DaVinci Wide Gamut / Intermediate to Rec.2100 ST 2084, the chart clip's grey patches). The probe behind it is kept on the branch `probe/313-white-balance`. Spec #315 rebuilt it (#316 chip, box and readout, #317 moving the box, #318 box sizes); the live-Feed example and the Resolve check script are ported to `app/examples/white_balance_probe.rs` and `harness/experiments/white_balance/check.py` (#319).

## Decision

Build it as a **measurement only**: ScopeCreep never writes to Resolve. A toolbar chip on the Channel Viewer (WB, beside Loupe) puts a box on the picture, moved by a click on the picture or a drag; the box averages its patch and says how far each channel is from the others. It is not tied to Temp and Tint: a colourist can fix a cast with Temp and Tint, gain, offset or a curve, so the readout says what the picture is, not which control to move.

## What was shown

- Each channel is read as its difference from the patch's own average, in codes of the Scopes' scale (876 at video levels, 1023 at data levels). The three sum to zero, and a neutral patch reads 0, 0, 0 at any brightness (0.05 to 0.95 in the Feed-seam test).
- Clipped pixels (any channel at or below 0 or at or above 1) are left out of the average; a box with fewer than half its pixels usable reads nothing.
- In Resolve, through the real Feed and the app's Output Conversion (Timeline Colour Space to Rec.2100 PQ), the chart's four grey patches (5, 18, 50 and 75 %) all read 0.0 on every channel.
- A red gain of +5 % on the 50 % grey read R +12.9, G -6.4, B -6.4; balancing from the readings (gain per channel from the patch's means) brought the largest offset from 30.9 codes to 0.0 in one step.
- The reading updates on every new Viewer Frame, so changing the grade in Resolve moves it live.

## What other tools do

A web search found little (thin sources, no pages opened). Resolve's own picker sets Temp and Tint; Capture One calls its Kelvin readout "a guide, not an exact Kelvin measuring device"; Lightroom shows Kelvin only for raw files; Leader's CINELITE averages 1 pixel to 9 x 9. No source showed a tool with a neutral-offset readout or a Vectorscope marker for a picked patch. Kelvin outside raw footage is arbitrary, which is why the readout is in RGB.

## As built (spec #315)

- Chip **WB** beside Loupe (off by default; tooltip "White Balance: how far each channel is from the patch's average"). On, the box starts at the picture's centre on each launch and moves by a click on the picture or a drag, held inside the picture; with the Loupe on, a drag that starts on the Loupe moves the Loupe.
- Box size small, medium or large is 16, 32 or 64 source pixels a side (default medium), a row in the popover. The chip and the size are remembered per Panel; the box's place is not.
- The readout is three bars from a centre zero with the numbers beside them, and "Neutral" within one code. Nothing is written to Resolve.
- At narrow Panel widths the six chips leave a whole setting at a time, last in the bar first: WB, then Loupe, then the Y R G B row, then a "+N" chip, then nothing at the least Panel width (`app/tests/toolbar.rs`, swept in 2 px steps at scales 1 and 2; the bar never breaks). The "+1" step (Y R G B Loupe and "+1") is never shown: the "+N" chip is wider than the WB chip it would replace, so WB and Loupe leave together and the bar goes straight to "Y R G B +2".

## Steadiness on moving natural footage

Measured on 2026-12-04 on a 10 s (250 frame) stretch of a 720p 25 fps H.264 clip of a padel match (Rec.601 SDR, read as display RGB at video levels, 876 codes), at nine fixed box positions on a 3 x 3 grid, with the same rule as the app (clipped pixels left out, offsets from the patch's average). A throwaway script outside the repo decoded the frames with ffmpeg; it did not go through the Feed or Output Conversion, so it measures how much the footage itself moves a box, not the app. These patches are not grey, so the readings are the picture's colour (not a cast) and are large; what matters is how much they change from frame to frame.

| Box | Frame-to-frame step (std of the largest channel, codes) | 5 to 95 % range over 10 s (codes) |
|---|---|---|
| 16 px | median 1.2, worst 14.0 | median 15, worst 72 |
| 32 px | median 1.9, worst 7.6 | median 19, worst 67 |
| 64 px | median 0.9, worst 3.6 | median 15, worst 47 |

So on moving footage the numbers flicker by about 1 to 2 codes a frame at the median, up to a few codes (and 14 in the small box) when a player crosses it. A larger box steadies it; the worst case falls from 14 to 3.6 codes from 16 to 64 px. This is the picture changing under the box rather than noise, so it is the right behaviour, but "Neutral" (within one code) will not hold on a moving subject: the box is for a still grey card or wall. Sensor noise on a static patch was not separated out (the Feed-seam tests and the chart clip are noiseless).

## Open

- **One-channel casts read as two minuses.** Because the three offsets sum to zero, a red cast reads R +12.9, G -6.4, B -6.4. Decided in #315: the readout is three bars from a centre zero with the numbers beside them (chosen over numbers alone), measured against the patch's average; measuring against green was considered and left out because it hides a green cast. The bars make a one-channel cast read as one long bar and two short ones; watch whether colourists find it confusing.
- **Natural footage:** measured above on footage decoded outside the app; the same through the Feed in Resolve is not.
- **Vectorscope marker** for the picked patch is a later spec.
- **Timeline Colour Space reading** (an override) is not built or measured.
- Not checked by a person yet: the Resolve check (`harness/experiments/white_balance/check.py`, ends PASS or FAIL) on the built app, and a real shot balanced off a grey card to Neutral (#319).

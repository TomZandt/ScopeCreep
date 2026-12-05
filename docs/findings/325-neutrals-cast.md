# #325 and #324: Neutrals' Cast mode, and zoom, pan and Link on Neutrals

What tickets #325 and #324 (spec #323) showed on 2026-12-04, at the Feed seam (`app/tests/neutrals_cast_seam.rs`, `app/tests/neutrals_zoom_seam.rs`, a GPU, no Resolve) and in the real app on a synthetic Feed.

## Cast mode

- The tint is the pixel's own Cb/Cr (the Vectorscope's weights and formula, `vectorscope::chroma`) laid on its Luma grey: red, yellow, green, cyan, blue and magenta casts of 0.7 % of the range, at brightnesses 0.2, 0.5 and 0.8, are drawn within 8 degrees of the Vectorscope's angle for the same input. A neutral grey stays grey (all three channels equal) at every brightness.
- A frame cool in the shadows (0.18, 0.18, 0.20) and warm in the highlights (0.83, 0.83, 0.81) is drawn blue on the left and yellow on the right.
- Pixels outside the tolerance are the plain Luma grey, as before; the tolerance slider decides which pixels are tinted (4 % apart: grey at 3 %, tinted at 5 %, grey again at 1 %).
- With Cast off (or a rubbish saved value) the Panel is the green rule, pixel for pixel; every earlier Neutrals test passes unchanged, bar the count of settings.
- Correct in a DaVinci Wide Gamut to Rec.709 project and in one to Rec.2100 PQ: grey stays grey, yellow, blue and magenta casts tint their way (the tint is the converted Output picture's cast, in its Measured Space).
- The offset is scaled down, never turned, where it would leave 0 to 1, so the hue stays the Vectorscope's angle; so a pixel near black or near white has little room and shows a weaker tint. A pure black pixel stays black. The tint is also held to 0.25 in Cb/Cr (the Vectorscope's 100 % ring is 0.6), so a strong amplification still reads as a tint on a grey picture.
- Saved settings: `cast` is `off` or `on`, `cast_gain` a number from 1 to 100; anything else falls back to off and 30. The amplification slider is a popover setting; the chip is the toolbar's.

### The default amplification: 8 times

Looked at in the app on a frame of real footage (a 720p padel court clip), graded warm in the highlights and cool in the shadows, with a pure grey card, a wall with a yellow cast (about 1.4 % of the range, three or four codes, falling in brightness) and two horizontal ramps (one neutral, one graded the same way), on a Rec.709-assumed Feed:

- At 5 times the cast of the wall and the ramp's ends reads, but pale; the court floor's own cast is hard to tell from the grey.
- At 20 times everything within the tolerance is saturated, the compression noise on the floor flickers in strong colours and the cast no longer reads as "a little".
- At 8 times the ramp reads cool blue in the shadows, through grey where the grade crosses over, to yellow in the highlights; the grey card stays grey; the yellow wall reads clearly yellow all the way down; the floor shows its lean without drowning the picture. 10 was close; 8 was chosen for the quieter floor.

The ramp's cool end only starts a little above black (the tint of a pixel under about 8 % has no room to show) and its warm end ends where the grade pushes the pixel past the 3 % tolerance, which is the tolerance doing its job.

## Zoom, pan and Link on Neutrals (#324)

- Neutrals and Gamut Warning (the same small change) zoom with the wheel from Fit to 400 % in exact squares (runs of 1, 2 and 4 device pixels on a stripes frame), come back to Fit drawn as before, and pan with a middle-drag.
- Zoomed and panned to the frame's edge, nothing is drawn outside the Panel.
- Zooming one leaves the others at their own zoom while Link is off; with Link on, a zoom or pan in ARRI False Colour reaches Neutrals and one in Neutrals reaches ARRI; Fit in Neutrals' view block takes every Panel back to Fit; its block reads the zoom and shows Link lit.
- Neutrals' title bar is its Cast chip, then the view block (the zoom readout, Fit and Link, ADR 0042); the zoom is not among what the Panel saves.

Not verified (a person at the app, queue #219): the wheel and middle-drag with a real mouse on Neutrals; the look of Cast on the user's own footage; Cast in a real Resolve project with a Colour Setup (the app run used the Rec.709-assumed Feed).

### The default raised to 30 times, the range to 100 (after trying it on real grades)

The first default (8 times) was chosen from a test frame with a 1.4 % cast. On a real clip with ARRI chart greys leaning about 0.5 to 1 % blue (readings of 4 to 10 codes), 8 times was too faint to read and the user needed the slider at 40 times, its old maximum, before the chart greys, the grey card and the shirt tinted clearly. The default is now 30 times and the slider runs to 100 times. At 40 times the film grain on dark areas also tints, so a quieter picture reads better at the lower end of the range.

### Grain: the decision and the tint are smoothed (after trying it on the ARRI frame)

On the user's kind of frame (two people, an ARRI chart with a grey card and a striped shirt, a slightly cool cast of about 0.5 to 1 % added, grain of 0.4 % per channel) both modes were speckled: with Cast off the grey card, the wall and the jumper were dust of green and grey (the per-pixel near-neutral test flips on every grain), and in Cast mode at 30 times the tint was bitty. Fixed in the shader, for both modes:

- The pixel's colour is replaced, for the near-neutral test and the tint, by the mean of a 5 x 5 grid of source texels two apart (a 9 pixel square, 25 loads; only drawn pixels of a Panel pay, and only Neutrals runs it). A neighbour counts only if its brightness is within 0.08 of the middle texel's and its colour (the channels minus Luma) within twice the tolerance (at least 2 %) of it; the middle texel always counts. So a patch border, a stripe or a saturated neighbour is never averaged in, and an edge is sharp to within the few pixels the gate lets through (the seam tests: columns 5 pixels from a cast edge are already on their own side; a saturated block leaves the neighbouring grey's tint unchanged right up to the edge).
- The decision uses the smoothed value, not the unsmoothed: the unsmoothed one is what flickers. The grey under the tint is still the pixel's own Luma, so the picture keeps its detail.
- The tolerance keeps its meaning (the largest channel difference of the smoothed colour). A flat neutral card with 2 % grain, where over a tenth of the single pixels are past the 3 % tolerance, now reads more than 99 % green. Cast off therefore is no longer pixel-identical to before: it is the same rule on a cleaner value (earlier Neutrals tests, on flat frames, pass unchanged).
- The tint's hue is still the Vectorscope's angle (the mean hue of a grainy blue-cast card is within 6 degrees of the input's, and its spread across the card is under 40 % of the unsmoothed tint's).

The default stays 30 times: with the grain gone the card's 1 % cast reads clearly blue at 30 and only faintly at 15, so the lower end of the range is for strongly cast pictures and 100 for the faintest.

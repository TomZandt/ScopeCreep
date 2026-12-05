# #333 Chart mode on a small chart, zoomed in

What testing showed while building #333 (spec #322, [ADR 0065](../adr/0065-the-vectorscope-chart-mode-uses-x-rites-published-colorchecker-classic-and-legacy-values.md), "A small chart, zoomed in"). Everything here was checked headless at the Feed seam on a GPU (`app/tests/chart_zoomed_seam.rs`, `app/tests/waveform_chart_seam.rs`) and in the running app on a synthetic card, with the pointer-editor seam standing in for clicks (a click does nothing under XWayland); nothing was checked in Resolve and no real frame was used. The cards are built in code (`common::chart_card`): a ColorChecker photographed into a 1536 x 864 picture with a warm wall, a black frame, a thumb on the top edge and a four-corner placement, so a tilt and a perspective are just four points.

## What the user's three frames need

| Frame | Chart | Patch on screen | What Chart mode shows |
|---|---|---|---|
| (a) edge | 25 % of the width at the frame's edge | about 55 px at Fit | the swatch in each window, no numbers; the overall line is the readout |
| (b) hand-held | 15 % of the width, 4 degrees, 3 % perspective, thumb | about 45 px at Fit | the same; at Fit the line is the readout |
| (c) zoomed | (b) at 300 % in a 1790 x 1130 Channel Viewer | about 115 px | the swatch, a grey's "-0.4 stops" with "0.5 ΔE" under it, a colour's "0.5 ΔE" |

## The label rows were 4 px too tall for the zoomed case

A label's margin under the sample window is a quarter of a patch (the window is the middle 50 %), so about 29 px at 115 px patches. The rows were 1.3 times the type size (15.6 px, and 13 for the smaller second row) plus a pad each side: 35 px for two rows, so the zoomed grey showed only its stops and the user lost the colour delta E exactly where they zoomed in to read it. At 1.15 times the type size, the pad above and none below, two rows need 27.3 px, so a patch about 110 px across or more shows both numbers. Below that the old degrade order applies (the second line, then the number, then the swatch), and the existing layout tests at 1920 x 1080 (100 px patches: one line, 200 px: two) still hold.

## Overlay, handles and drawing already followed the zoom; now they are held by tests

The pointer and the overlay share one picture-to-screen mapping, so nothing was wrong with the lock: the tests now hold it at Fit, 200 %, 300 % and with the other Channel Viewer zoomed under Link, and under a middle-button pan the handles and every swatch move by exactly the pan. Two things measured on the way:

- **The zoom steps are whole.** Setting 150 % gives 200 %; the picture sits on whole screen pixels, so a handle dragged onto a point lands within one screen pixel (a third of a source pixel at 300 %), not exactly. The tests allow one screen pixel.
- **Four drags fit a tilted chart.** On the 4 degree, 3 % perspective card, a diagonal drag then four handle drags put each corner within one screen pixel of the true corner at 300 %, and the 24 windows read the card's 24 patches to within 0.02, with the thumb and the wall never inside a window. The same card read through a straight box misses patches, so the test would fail if the homography were not used.
- **A clipped patch reads nothing.** A window with more than half its pixels at 0 or 1 reads nothing, so it has no number. Cyan is outside Rec.709, so on a card encoded to Rec.709 patch 18 clips. The test cards are kept just inside 0 and 1 to be about layout; a real Rec.709 frame of a chart will show cyan with a swatch and no number, which is right.

## Handles

12 px squares with a 16 px grab radius (they were 10 and 12), the same in screen pixels at every zoom and following the display scale. A press 15 px from a handle takes it at Fit and at 300 %; 40 px away draws a new chart.

## The Waveform's labels

At 600 x 400, a chart over the whole picture leaves 42 px between the boxes, so the label goes in the gap. A small chart (a quarter of the width) has room outside the greys, so the white point's label goes left of its box and the black point's right of its, level with the reference tick. A chart packed at the frame's edge has neither (8 px gaps, no room outside): the label goes over or under the box on the side away from the grey's trace, from the sign of its stops. The test uses -0.4 and +0.4 stops, which put the trace a hair outside the box, where the old "under the box" label was covered. The old placement also dropped the label altogether when the patch column was narrower than it, so a small chart at Fit showed no labels.

## What only a person can check

- That it is comfortable in the hand: the 12 px handle and 16 px grab radius on a real trackpad or mouse, on a chart whose corners sit against a thumb or a table edge.
- That the label rows read well on the user's monitor at its scale. The rows are in logical pixels, so at a display scale above 1 the same patch has less room and the numbers degrade sooner; at scale 1 the zoomed case fits, at 1.5 it does not (the degrade order is then what shows).
- A real frame: soft edges, blur and flare on a hand-held chart, which the synthetic card does not have.
- The look of the accent labels on the Waveform on the user's own accent colour.

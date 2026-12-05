# 335: the Vectorscope - White Balance Panel, tested

What was tested for the Vectorscope - White Balance Panel (ADR 0066, research note [`../research/white-balance-vectorscope.md`](../research/white-balance-vectorscope.md)), by seam tests at the Feed (`app/tests/white_balance_seam.rs`, GPU, no Resolve), pure tests (`white_balance.rs`, `white_balance_plot.rs`) and screenshots. Nothing here was run against Resolve or real footage.

## Measured

- **A grey is on the cross.** A flat grey in the picker's box (5, 18, 50 and 75 % in Rec.709 as sent) plots every dot at the cross exactly (Cb and Cr within 1e-6): Output Conversion is applied before the box is read, so there is nothing to offset.
- **A cast is where the Vectorscope would put it.** Known casts in `white_balance.rs` match hand-worked Cb/Cr for the Rec.709 weights (a warm cast is Cb -0.0615, Cr +0.0546 in the test), to 1e-5; the Feed's bottom-row-first order is not flipped (a warm patch in the top of the picture plots as warm).
- **Clipped pixels.** A channel at or below 0, at or above 1 or not a number is left out; a box with fewer than half usable pixels plots nothing (a blown box drew no cloud).
- **The box moves without a new frame.** A click or drag moves the box and the cloud follows from the picture on show, with no new Feed frame.
- **Chart: six clouds.** With Chart on, a chart drawn on the Channel Viewer gives one cloud per grey (patches 19 to 24, the chart's own windows); each grey cloud is its patch's own 2 500 pixels (the middle half of a 100 px patch), a +8 % red, -6 % blue cast moves every cloud to its hand-worked Cb/Cr and flags all six, and the same chart uncast flags none. The picker is off for that Panel while Chart is on.
- **Both at once, two Panels.** A Channel Viewer carries the picker box and the chart together; two Panels can read two Channel Viewers, one the picker and one the patches. The Chart chip of this Panel is its own and changes no other Panel's.
- **Range.** Close is 0.025 at the plot's edge. A warm card at Close first drew an empty plot (every dot beyond the edge and left out); out-of-range dots are now drawn on the edge in their own direction (`white_balance_plot.rs`, `a_pixel_beyond_the_range_is_on_the_edge_in_its_own_direction`).
- **Cost.** A 40 000-pixel cloud is thinned to a dot a cell, at most 1500 rectangles over the plot (`FlatRects` holds 2048).
- **Registry.** The Panel is registered after the Vectorscope; the All Panels page template holds every registered Panel (11 now), as #334 made it.
- **Pages.** With the pages bound (#334), the Chart chip asks for the chart on its own page only: on page 1 the page's Chart mode is on, page 2's stays off, and back on page 1 it is still on (`white_balance_seam.rs`, `the_chart_chip_follows_its_own_pages_chart_mode...`).
- **Screenshots** (offscreen render, and a real window with a copied config and a private Feed under `feed-synth`): the picker on a warm card (Close and Wide), the chart with a cast (red boxes), the chart neutral, no chart yet; the real window shows the Chart chip, the six hue letters in the right directions and the ring.

## Not checked, needs a person

- Dragging the box on real footage in Resolve, and a real grey card and chart through the Sender (the synthetic chart's greys are flat, so each cloud is one dot; real noise gives a spread).
- The greys' target boxes are the chart reference's own positions, which are a little off the middle (the black one most); whether that reads well beside a noisy cloud on a real chart.
- The Panel after the per-page Chart state (#334) merges: this branch uses `ChartMode` only through its existing API.
